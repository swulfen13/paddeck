//! Brücke zu Potato Clips: holt die Sound-Liste über dessen eingebaute Fernbedienung
//! (HTTP auf 127.0.0.1:8765 ff.) und leitet Befehle vom iPad weiter. So laufen die Sounds
//! wie gewohnt über Potato Clips – also auch ins virtuelle Mikro für Discord.

use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use serde::{Deserialize, Serialize};

const POLL_ONLINE: Duration = Duration::from_millis(1200);
const POLL_OFFLINE: Duration = Duration::from_secs(5);

#[derive(Debug)]
pub enum PotatoCmd {
    Play { id: String },
    Stop,
    Random,
    Clip,
    VoiceToggle,
}

impl PotatoCmd {
    pub fn parse(action: &str, target: Option<String>) -> Option<Self> {
        Some(match action {
            "soundboard.play" => Self::Play { id: target? },
            "soundboard.stop" => Self::Stop,
            "soundboard.random" => Self::Random,
            "soundboard.clip" => Self::Clip,
            "soundboard.voiceToggle" => Self::VoiceToggle,
            _ => return None,
        })
    }

    fn path(&self) -> String {
        match self {
            Self::Play { id } => format!("play/{}", encode(id)),
            Self::Stop => "stop".into(),
            Self::Random => "random".into(),
            Self::Clip => "clip".into(),
            Self::VoiceToggle => "voice/toggle".into(),
        }
    }
}

/// Nur Buchstaben, Ziffern und - _ unverändert lassen, alles andere %-kodieren.
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
pub struct Sound {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub folder: String,
    #[serde(default)]
    pub fav: bool,
    #[serde(default)]
    pub playing: bool,
}

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq, Default)]
pub struct Voice {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub preset: String,
}

/// Was wir aus /api/state von Potato Clips brauchen.
#[derive(Debug, Deserialize)]
struct RemoteState {
    #[serde(default)]
    sounds: Vec<Sound>,
    #[serde(default)]
    voice: Voice,
    #[serde(default)]
    recording: bool,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct SoundboardState {
    #[serde(rename = "type")]
    pub kind: &'static str,
    /// false = Potato Clips läuft nicht oder die Fernbedienung ist aus
    pub available: bool,
    pub hint: Option<String>,
    pub sounds: Vec<Sound>,
    pub voice: Voice,
    pub recording: bool,
}

#[derive(Debug, Deserialize)]
struct PotatoConfig {
    #[serde(default)]
    remote_enabled: bool,
    #[serde(default)]
    api_enabled: bool,
    #[serde(default)]
    remote_port: Option<u16>,
    #[serde(default)]
    remote_token: String,
}

/// Installierte Version zuerst, dann die Entwickler-Version in "claude projekts".
fn config_candidates() -> Vec<PathBuf> {
    let mut list = Vec::new();
    if let Ok(p) = std::env::var("POTATO_CLIPS_DATA") {
        list.push(PathBuf::from(p).join("config.json"));
    }
    if let Ok(p) = std::env::var("APPDATA") {
        list.push(PathBuf::from(p).join("Potato Clips").join("config.json"));
    }
    if let Ok(p) = std::env::var("USERPROFILE") {
        list.push(
            PathBuf::from(p)
                .join("claude projekts")
                .join("soundclip")
                .join("data")
                .join("config.json"),
        );
    }
    list
}

struct Link {
    agent: ureq::Agent,
    /// Port, unter dem Potato Clips zuletzt geantwortet hat
    port: Option<u16>,
}

impl Link {
    fn new() -> Self {
        Self {
            agent: ureq::AgentBuilder::new()
                .timeout(Duration::from_millis(800))
                .build(),
            port: None,
        }
    }

    /// Erste lesbare Config mit Token.
    fn config(&self) -> Result<PotatoConfig, String> {
        for path in config_candidates() {
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            if let Ok(cfg) = serde_json::from_str::<PotatoConfig>(&text) {
                if !cfg.remote_token.is_empty() {
                    return Ok(cfg);
                }
            }
        }
        Err("Potato Clips nicht gefunden".into())
    }

    fn get_state(&mut self) -> Result<RemoteState, String> {
        let cfg = self.config()?;
        if !cfg.remote_enabled && !cfg.api_enabled {
            return Err("In Potato Clips unter Einstellungen die Fernbedienung einschalten".into());
        }
        let base = cfg.remote_port.unwrap_or(8765);
        // Potato Clips weicht auf die nächsten Ports aus, wenn 8765 belegt ist.
        let ports: Vec<u16> = self.port.into_iter().chain(base..base + 10).collect();
        for port in ports {
            let url = format!("http://127.0.0.1:{port}/api/state");
            let Ok(resp) = self
                .agent
                .get(&url)
                .set("X-Token", &cfg.remote_token)
                .call()
            else {
                continue;
            };
            let Ok(text) = resp.into_string() else {
                continue;
            };
            if let Ok(state) = serde_json::from_str::<RemoteState>(&text) {
                self.port = Some(port);
                return Ok(state);
            }
        }
        self.port = None;
        Err("Potato Clips läuft nicht".into())
    }

    fn send(&mut self, cmd: &PotatoCmd) {
        let (Ok(cfg), Some(port)) = (self.config(), self.port) else {
            println!("Soundboard: Potato Clips nicht erreichbar");
            return;
        };
        let url = format!("http://127.0.0.1:{port}/api/{}", cmd.path());
        if let Err(e) = self
            .agent
            .post(&url)
            .set("X-Token", &cfg.remote_token)
            .call()
        {
            println!("Soundboard-Befehl fehlgeschlagen: {e}");
        }
    }
}

pub fn spawn<F>(publish: F) -> mpsc::Sender<PotatoCmd>
where
    F: Fn(&'static str, String) + Send + 'static,
{
    let (tx, rx) = mpsc::channel::<PotatoCmd>();
    std::thread::Builder::new()
        .name("paddeck-potato".into())
        .spawn(move || {
            let mut link = Link::new();
            let mut last: Option<SoundboardState> = None;
            let mut wait = Duration::ZERO;
            loop {
                match rx.recv_timeout(wait) {
                    Ok(cmd) => {
                        link.send(&cmd);
                        std::thread::sleep(Duration::from_millis(120)); // "spielt gerade" mitnehmen
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
                let state = match link.get_state() {
                    Ok(s) => SoundboardState {
                        kind: "soundboard",
                        available: true,
                        hint: None,
                        sounds: s.sounds,
                        voice: s.voice,
                        recording: s.recording,
                    },
                    Err(hint) => SoundboardState {
                        kind: "soundboard",
                        available: false,
                        hint: Some(hint),
                        sounds: vec![],
                        voice: Voice::default(),
                        recording: false,
                    },
                };
                wait = if state.available {
                    POLL_ONLINE
                } else {
                    POLL_OFFLINE
                };
                if last.as_ref() != Some(&state) {
                    if let Ok(json) = serde_json::to_string(&state) {
                        publish("soundboard", json);
                    }
                    last = Some(state);
                }
            }
        })
        .expect("Potato-Thread konnte nicht starten");
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands() {
        assert_eq!(
            PotatoCmd::parse("soundboard.play", Some("f96ee2b7b7".into()))
                .unwrap()
                .path(),
            "play/f96ee2b7b7"
        );
        assert_eq!(
            PotatoCmd::parse("soundboard.play", Some("a b/c".into()))
                .unwrap()
                .path(),
            "play/a%20b%2Fc"
        );
        assert!(PotatoCmd::parse("soundboard.play", None).is_none());
        assert_eq!(
            PotatoCmd::parse("soundboard.voiceToggle", None)
                .unwrap()
                .path(),
            "voice/toggle"
        );
    }

    #[test]
    fn parses_potato_state() {
        let json = r##"{"theme":"dark","sounds":[{"id":"1","name":"goon","color":"#2ec4b6","folder":"","fav":false,"playing":true}],
            "voice":{"enabled":true,"preset":"robot"},"recording":false,"apps":[]}"##;
        let s: RemoteState = serde_json::from_str(json).unwrap();
        assert_eq!(s.sounds[0].name, "goon");
        assert!(s.sounds[0].playing && s.voice.enabled);
    }
}
