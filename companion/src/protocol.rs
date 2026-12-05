//! Nachrichten zwischen iPad und PC (JSON über WebSocket).

use serde::{Deserialize, Serialize};

use crate::media::MediaState;

/// iPad -> PC
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ClientMsg {
    /// Erste Nachricht nach dem Verbinden. Ohne gültigen Code wird getrennt.
    Hello {
        token: String,
        device: Option<String>,
    },
    /// Ein Befehl, z. B. `{"type":"cmd","action":"media.playPause"}` oder
    /// `{"type":"cmd","action":"audio.setVolume","target":"spotify","value":0.5}`
    Cmd {
        action: String,
        target: Option<String>,
        value: Option<f32>,
        combo: Option<String>,
    },
}

/// PC -> iPad
#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ServerMsg<'a> {
    Welcome { pc: &'a str, version: &'a str },
    Error { message: &'a str },
    State { media: Option<&'a MediaState> },
}

impl ServerMsg<'_> {
    pub fn json(&self) -> String {
        serde_json::to_string(self).expect("ServerMsg ist immer serialisierbar")
    }
}
