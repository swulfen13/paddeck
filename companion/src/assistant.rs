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

/// Höchstens so viele Aktionen pro Satz
const MAX_ACTIONS: usize = 5;

pub fn base_url() -> String {
    std::env::var("PADDECK_OLLAMA_URL")
        .unwrap_or_else(|_| "http://127.0.0.1:11434".into())
        .trim_end_matches('/')
        .to_string()
}

pub fn model() -> String {
    std::env::var("PADDECK_ASSISTANT_MODEL").unwrap_or_else(|_| "qwen3.5:4b".into())
}

/// Läuft Ollama, und ist das Modell da? Ergebnis wird 30 s gemerkt.
pub fn status() -> Status {
    static CACHE: Mutex<Option<(Instant, Status)>> = Mutex::new(None);
    let mut c = CACHE.lock().unwrap();
    if let Some((at, s)) = c.as_ref() {
        if at.elapsed() < Duration::from_secs(30) {
            return s.clone();
        }
    }
    let s = check();
    *c = Some((Instant::now(), s.clone()));
    s
}

#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    /// Ollama läuft nicht (oder nicht installiert)
    NoOllama,
    /// Ollama läuft, Modell fehlt: `ollama pull <model>`
    NoModel(String),
    Ready(String),
}

fn check() -> Status {
    let model = model();
    let tags = ureq::get(&format!("{}/api/tags", base_url()))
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

fn system_prompt(ctx: &Context) -> String {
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
        "You are PadDeck, a voice assistant that controls the user's Windows PC. \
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

/// Freien Satz vom Modell verstehen lassen. Blockiert (bis ~60 s beim ersten Laden des Modells).
pub fn ask(text: &str, ctx: &Context) -> Result<Outcome, String> {
    let body = json!({
        "model": model(),
        "messages": [
            { "role": "system", "content": system_prompt(ctx) },
            { "role": "user", "content": text }
        ],
        "tools": tools(),
        "stream": false,
        "think": false,
        "keep_alive": "30m",
        "options": { "temperature": 0 }
    });
    let resp = ureq::post(&format!("{}/api/chat", base_url()))
        .timeout(Duration::from_secs(90))
        .set("Content-Type", "application/json")
        .send_string(&body.to_string())
        .map_err(|e| match e {
            ureq::Error::Status(404, _) => format!(
                "Model {} is missing – run: ollama pull {}",
                model(),
                model()
            ),
            ureq::Error::Status(code, r) => format!(
                "Ollama error {code}: {}",
                r.into_string().unwrap_or_default()
            ),
            ureq::Error::Transport(_) => "Ollama isn't running".to_string(),
        })?;
    let v: Value = serde_json::from_str(&resp.into_string().map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    Ok(outcome_from(&v["message"], ctx))
}

/// Erst die festen Befehle, dann – falls verfügbar – der Assistent.
/// Gibt (Befehle, Antwortsatz, ok) zurück.
pub fn respond(text: &str, ctx: &Context) -> (Vec<Value>, String, bool) {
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
            ("change_volume", json!({"target": "Discord", "direction": "up"})),
            ("change_volume", json!({"target": "master", "direction": "down"})),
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
            assert!(o.is_some_and(|o| !o.commands.is_empty()), "{name} -> „{p}“ tut nichts");
        }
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
        let s = system_prompt(&ctx());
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
                Ok(o) => println!("{q:?} ({} ms) -> {:?} | {}", t.elapsed().as_millis(), actions(&o), o.say),
                Err(e) => println!("{q:?} -> ERROR {e}"),
            }
        }
    }
}
