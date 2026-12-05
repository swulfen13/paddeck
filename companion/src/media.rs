//! Mediensteuerung über die Windows "System Media Transport Controls" (SMTC).
//! Damit gehen Spotify, Browser, Windows-Mediaplayer usw. – alles, was in
//! Windows im Lautstärke-Popup mit Titel angezeigt wird.
//!
//! Alle Funktionen hier blockieren kurz: immer aus `spawn_blocking` aufrufen.

use serde::Serialize;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaState {
    pub title: String,
    pub artist: String,
    pub album: String,
    /// Kurzname der App, z. B. "Spotify" oder "chrome"
    pub app: String,
    pub playing: bool,
    /// Songlänge in ms (0 = unbekannt)
    pub duration_ms: u64,
    /// Position im Song in ms zum Zeitpunkt dieser Nachricht (für Lyrics)
    pub position_ms: u64,
}

impl MediaState {
    /// Erkennt Songwechsel (für das Cover).
    pub fn track_key(&self) -> String {
        format!("{}|{}|{}", self.title, self.artist, self.album)
    }
}

/// Albumcover als Bild-Bytes.
pub struct Cover {
    pub mime: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Copy)]
pub enum MediaAction {
    PlayPause,
    Next,
    Previous,
}

impl MediaAction {
    pub fn parse(action: &str) -> Option<Self> {
        match action {
            "media.playPause" => Some(Self::PlayPause),
            "media.next" => Some(Self::Next),
            "media.previous" => Some(Self::Previous),
            _ => None,
        }
    }
}

#[cfg(windows)]
mod imp {
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{Cover, MediaAction, MediaState};
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    };
    use windows::Storage::Streams::DataReader;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
        VIRTUAL_KEY, VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK,
    };

    /// Windows-Zeit (100 ns seit 1601) für "jetzt"
    fn now_filetime() -> i64 {
        let since_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        (since_unix.as_nanos() / 100) as i64 + 116_444_736_000_000_000
    }

    fn session() -> Option<Session> {
        let manager = Manager::RequestAsync().ok()?.get().ok()?;
        manager.GetCurrentSession().ok()
    }

    fn short_app_name(id: &str) -> String {
        // "Spotify.exe" -> "Spotify", "Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic" -> "Microsoft.ZuneMusic"
        let last = id.rsplit('!').next().unwrap_or(id);
        last.trim_end_matches(".exe")
            .trim_end_matches(".EXE")
            .to_string()
    }

    pub fn state() -> Option<MediaState> {
        let s = session()?;
        let props = s.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
        let playing = s
            .GetPlaybackInfo()
            .and_then(|i| i.PlaybackStatus())
            .map(|st| st == Status::Playing)
            .unwrap_or(false);

        // Windows meldet "Position X zum Zeitpunkt Y" – bis jetzt hochrechnen.
        let (duration_ms, position_ms) = s
            .GetTimelineProperties()
            .ok()
            .map(|t| {
                let end = t.EndTime().map(|d| d.Duration).unwrap_or(0);
                let start = t.StartTime().map(|d| d.Duration).unwrap_or(0);
                let mut pos = t.Position().map(|d| d.Duration).unwrap_or(0) - start;
                if playing {
                    if let Ok(updated) = t.LastUpdatedTime() {
                        let elapsed = now_filetime() - updated.UniversalTime;
                        if (0..6 * 60 * 60 * 10_000_000).contains(&elapsed) {
                            pos += elapsed;
                        }
                    }
                }
                let dur = (end - start).max(0);
                let pos = pos.clamp(0, if dur > 0 { dur } else { i64::MAX });
                ((dur / 10_000) as u64, (pos / 10_000) as u64)
            })
            .unwrap_or((0, 0));

        Some(MediaState {
            title: props.Title().map(|t| t.to_string()).unwrap_or_default(),
            artist: props.Artist().map(|t| t.to_string()).unwrap_or_default(),
            album: props
                .AlbumTitle()
                .map(|t| t.to_string())
                .unwrap_or_default(),
            app: s
                .SourceAppUserModelId()
                .map(|t| short_app_name(&t.to_string()))
                .unwrap_or_default(),
            playing,
            duration_ms,
            position_ms,
        })
    }

    pub fn cover() -> Option<Cover> {
        let s = session()?;
        let props = s.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
        let stream = props.Thumbnail().ok()?.OpenReadAsync().ok()?.get().ok()?;
        let size = stream.Size().ok()?;
        if size == 0 || size > 4_000_000 {
            return None;
        }
        let mime = stream
            .ContentType()
            .map(|m| m.to_string())
            .ok()
            .filter(|m| m.starts_with("image/"))
            .unwrap_or_else(|| "image/jpeg".into());
        let reader = DataReader::CreateDataReader(&stream).ok()?;
        reader.LoadAsync(size as u32).ok()?.get().ok()?;
        let mut bytes = vec![0u8; size as usize];
        reader.ReadBytes(&mut bytes).ok()?;
        Some(Cover { mime, bytes })
    }

    pub fn run(action: MediaAction) {
        let done = session().and_then(|s| {
            let op = match action {
                MediaAction::PlayPause => s.TryTogglePlayPauseAsync(),
                MediaAction::Next => s.TrySkipNextAsync(),
                MediaAction::Previous => s.TrySkipPreviousAsync(),
            };
            op.ok()?.get().ok()
        });
        // Keine Sitzung oder App lehnt ab: klassische Medientaste drücken.
        if done != Some(true) {
            let vk = match action {
                MediaAction::PlayPause => VK_MEDIA_PLAY_PAUSE,
                MediaAction::Next => VK_MEDIA_NEXT_TRACK,
                MediaAction::Previous => VK_MEDIA_PREV_TRACK,
            };
            tap_key(vk);
        }
    }

    fn key(vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: 0,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    fn tap_key(vk: VIRTUAL_KEY) {
        let inputs = [key(vk, KEYBD_EVENT_FLAGS(0)), key(vk, KEYEVENTF_KEYUP)];
        unsafe {
            SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    //! Platzhalter, damit sich das Projekt auch außerhalb von Windows bauen lässt.
    use super::{Cover, MediaAction, MediaState};
    pub fn state() -> Option<MediaState> {
        None
    }
    pub fn cover() -> Option<Cover> {
        None
    }
    pub fn run(action: MediaAction) {
        println!("(kein Windows) Befehl ignoriert: {action:?}");
    }
}

pub use imp::{cover, run, state};
