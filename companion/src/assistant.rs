//! Lokaler Assistent: versteht freie Sätze mit einem Sprachmodell in Ollama (läuft auf dem PC).
//!
//! Die festen Befehle in `commands.rs` bleiben der schnelle Weg. Nur wenn die nichts
//! erkennen, fragt PadDeck das Modell. Das Modell darf ausschließlich die Werkzeuge unten
//! benutzen; jedes Werkzeug wird wieder in einen festen Befehl übersetzt und durch
//! `commands::interpret` geschickt. Herunterfahren oder Prozesse beenden gibt es also auch hier nicht.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::commands::{self, Context, Outcome};
use crate::settings::{self, AssistantSettings};

/// Höchstens so viele Aktionen pro Satz
const MAX_ACTIONS: usize = 5;

/// Ist der Assistent einsatzbereit? Ergebnis wird 30 s gemerkt (bis die Einstellungen sich ändern).
pub fn status() -> Status {
    static CACHE: Mutex<Option<(Instant, String, Status)>> = Mutex::new(None);
    let set = settings::get();
    let key = format!(
        "{}|{}|{}|{}",
        set.provider,
        set.model(),
        set.base_url(),
        set.api_key_stored.len()
    );
    let mut c = CACHE.lock().unwrap();
    if let Some((at, k, s)) = c.as_ref() {
        if at.elapsed() < Duration::from_secs(30) && *k == key {
            return s.clone();
        }
    }
    let s = check(&set);
    *c = Some((Instant::now(), key, s.clone()));
    s
}

/// Läuft die Adresse auf diesem PC (LM Studio, Ollama …)?
fn is_local(url: &str) -> bool {
    let rest = url.split("://").nth(1).unwrap_or(url);
    rest.starts_with("127.") || rest.starts_with("localhost") || rest.starts_with("[::1]")
}

#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    /// Ollama läuft nicht (oder nicht installiert)
    NoOllama,
    /// Ollama läuft, Modell fehlt: `ollama pull <model>`
    NoModel(String),
    /// API-Anbieter ohne Schlüssel
    NoKey(String),
    Ready(String),
}

fn check(set: &AssistantSettings) -> Status {
    let model = set.model();
    if set.provider != "ollama" {
        return if !set.api_key().is_empty() || is_local(&set.base_url()) {
            Status::Ready(model)
        } else {
            Status::NoKey(set.provider.clone())
        };
    }
    let tags = ureq::get(&format!("{}/api/tags", set.base_url()))
        .timeout(Duration::from_millis(800))
        .call()
        .ok()
        .and_then(|r| r.into_string().ok())
        .and_then(|s| serde_json::from_str::<Value>(&s).ok());
    let Some(tags) = tags else {
        return Status::NoOllama;
    };
    let have = tags["models"]
        .as_array()
        .map(|list| {
            list.iter().any(|m| {
                let n = m["name"].as_str().unwrap_or_default();
                n == model || n == format!("{model}:latest")
            })
        })
        .unwrap_or(false);
    if have {
        Status::Ready(model)
    } else {
        Status::NoModel(model)
    }
}

fn tool(name: &str, description: &str, params: Value, required: &[&str]) -> Value {
    json!({
        "type": "function",
        "function": {
            "name": name,
            "description": description,
            "parameters": { "type": "object", "properties": params, "required": required }
        }
    })
}

fn tools() -> Value {
    let target = json!({ "type": "string", "description": "\"master\" for the whole PC, \"microphone\", or an app name from the list" });
    json!([
        tool(
            "media_control",
            "Control music playback",
            json!({
                "action": { "type": "string", "enum": ["play", "pause", "next", "previous"] }
            }),
            &["action"]
        ),
        tool(
            "set_volume",
            "Set the volume of the PC or of one app to a percentage",
            json!({
                "target": target, "percent": { "type": "integer", "minimum": 0, "maximum": 100 }
            }),
            &["target", "percent"]
        ),
        tool(
            "change_volume",
            "Make the PC or one app louder or quieter",
            json!({
                "target": target,
                "direction": { "type": "string", "enum": ["up", "down"] },
                "amount": { "type": "integer", "description": "percentage points, optional" }
            }),
            &["target", "direction"]
        ),
        tool(
            "set_mute",
            "Mute or unmute the PC, the microphone or one app",
            json!({
                "target": target, "muted": { "type": "boolean" }
            }),
            &["target", "muted"]
        ),
        tool(
            "open_app",
            "Start a program from the launcher, or bring it to the front if it is already open",
            json!({
                "name": { "type": "string" }
            }),
            &["name"]
        ),
        tool(
            "switch_to_window",
            "Bring an open window to the front",
            json!({
                "name": { "type": "string" }
            }),
            &["name"]
        ),
        tool(
            "play_playlist",
            "Play one of the user's Spotify playlists",
            json!({
                "name": { "type": "string" }, "shuffle": { "type": "boolean" }
            }),
            &["name"]
        ),
        tool(
            "play_sound",
            "Play a sound from the soundboard",
            json!({
                "name": { "type": "string" }
            }),
            &["name"]
        ),
        tool(
            "like_song",
            "Save the current song to the user's Spotify likes",
            json!({}),
            &[]
        ),
        tool(
            "take_screenshot",
            "Take a screenshot (snipping tool)",
            json!({}),
            &[]
        ),
        tool("lock_pc", "Lock the PC", json!({}), &[]),
        tool(
            "switch_desktop",
            "Switch the virtual desktop",
            json!({
                "direction": { "type": "string", "enum": ["next", "previous"] }
            }),
            &["direction"]
        ),
    ])
}

fn system_prompt(ctx: &Context, name: &str) -> String {
    let pct = |v: f32| (v * 100.0).round() as i32;
    let mut apps: Vec<String> = ctx
        .audio_apps
        .iter()
        .map(|(_, n, v, m)| format!("{n} {}%{}", pct(*v), if *m { " (muted)" } else { "" }))
        .collect();
    if let Some((v, m)) = ctx.master {
        apps.insert(
            0,
            format!("master {}%{}", pct(v), if m { " (muted)" } else { "" }),
        );
    }
    let names = |list: &[(String, String)], max: usize| {
        list.iter()
            .take(max)
            .map(|x| x.1.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    format!(
        "You are {name}, a voice assistant that controls the user's Windows PC. \
         Use the tools to do what the user asks; you may call several. \
         Only use names that appear in the lists below (pick the closest one). \
         If the user only asks a question, answer it in one short sentence from the info below, without tools. \
         Never invent results. You cannot shut down, restart or close programs; say so if asked. \
         Keep any reply under 20 words, plain text, no markdown.\n\n\
         Volumes: {}\nMicrophone: {}\nOpen windows: {}\nLauncher apps: {}\nPlaylists: {}\nSounds: {}\n{}",
        apps.join(", "),
        match ctx.mic_muted {
            Some(true) => "muted",
            Some(false) => "on",
            None => "unknown",
        },
        names(&ctx.windows, 40),
        names(&ctx.launcher, 60),
        names(&ctx.playlists, 60),
        names(&ctx.sounds, 60),
        ctx.info,
    )
}

/// Ein Werkzeug-Aufruf des Modells als fester Befehlssatz (Englisch), den `commands` versteht.
fn phrase(name: &str, args: &Value, ctx: &Context) -> Option<String> {
    let s = |k: &str| {
        args[k]
            .as_str()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    };
    let n = |k: &str| {
        args[k]
            .as_i64()
            .or_else(|| args[k].as_f64().map(|f| f.round() as i64))
            .or_else(|| {
                args[k]
                    .as_str()
                    .and_then(|v| v.trim_end_matches('%').trim().parse().ok())
            })
    };
    let b = |k: &str| {
        args[k]
            .as_bool()
            .or_else(|| args[k].as_str().map(|v| v.eq_ignore_ascii_case("true")))
    };
    let is_master = |t: &str| {
        matches!(
            t.to_lowercase().as_str(),
            "master" | "pc" | "system" | "volume" | "everything" | "all"
        )
    };
    let is_mic = |t: &str| matches!(t.to_lowercase().as_str(), "microphone" | "mic");
    Some(match name {
        "media_control" => match s("action")?.as_str() {
            "play" => "play".into(),
            "pause" => "pause".into(),
            "next" => "next song".into(),
            "previous" => "previous song".into(),
            _ => return None,
        },
        "set_volume" => {
            let t = s("target").unwrap_or_else(|| "master".into());
            let p = n("percent")?.clamp(0, 100);
            if is_master(&t) {
                format!("volume {p}")
            } else {
                format!("{t} to {p}")
            }
        }
        "change_volume" => {
            let t = s("target").unwrap_or_else(|| "master".into());
            let up = s("direction").as_deref() != Some("down");
            match n("amount") {
                Some(a) if a > 0 => {
                    // aktuellen Wert suchen und neuen absoluten Wert setzen
                    let current = if is_master(&t) {
                        ctx.master.map(|m| m.0)
                    } else {
                        let tl = t.to_lowercase();
                        ctx.audio_apps
                            .iter()
                            .find(|x| {
                                x.1.to_lowercase().contains(&tl) || tl.contains(&x.1.to_lowercase())
                            })
                            .map(|x| x.2)
                    };
                    match current {
                        Some(c) => {
                            let v = ((c * 100.0).round() as i64 + if up { a } else { -a })
                                .clamp(0, 100);
                            if is_master(&t) {
                                format!("volume {v}")
                            } else {
                                format!("{t} to {v}")
                            }
                        }
                        None => format!(
                            "{} {}",
                            if is_master(&t) { "volume" } else { &t },
                            if up { "up" } else { "down" }
                        ),
                    }
                }
                _ => format!(
                    "{} {}",
                    if is_master(&t) { "volume" } else { &t },
                    if up { "up" } else { "down" }
                ),
            }
        }
        "set_mute" => {
            let t = s("target").unwrap_or_else(|| "master".into());
            let m = if b("muted").unwrap_or(true) {
                "mute"
            } else {
                "unmute"
            };
            if is_mic(&t) {
                format!("{m} my mic")
            } else if is_master(&t) {
                format!("{m} the volume")
            } else {
                format!("{m} {t}")
            }
        }
        "open_app" => format!("open {}", s("name")?),
        "switch_to_window" => format!("switch to {}", s("name")?),
        "play_playlist" => {
            let p = s("name")?;
            if b("shuffle").unwrap_or(false) {
                format!("shuffle {p} playlist")
            } else {
                format!("play {p} playlist")
            }
        }
        "play_sound" => format!("play sound {}", s("name")?),
        "like_song" => "like this song".into(),
        "take_screenshot" => "take a screenshot".into(),
        "lock_pc" => "lock the pc".into(),
        "switch_desktop" => match s("direction").as_deref() {
            Some("previous") => "previous desktop".into(),
            _ => "next desktop".into(),
        },
        _ => return None,
    })
}

/// Antworttext säubern: Denk-Blöcke und Markdown weg, kurz halten.
fn clean_reply(text: &str) -> String {
    let mut t = text.to_string();
    while let (Some(a), Some(b)) = (t.find("<think>"), t.find("</think>")) {
        if b < a {
            break;
        }
        t.replace_range(a..b + "</think>".len(), "");
    }
    let t = t.replace(['*', '#', '`'], "");
    let t = t.trim();
    if t.chars().count() > 240 {
        let cut: String = t.chars().take(240).collect();
        format!("{cut}…")
    } else {
        t.to_string()
    }
}

/// Antwort des Modells (ein `message`-Objekt) in Befehle übersetzen.
fn outcome_from(message: &Value, ctx: &Context) -> Outcome {
    let mut commands = Vec::new();
    let mut said = Vec::new();
    let calls = message["tool_calls"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    for call in calls.iter().take(MAX_ACTIONS) {
        let f = &call["function"];
        let name = f["name"].as_str().unwrap_or_default();
        // manche Modelle liefern die Argumente als JSON-Text
        let args = match &f["arguments"] {
            Value::String(s) => serde_json::from_str(s).unwrap_or(Value::Null),
            v => v.clone(),
        };
        let Some(p) = phrase(name, &args, ctx) else {
            continue;
        };
        match commands::interpret(&p, ctx) {
            Some(o) => {
                commands.extend(o.commands);
                said.push(o.say);
            }
            None => said.push(format!("Couldn't do “{p}”")),
        }
    }
    let reply = clean_reply(message["content"].as_str().unwrap_or_default());
    let say = if said.is_empty() {
        if reply.is_empty() {
            "Sorry, I didn't get that".to_string()
        } else {
            reply
        }
    } else {
        said.join(" · ")
    };
    Outcome { commands, say }
}

/// Freien Satz vom Modell verstehen lassen. Blockiert (bis ~60 s beim ersten Laden eines lokalen Modells).
pub fn ask(text: &str, ctx: &Context) -> Result<Outcome, String> {
    let set = settings::get();
    let system = system_prompt(ctx, &set.name);
    let message = match set.provider.as_str() {
        "openai" => ask_openai(&set, &system, text)?,
        "anthropic" => ask_anthropic(&set, &system, text)?,
        _ => ask_ollama(&set, &system, text)?,
    };
    Ok(outcome_from(&message, ctx))
}

fn post(url: &str, headers: &[(&str, String)], body: &Value) -> Result<Value, String> {
    let mut req = ureq::post(url)
        .timeout(Duration::from_secs(90))
        .set("Content-Type", "application/json");
    for (k, v) in headers {
        req = req.set(k, v);
    }
    let resp = req.send_string(&body.to_string()).map_err(|e| match e {
        ureq::Error::Status(code, r) => {
            let detail = r.into_string().unwrap_or_default();
            let msg = serde_json::from_str::<Value>(&detail)
                .ok()
                .and_then(|v| {
                    v["error"]["message"]
                        .as_str()
                        .or(v["error"].as_str())
                        .map(str::to_string)
                })
                .unwrap_or(detail);
            match code {
                401 | 403 => "API key was rejected".to_string(),
                _ => format!(
                    "Error {code}: {}",
                    msg.chars().take(160).collect::<String>()
                ),
            }
        }
        ureq::Error::Transport(t) => format!("Can't reach the assistant ({})", t.kind()),
    })?;
    serde_json::from_str(&resp.into_string().map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

fn ask_ollama(set: &AssistantSettings, system: &str, text: &str) -> Result<Value, String> {
    let body = json!({
        "model": set.model(),
        "messages": [{ "role": "system", "content": system }, { "role": "user", "content": text }],
        "tools": tools(),
        "stream": false,
        "think": false,
        "keep_alive": "30m",
        "options": { "temperature": 0 }
    });
    let v = post(&format!("{}/api/chat", set.base_url()), &[], &body).map_err(|e| {
        if e.starts_with("Error 404") {
            format!(
                "Model {} is missing – run: ollama pull {}",
                set.model(),
                set.model()
            )
        } else if e.starts_with("Can't reach") {
            "Ollama isn't running".to_string()
        } else {
            e
        }
    })?;
    Ok(v["message"].clone())
}

/// OpenAI-kompatibel: OpenAI, Groq, OpenRouter, LM Studio, …
fn ask_openai(set: &AssistantSettings, system: &str, text: &str) -> Result<Value, String> {
    let body = json!({
        "model": set.model(),
        "messages": [{ "role": "system", "content": system }, { "role": "user", "content": text }],
        "tools": tools(),
        "tool_choice": "auto",
        "temperature": 0,
        "max_tokens": 300
    });
    let key = set.api_key();
    let headers: Vec<(&str, String)> = if key.is_empty() {
        vec![]
    } else {
        vec![("Authorization", format!("Bearer {key}"))]
    };
    let v = post(
        &format!("{}/chat/completions", set.base_url()),
        &headers,
        &body,
    )?;
    Ok(v["choices"][0]["message"].clone())
}

/// Anthropic Messages API; Antwort in dieselbe Form wie bei Ollama bringen.
fn ask_anthropic(set: &AssistantSettings, system: &str, text: &str) -> Result<Value, String> {
    let tools: Vec<Value> = tools()
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|t| {
            let f = &t["function"];
            json!({ "name": f["name"], "description": f["description"], "input_schema": f["parameters"] })
        })
        .collect();
    let body = json!({
        "model": set.model(),
        "max_tokens": 300,
        "temperature": 0,
        "system": system,
        "messages": [{ "role": "user", "content": text }],
        "tools": tools
    });
    let headers = [
        ("x-api-key", set.api_key()),
        ("anthropic-version", "2023-06-01".to_string()),
    ];
    let v = post(&format!("{}/v1/messages", set.base_url()), &headers, &body)?;
    Ok(from_anthropic(&v))
}

fn from_anthropic(v: &Value) -> Value {
    let blocks = v["content"].as_array().cloned().unwrap_or_default();
    let content: Vec<&str> = blocks
        .iter()
        .filter(|b| b["type"] == "text")
        .filter_map(|b| b["text"].as_str())
        .collect();
    let calls: Vec<Value> = blocks
        .iter()
        .filter(|b| b["type"] == "tool_use")
        .map(|b| json!({ "function": { "name": b["name"], "arguments": b["input"] } }))
        .collect();
    json!({ "content": content.join(" "), "tool_calls": calls })
}

/// "Hey Nova, next song" -> ("next song", true). Der Name darf vorne stehen, muss aber nicht.
pub fn strip_name<'a>(text: &'a str, name: &str) -> (&'a str, bool) {
    let lower = text.to_lowercase();
    let name = name.trim().to_lowercase();
    if name.is_empty() {
        return (text, false);
    }
    for prefix in ["hey ", "hi ", "ok ", "okay ", "yo ", ""] {
        let start = format!("{prefix}{name}");
        if lower.starts_with(&start) {
            let rest = &text[start.len()..];
            // nur ganzes Wort ("Nova," ja, "Novak" nein)
            if rest.chars().next().is_none_or(|c| !c.is_alphanumeric()) {
                let rest =
                    rest.trim_start_matches(|c: char| c.is_whitespace() || ",.!?:;-".contains(c));
                return (rest, true);
            }
        }
    }
    (text, false)
}

/// Erst die festen Befehle, dann – falls verfügbar – der Assistent.
/// Gibt (Befehle, Antwortsatz, ok) zurück.
pub fn respond(text: &str, ctx: &Context) -> (Vec<Value>, String, bool) {
    let set = settings::get();
    let (text, named) = strip_name(text, &set.name);
    if text.trim().is_empty() {
        return (
            vec![],
            if named {
                "Yes?".into()
            } else {
                "I didn't hear anything".into()
            },
            named,
        );
    }
    if let Some(o) = commands::interpret(text, ctx) {
        let ok = !o.commands.is_empty();
        return (o.commands, o.say, ok);
    }
    match status() {
        Status::Ready(_) => match ask(text, ctx) {
            Ok(o) => {
                let ok = !o.commands.is_empty() || !o.say.starts_with("Sorry");
                (o.commands, o.say, ok)
            }
            Err(e) => (vec![], e, false),
        },
        _ => (vec![], "Sorry, I didn't get that".into(), false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> Context {
        Context {
            audio_apps: vec![
                ("spotify".into(), "Spotify".into(), 0.8, false),
                ("discord".into(), "Discord".into(), 0.5, false),
            ],
            master: Some((0.4, false)),
            mic_muted: Some(false),
            playing: Some(true),
            launcher: vec![("l1".into(), "Steam".into())],
            windows: vec![("w1".into(), "Discord".into())],
            playlists: vec![("pl:1".into(), "Chill Abends".into())],
            sounds: vec![("s1".into(), "Airhorn".into())],
            info: "Now playing: Song by Artist. CPU 20%.".into(),
        }
    }

    fn actions(o: &Outcome) -> Vec<String> {
        o.commands
            .iter()
            .map(|c| c["action"].as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn tool_calls_become_commands() {
        let c = ctx();
        let msg = json!({
            "content": "",
            "tool_calls": [
                { "function": { "name": "change_volume", "arguments": { "target": "Discord", "direction": "down", "amount": 20 } } },
                { "function": { "name": "play_playlist", "arguments": "{\"name\": \"chill\", \"shuffle\": true}" } },
                { "function": { "name": "set_mute", "arguments": { "target": "microphone", "muted": true } } },
                { "function": { "name": "shutdown_pc", "arguments": {} } }
            ]
        });
        let o = outcome_from(&msg, &c);
        assert_eq!(
            actions(&o),
            ["audio.setVolume", "spotify.play", "mic.toggleMute"]
        );
        assert_eq!(o.commands[0]["target"], "discord");
        assert_eq!(o.commands[0]["value"], 0.3);
    }

    #[test]
    fn every_tool_phrase_is_understood() {
        let c = ctx();
        let calls = [
            ("media_control", json!({"action": "pause"})),
            ("media_control", json!({"action": "next"})),
            ("set_volume", json!({"target": "master", "percent": 30})),
            ("set_volume", json!({"target": "Spotify", "percent": 45})),
            (
                "change_volume",
                json!({"target": "Discord", "direction": "up"}),
            ),
            (
                "change_volume",
                json!({"target": "master", "direction": "down"}),
            ),
            ("set_mute", json!({"target": "master", "muted": true})),
            ("set_mute", json!({"target": "Discord", "muted": true})),
            ("set_mute", json!({"target": "microphone", "muted": true})),
            ("open_app", json!({"name": "Steam"})),
            ("switch_to_window", json!({"name": "Discord"})),
            ("play_playlist", json!({"name": "Chill Abends"})),
            ("play_sound", json!({"name": "Airhorn"})),
            ("like_song", json!({})),
            ("take_screenshot", json!({})),
            ("lock_pc", json!({})),
            ("switch_desktop", json!({"direction": "previous"})),
        ];
        for (name, args) in calls {
            let p = phrase(name, &args, &c).unwrap();
            let o = commands::interpret(&p, &c);
            assert!(
                o.is_some_and(|o| !o.commands.is_empty()),
                "{name} -> „{p}“ tut nichts"
            );
        }
    }

    #[test]
    fn names_and_anthropic() {
        assert_eq!(
            strip_name("Hey Nova, next song", "Nova"),
            ("next song", true)
        );
        assert_eq!(strip_name("nova", "Nova"), ("", true));
        assert_eq!(
            strip_name("Novak is great", "Nova"),
            ("Novak is great", false)
        );
        assert_eq!(strip_name("next song", "Nova"), ("next song", false));
        let v = from_anthropic(&json!({ "content": [
            { "type": "text", "text": "Sure." },
            { "type": "tool_use", "name": "media_control", "input": { "action": "next" } }
        ]}));
        let o = outcome_from(&v, &ctx());
        assert_eq!(actions(&o), ["media.next"]);
        assert!(
            is_local("http://127.0.0.1:1234/v1")
                && is_local("http://localhost:1234")
                && !is_local("https://api.openai.com/v1")
        );
    }

    #[test]
    fn plain_answers_and_think_blocks() {
        let o = outcome_from(
            &json!({ "content": "<think>hmm</think>\n**You're** listening to Song." }),
            &ctx(),
        );
        assert!(o.commands.is_empty());
        assert_eq!(o.say, "You're listening to Song.");
        let empty = outcome_from(&json!({ "content": "" }), &ctx());
        assert!(empty.say.starts_with("Sorry"));
    }

    #[test]
    fn phrases() {
        let c = ctx();
        let p = |n: &str, a: Value| phrase(n, &a, &c).unwrap();
        assert_eq!(
            p("set_volume", json!({"target": "master", "percent": 30})),
            "volume 30"
        );
        assert_eq!(
            p("set_volume", json!({"target": "Spotify", "percent": "45%"})),
            "Spotify to 45"
        );
        assert_eq!(
            p(
                "change_volume",
                json!({"target": "pc", "direction": "up", "amount": 10})
            ),
            "volume 50"
        );
        assert_eq!(
            p(
                "change_volume",
                json!({"target": "Spotify", "direction": "up"})
            ),
            "Spotify up"
        );
        assert_eq!(p("media_control", json!({"action": "next"})), "next song");
        assert!(phrase("media_control", &json!({"action": "explode"}), &c).is_none());
    }

    #[test]
    fn prompt_lists_names() {
        let s = system_prompt(&ctx(), "Nova");
        assert!(s.starts_with("You are Nova"));
        assert!(
            s.contains("Spotify 80%") && s.contains("master 40%") && s.contains("Chill Abends")
        );
        assert!(s.contains("CPU 20%"));
    }

    /// Gegen ein echtes Ollama: `cargo test live_ollama -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_ollama() {
        let c = ctx();
        for q in [
            "make discord a bit quieter and play something chill",
            "it's way too loud",
            "what song is this",
            "I'm going afk, lock everything",
            "shut down my pc",
            "put on my chill playlist on shuffle and like this song",
        ] {
            let t = Instant::now();
            match ask(q, &c) {
                Ok(o) => println!(
                    "{q:?} ({} ms) -> {:?} | {}",
                    t.elapsed().as_millis(),
                    actions(&o),
                    o.say
                ),
                Err(e) => println!("{q:?} -> ERROR {e}"),
            }
        }
    }
}
