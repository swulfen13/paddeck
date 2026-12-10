//! Sprachbefehle (Englisch): erkannter Text -> PadDeck-Befehle.
//!
//! Bewusst ohne KI: feste Muster + unscharfer Namensvergleich. So ist klar, was ein Satz
//! auslöst, und gefährliche Aktionen (Herunterfahren, Prozesse beenden) gibt es per Stimme nicht.

use serde_json::{json, Value};
use strsim::jaro_winkler;

/// Was gerade auf dem PC los ist – damit "pause" nicht versehentlich startet usw.
#[derive(Debug, Default, Clone)]
pub struct Context {
    /// App-ID, Anzeigename, Lautstärke 0–1, stumm
    pub audio_apps: Vec<(String, String, f32, bool)>,
    pub master: Option<(f32, bool)>,
    pub mic_muted: Option<bool>,
    pub playing: Option<bool>,
    /// ID, Name
    pub launcher: Vec<(String, String)>,
    pub windows: Vec<(String, String)>,
    /// URI, Name
    pub playlists: Vec<(String, String)>,
    pub sounds: Vec<(String, String)>,
    /// Freitext für den Assistenten (was läuft, CPU, RAM …)
    pub info: String,
}

/// Ergebnis: Befehle (wie vom iPad) und ein kurzer Satz, was passiert.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub commands: Vec<Value>,
    pub say: String,
}

impl Outcome {
    fn one(cmd: Value, say: impl Into<String>) -> Option<Self> {
        Some(Self {
            commands: vec![cmd],
            say: say.into(),
        })
    }
    fn none(say: impl Into<String>) -> Option<Self> {
        Some(Self {
            commands: vec![],
            say: say.into(),
        })
    }
}

fn cmd(action: &str) -> Value {
    json!({ "type": "cmd", "action": action })
}

fn cmd_target(action: &str, target: &str) -> Value {
    json!({ "type": "cmd", "action": action, "target": target })
}

// ───────────────────────── Text aufbereiten ─────────────────────────

const WAKE_WORDS: &[&str] = &[
    "hey deck",
    "hey dec",
    "hey dick",
    "hey tech",
    "hey dek",
    "ok deck",
    "okay deck",
    "pad deck",
    "paddeck",
    "deck",
    "hey",
];
const FILLER: &[&str] = &[
    "please",
    "can you",
    "could you",
    "would you",
    "i want to",
    "i wanna",
    "just",
    "now",
];

fn number_word(w: &str) -> Option<u32> {
    Some(match w {
        "zero" => 0,
        "one" => 1,
        "two" | "to" | "too" => 2,
        "three" => 3,
        "four" | "for" => 4,
        "five" => 5,
        "six" => 6,
        "seven" => 7,
        "eight" => 8,
        "nine" => 9,
        "ten" => 10,
        "eleven" => 11,
        "twelve" => 12,
        "thirteen" => 13,
        "fourteen" => 14,
        "fifteen" => 15,
        "sixteen" => 16,
        "seventeen" => 17,
        "eighteen" => 18,
        "nineteen" => 19,
        "twenty" => 20,
        "thirty" => 30,
        "forty" => 40,
        "fifty" => 50,
        "sixty" => 60,
        "seventy" => 70,
        "eighty" => 80,
        "ninety" => 90,
        "hundred" => 100,
        _ => return None,
    })
}

/// Kleinbuchstaben, Satzzeichen raus, "%" -> " percent", Weckwort und Füllwörter weg.
pub fn normalize(text: &str) -> String {
    let lower = text
        .to_lowercase()
        .replace('%', " percent ")
        .replace('’', "'");
    let cleaned: String = lower
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == ' ' || c == '\'' {
                c
            } else {
                ' '
            }
        })
        .collect();
    let mut s = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    for w in WAKE_WORDS {
        if let Some(rest) = s.strip_prefix(&format!("{w} ")) {
            s = rest.to_string();
            break;
        }
    }
    for f in FILLER {
        s = s.replace(&format!("{f} "), "");
    }
    s.trim().to_string()
}

/// Zahl am Satzende/irgendwo: "50", "fifty", "fifty five", "a hundred"
fn find_number(words: &[&str]) -> Option<u32> {
    for (i, w) in words.iter().enumerate() {
        if let Ok(n) = w.trim_end_matches("percent").parse::<u32>() {
            return Some(n.min(100));
        }
        // "to" ist meistens kein Zahlwort ("volume to 50")
        if matches!(*w, "to" | "too" | "for" | "one") {
            continue;
        }
        if let Some(n) = number_word(w) {
            let mut total = n;
            if (20..100).contains(&n) {
                if let Some(next) = words.get(i + 1).and_then(|x| number_word(x)) {
                    if next < 10 {
                        total += next;
                    }
                }
            }
            return Some(total.min(100));
        }
    }
    None
}

/// Für Namensvergleiche: Zahlwörter zu Ziffern ("bike two" == "Bike 2"), nur Buchstaben/Ziffern.
fn simplify(s: &str) -> String {
    normalize_plain(s)
        .split_whitespace()
        .map(|w| {
            number_word(w)
                .filter(|n| *n < 100)
                .map(|n| n.to_string())
                .unwrap_or_else(|| w.to_string())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn normalize_plain(s: &str) -> String {
    let cleaned: String = s
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Bester Treffer in `items` (ID, Name) für den gesprochenen Namen – oder None.
fn best_match<'a>(query: &str, items: &'a [(String, String)]) -> Option<&'a (String, String)> {
    let q = simplify(query);
    if q.is_empty() {
        return None;
    }
    let mut best: Option<(&(String, String), f64)> = None;
    for item in items {
        let n = simplify(&item.1);
        let id = simplify(&item.0);
        let mut score = jaro_winkler(&q, &n).max(jaro_winkler(&q, &id) - 0.02);
        if n == q || id == q {
            score = 1.0;
        } else if n.split(' ').any(|w| w == q) || (q.len() >= 4 && n.contains(&q)) {
            score = score.max(0.93);
        } else if n.len() >= 4 && q.contains(&n) {
            score = score.max(0.9);
        }
        if best.is_none_or(|(_, s)| score > s) {
            best = Some((item, score));
        }
    }
    best.filter(|(_, s)| *s >= 0.86).map(|(i, _)| i)
}

fn strip_words(s: &str, words: &[&str]) -> String {
    s.split_whitespace()
        .filter(|w| !words.contains(w))
        .collect::<Vec<_>>()
        .join(" ")
}

fn has_any(s: &str, words: &[&str]) -> bool {
    s.split_whitespace().any(|w| words.contains(&w))
}

// ───────────────────────── Befehle erkennen ─────────────────────────

const MASTER_WORDS: &[&str] = &[
    "volume",
    "master",
    "everything",
    "all",
    "computer",
    "pc",
    "system",
    "sound",
    "it",
];
const UP: &[&str] = &["up", "louder", "higher", "increase", "raise"];
const DOWN: &[&str] = &["down", "quieter", "lower", "softer", "decrease", "reduce"];

/// Text -> Befehle. `None` = nicht verstanden.
pub fn interpret(text: &str, ctx: &Context) -> Option<Outcome> {
    let s = normalize(text);
    if s.is_empty() {
        return None;
    }
    let words: Vec<&str> = s.split_whitespace().collect();
    let first = words[0];

    // Spotify-Like
    if (has_any(&s, &["like", "love", "save"]) && has_any(&s, &["song", "track", "this", "it"]))
        || s == "like"
        || s == "heart"
    {
        return Outcome::one(cmd("spotify.like"), "Liked the song in Spotify");
    }

    // Mikrofon
    if has_any(&s, &["mic", "microphone", "mike"]) {
        let want_muted = if has_any(&s, &["unmute", "on", "enable"]) {
            false
        } else if has_any(&s, &["mute", "off", "disable", "silence"]) {
            true
        } else {
            !ctx.mic_muted.unwrap_or(false)
        };
        if ctx.mic_muted == Some(want_muted) {
            return Outcome::none(if want_muted {
                "Mic is already muted"
            } else {
                "Mic is already on"
            });
        }
        return Outcome::one(
            cmd("mic.toggleMute"),
            if want_muted {
                "Muted the mic"
            } else {
                "Mic is on"
            },
        );
    }

    // Sperren / Bildschirm
    if first == "lock" {
        return Outcome::one(cmd("power.lock"), "Locked the PC");
    }
    if has_any(&s, &["screen", "monitor", "display", "monitors", "screens"])
        && has_any(&s, &["off", "sleep"])
    {
        return Outcome::one(cmd("power.monitorOff"), "Screen off");
    }
    if has_any(&s, &["screenshot", "snip"]) || s.contains("screen shot") {
        return Outcome::one(
            json!({"type":"cmd","action":"keys.send","combo":"win+shift+s"}),
            "Screenshot",
        );
    }

    // Virtuelle Desktops
    if has_any(&s, &["desktop", "desktops"]) && !has_any(&s, &["open", "launch", "start"]) {
        let (combo, say) = if has_any(&s, &["next", "right", "forward"]) {
            ("win+ctrl+right", "Next desktop")
        } else if has_any(&s, &["previous", "left", "back", "last"]) {
            ("win+ctrl+left", "Previous desktop")
        } else if has_any(&s, &["new", "create", "add"]) {
            ("win+ctrl+d", "New desktop")
        } else if has_any(&s, &["close"]) {
            ("win+ctrl+f4", "Closed desktop")
        } else if has_any(&s, &["show", "overview", "all"]) {
            ("win+tab", "Task view")
        } else {
            ("win+d", "Show desktop")
        };
        return Outcome::one(
            json!({"type":"cmd","action":"keys.send","combo":combo}),
            say,
        );
    }

    // Soundboard
    if has_any(&s, &["sound", "sounds", "soundboard"])
        && !has_any(&s, &["volume", "louder", "quieter", "up", "down"])
    {
        if has_any(&s, &["stop", "silence"]) {
            return Outcome::one(cmd("soundboard.stop"), "Stopped all sounds");
        }
        if has_any(&s, &["random", "any"]) {
            return Outcome::one(cmd("soundboard.random"), "Random sound");
        }
        let name = strip_words(
            &s,
            &[
                "play",
                "the",
                "a",
                "sound",
                "sounds",
                "soundboard",
                "effect",
            ],
        );
        return match best_match(&name, &ctx.sounds) {
            Some((id, n)) => Outcome::one(
                cmd_target("soundboard.play", id),
                format!("Playing sound “{n}”"),
            ),
            None => Outcome::none(format!("No sound called “{name}”")),
        };
    }

    // Medien
    if matches!(s.as_str(), "next" | "skip" | "skip it" | "next one")
        || (has_any(&s, &["next", "skip"]) && has_any(&s, &["song", "track", "one", "this"]))
    {
        return Outcome::one(cmd("media.next"), "Next song");
    }
    if matches!(s.as_str(), "previous" | "back" | "go back")
        || (has_any(&s, &["previous", "last", "back"]) && has_any(&s, &["song", "track", "one"]))
    {
        return Outcome::one(cmd("media.previous"), "Previous song");
    }
    if matches!(
        s.as_str(),
        "pause"
            | "stop"
            | "stop music"
            | "stop the music"
            | "pause music"
            | "pause the music"
            | "pause it"
            | "shut up"
            | "be quiet"
    ) {
        return if ctx.playing == Some(false) {
            Outcome::none("Already paused")
        } else {
            Outcome::one(cmd("media.playPause"), "Paused")
        };
    }
    if matches!(
        s.as_str(),
        "play" | "resume" | "continue" | "play music" | "play it" | "unpause" | "play the music"
    ) {
        return if ctx.playing == Some(true) {
            Outcome::none("Already playing")
        } else {
            Outcome::one(cmd("media.playPause"), "Playing")
        };
    }

    // Programme öffnen / wechseln
    if matches!(first, "open" | "launch" | "start" | "run") {
        let name = strip_words(
            &words[1..].join(" "),
            &["the", "app", "program", "game", "my"],
        );
        if let Some((id, n)) = best_match(&name, &ctx.windows) {
            return Outcome::one(cmd_target("window.focus", id), format!("Switched to {n}"));
        }
        return match best_match(&name, &ctx.launcher) {
            Some((id, n)) => Outcome::one(cmd_target("app.launch", id), format!("Opening {n}")),
            None => Outcome::none(format!("Couldn't find a program called “{name}”")),
        };
    }
    if matches!(first, "switch" | "focus" | "go" | "show" | "bring") {
        let name = strip_words(
            &s,
            &[
                "switch", "to", "focus", "on", "go", "show", "me", "bring", "up", "the", "app",
            ],
        );
        return match best_match(&name, &ctx.windows) {
            Some((id, n)) => {
                Outcome::one(cmd_target("window.focus", id), format!("Switched to {n}"))
            }
            None => match best_match(&name, &ctx.launcher) {
                Some((id, n)) => Outcome::one(cmd_target("app.launch", id), format!("Opening {n}")),
                None => Outcome::none(format!("“{name}” isn't open")),
            },
        };
    }

    // Playlist
    if first == "play" || first == "shuffle" {
        let shuffle = first == "shuffle" || has_any(&s, &["shuffle", "shuffled", "random"]);
        let name = strip_words(
            &words[1..].join(" "),
            &[
                "my", "the", "playlist", "songs", "music", "on", "spotify", "shuffle", "shuffled",
                "random", "in", "mode",
            ],
        );
        if ctx.playlists.is_empty() {
            return Outcome::none("Connect Spotify first to play playlists");
        }
        return match best_match(&name, &ctx.playlists) {
            Some((uri, n)) => Some(Outcome {
                commands: vec![
                    json!({"type":"cmd","action":"spotify.play","target":uri,"value": if shuffle {1.0} else {0.0}}),
                ],
                say: format!("Playing “{n}”{}", if shuffle { " (shuffle)" } else { "" }),
            }),
            None => Outcome::none(format!("No playlist called “{name}”")),
        };
    }

    // Lautstärke (zuletzt: "play bike two" soll keine Lautstärke 2 % werden)
    volume(&s, &words, ctx)
}

/// Lautstärke für alles oder eine App: "volume 50", "spotify to 30 percent", "discord louder", "mute chrome".
fn volume(s: &str, words: &[&str], ctx: &Context) -> Option<Outcome> {
    let mute = matches!(words[0], "mute" | "silence");
    let unmute = words[0] == "unmute";
    let number = find_number(words);
    let up = has_any(s, UP) || s.starts_with("turn up");
    let down = has_any(s, DOWN) || s.starts_with("turn down");
    let max = has_any(s, &["max", "maximum", "full"]);
    let is_volume =
        mute || unmute || number.is_some() || up || down || max || has_any(s, &["volume"]);
    if !is_volume {
        return None;
    }

    // Ziel: eine App oder alles
    let target_words = strip_words(
        s,
        &[
            "mute", "unmute", "silence", "set", "turn", "make", "the", "volume", "to", "at",
            "percent", "a", "bit", "little", "lot", "of", "for", "and", "please", "max", "maximum",
            "full", "level",
        ],
    );
    let target_words = strip_words(&target_words, UP);
    let target_words = strip_words(&target_words, DOWN);
    let target_words: String = target_words
        .split_whitespace()
        .filter(|w| w.parse::<u32>().is_err() && number_word(w).is_none())
        .collect::<Vec<_>>()
        .join(" ");

    let apps: Vec<(String, String)> = ctx
        .audio_apps
        .iter()
        .map(|a| (a.0.clone(), a.1.clone()))
        .collect();
    let (target_id, name, current, muted) =
        if target_words.is_empty() || MASTER_WORDS.contains(&target_words.as_str()) {
            let (v, m) = ctx.master.unwrap_or((0.5, false));
            ("master".to_string(), "Volume".to_string(), v, m)
        } else {
            match best_match(&target_words, &apps) {
                Some((id, n)) => {
                    let a = ctx.audio_apps.iter().find(|a| &a.0 == id)?;
                    (id.clone(), n.clone(), a.2, a.3)
                }
                None => {
                    return Outcome::none(format!(
                        "“{target_words}” isn't playing any sound right now"
                    ))
                }
            }
        };

    if mute || unmute {
        if muted == mute {
            return Outcome::none(format!(
                "{name} is already {}",
                if mute { "muted" } else { "on" }
            ));
        }
        return Outcome::one(
            cmd_target("audio.toggleMute", &target_id),
            format!("{} {name}", if mute { "Muted" } else { "Unmuted" }),
        );
    }

    let step = if has_any(s, &["lot", "much"]) {
        0.25
    } else if has_any(s, &["bit", "little", "slightly"]) {
        0.05
    } else {
        0.1
    };
    let value = if max {
        1.0
    } else if let Some(n) = number.filter(|_| !up && !down || !s.contains("by")) {
        n as f32 / 100.0
    } else if up {
        (current + step).min(1.0)
    } else if down {
        (current - step).max(0.0)
    } else {
        return Outcome::none(format!("{name} is at {}%", (current * 100.0).round()));
    };
    // als f64 mit 2 Nachkommastellen, damit im JSON 0.55 statt 0.550000011920929 steht
    let value = (value as f64 * 100.0).round() / 100.0;
    let mut commands =
        vec![json!({"type":"cmd","action":"audio.setVolume","target":target_id,"value":value})];
    // Lauter machen hebt Stummschaltung auf
    if muted && value > 0.0 {
        commands.push(cmd_target("audio.toggleMute", &target_id));
    }
    Some(Outcome {
        commands,
        say: format!("{name} {}%", (value * 100.0).round()),
    })
}

/// Hinweise für Whisper: diese Wörter kommen oft vor (verbessert die Erkennung von Namen).
#[cfg_attr(not(feature = "voice"), allow(dead_code))]
pub fn prompt_hint(ctx: &Context) -> String {
    let mut names: Vec<&str> = Vec::new();
    names.extend(ctx.audio_apps.iter().map(|a| a.1.as_str()));
    names.extend(ctx.playlists.iter().take(30).map(|p| p.1.as_str()));
    names.extend(ctx.windows.iter().map(|w| w.1.as_str()));
    names.dedup();
    let names = names.join(", ");
    format!(
        "Voice commands for a PC: volume up, volume down, set volume to 50 percent, Spotify louder, next song, \
         previous song, pause, play, mute mic, unmute mic, like this song, open Discord, switch to Chrome, \
         play playlist, take a screenshot, lock the PC. Names: {names}."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> Context {
        Context {
            audio_apps: vec![
                ("spotify".into(), "Spotify".into(), 0.8, false),
                ("discord".into(), "Discord".into(), 0.5, false),
                ("chrome".into(), "Chrome".into(), 0.3, true),
            ],
            master: Some((0.6, false)),
            mic_muted: Some(false),
            playing: Some(true),
            launcher: vec![
                ("l1".into(), "Discord".into()),
                ("l2".into(), "Steam".into()),
                ("l3".into(), "Visual Studio Code".into()),
                ("l4".into(), "Rocket League".into()),
            ],
            windows: vec![
                ("brave".into(), "Brave".into()),
                ("discord".into(), "Discord".into()),
            ],
            playlists: vec![
                ("spotify:playlist:a".into(), "Bike 2".into()),
                ("spotify:playlist:b".into(), "Never Ending Story".into()),
                ("spotify:playlist:c".into(), "Hausi Playlist".into()),
            ],
            sounds: vec![
                ("s1".into(), "goon".into()),
                ("s2".into(), "levi fireworks".into()),
            ],
            info: String::new(),
        }
    }

    fn actions(text: &str) -> Vec<String> {
        interpret(text, &ctx())
            .map(|o| o.commands.iter().map(|c| c.to_string()).collect())
            .unwrap_or_default()
    }

    fn first(text: &str) -> Value {
        interpret(text, &ctx())
            .and_then(|o| o.commands.into_iter().next())
            .unwrap_or(Value::Null)
    }

    #[test]
    fn normalizes() {
        assert_eq!(
            normalize("Hey Deck, set the volume to 50%!"),
            "set the volume to 50 percent"
        );
        assert_eq!(normalize("Deck: next song."), "next song");
        assert_eq!(normalize("Could you please pause"), "pause");
    }

    #[test]
    fn media() {
        assert_eq!(first("Next song")["action"], "media.next");
        assert_eq!(first("skip")["action"], "media.next");
        assert_eq!(first("Previous track.")["action"], "media.previous");
        assert_eq!(first("Pause.")["action"], "media.playPause");
        assert!(actions("Resume").is_empty(), "läuft schon -> nichts tun");
        assert_eq!(first("Like this song")["action"], "spotify.like");
    }

    #[test]
    fn volume_master_and_apps() {
        let v = first("Set the volume to 50%");
        assert_eq!(
            (
                v["action"].as_str(),
                v["target"].as_str(),
                v["value"].as_f64()
            ),
            (Some("audio.setVolume"), Some("master"), Some(0.5))
        );
        let v = first("volume fifty five");
        assert_eq!(v["value"].as_f64(), Some(0.55));
        let v = first("Spotify to 30 percent");
        assert_eq!(
            (v["target"].as_str(), v["value"].as_f64()),
            (Some("spotify"), Some(0.3))
        );
        let v = first("Make Discord louder");
        assert_eq!(
            (v["target"].as_str(), v["value"].as_f64()),
            (Some("discord"), Some(0.6))
        );
        let v = first("volume down a bit");
        assert_eq!(
            (v["target"].as_str(), v["value"].as_f64()),
            (Some("master"), Some(0.55))
        );
        let v = first("Turn it up");
        assert_eq!(v["value"].as_f64(), Some(0.7));
        assert_eq!(first("mute discord")["action"], "audio.toggleMute");
        assert!(actions("mute chrome").is_empty(), "schon stumm");
        assert_eq!(first("Unmute Chrome")["target"], "chrome");
        // Lauter auf eine stumme App: Lautstärke + Stummschaltung aufheben
        assert_eq!(actions("chrome louder").len(), 2);
        assert_eq!(first("max volume")["value"].as_f64(), Some(1.0));
        let o = interpret("steam volume 20", &ctx()).unwrap();
        assert!(o.commands.is_empty() && o.say.contains("isn't playing"));
    }

    #[test]
    fn mic_lock_screenshot_desktops() {
        assert_eq!(first("Mute my mic")["action"], "mic.toggleMute");
        assert!(
            actions("unmute microphone").is_empty(),
            "Mikro ist schon an"
        );
        assert_eq!(first("Lock the PC")["action"], "power.lock");
        assert_eq!(first("turn the screen off")["action"], "power.monitorOff");
        assert_eq!(first("Take a screenshot")["combo"], "win+shift+s");
        assert_eq!(first("next desktop")["combo"], "win+ctrl+right");
    }

    #[test]
    fn apps_playlists_sounds() {
        let v = first("Open Discord");
        assert_eq!(
            (v["action"].as_str(), v["target"].as_str()),
            (Some("window.focus"), Some("discord")),
            "läuft schon -> Fokus"
        );
        let v = first("launch rocket league");
        assert_eq!(
            (v["action"].as_str(), v["target"].as_str()),
            (Some("app.launch"), Some("l4"))
        );
        assert_eq!(first("open vs code")["target"], Value::Null, "zu weit weg");
        assert_eq!(first("open visual studio code")["target"], "l3");
        assert_eq!(first("switch to brave")["target"], "brave");
        let v = first("Play my bike two playlist");
        assert_eq!(
            (
                v["action"].as_str(),
                v["target"].as_str(),
                v["value"].as_f64()
            ),
            (Some("spotify.play"), Some("spotify:playlist:a"), Some(0.0))
        );
        let v = first("shuffle never ending story");
        assert_eq!(
            (v["target"].as_str(), v["value"].as_f64()),
            (Some("spotify:playlist:b"), Some(1.0))
        );
        assert_eq!(first("play sound goon")["target"], "s1");
        assert_eq!(first("stop all sounds")["action"], "soundboard.stop");
        assert!(interpret("what's the weather", &ctx()).is_none());
        assert!(
            interpret("shutdown the computer", &ctx()).is_none(),
            "nie per Stimme"
        );
    }

    /// Alle Beispiele aus der README müssen etwas tun.
    #[test]
    fn readme_examples_work() {
        for t in [
            "next song",
            "pause",
            "volume up",
            "volume 30",
            "spotify to 50 percent",
            "mute discord",
            "mute my mic",
            "open discord",
            "switch to discord",
            "play my bike two playlist",
            "shuffle hausi",
            "like this song",
            "take a screenshot",
            "lock the pc",
            "next desktop",
            "play sound goon",
        ] {
            assert!(!actions(t).is_empty(), "README-Beispiel tut nichts: {t}");
        }
    }
}
