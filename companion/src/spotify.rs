//! Spotify-Anbindung über die offizielle Web-API: deine Playlists laden und abspielen.
//!
//! Anmeldung (einmalig): Du legst auf developer.spotify.com eine eigene App an
//! (Redirect-URI `http://127.0.0.1:39872/callback`) und gibst die Client-ID auf dem iPad ein.
//! Die Companion öffnet dann am PC den Browser, du meldest dich bei Spotify an, und das
//! Ergebnis landet hier (PKCE – kein geheimer Schlüssel nötig). Gespeichert wird nur die
//! Client-ID und ein Refresh-Token in `spotify.json` neben der .exe.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

pub const CALLBACK_PORT: u16 = 39872;
const REDIRECT_URI: &str = "http://127.0.0.1:39872/callback";
const SCOPES: &str = "playlist-read-private playlist-read-collaborative user-read-playback-state user-modify-playback-state";
const API: &str = "https://api.spotify.com/v1";
const REFRESH_EVERY: Duration = Duration::from_secs(5 * 60);
const LOGIN_TIMEOUT: Duration = Duration::from_secs(5 * 60);

#[derive(Debug)]
pub enum SpotifyCmd {
    /// Anmeldung starten (öffnet den Browser am PC)
    Connect {
        client_id: String,
    },
    /// Playlist (spotify:playlist:…) abspielen, optional zufällig
    Play {
        uri: String,
        shuffle: bool,
    },
    Refresh,
    Disconnect,
    /// intern: Code aus dem Browser-Callback
    Callback {
        code: String,
        state: String,
    },
    /// intern: Anmeldung abgebrochen / Fehler im Callback
    CallbackFailed(String),
}

impl SpotifyCmd {
    pub fn parse(action: &str, target: Option<String>, value: Option<f32>) -> Option<Self> {
        Some(match action {
            "spotify.connect" => Self::Connect {
                client_id: target?.trim().to_string(),
            },
            "spotify.play" => Self::Play {
                uri: target?,
                shuffle: value.unwrap_or(0.0) > 0.5,
            },
            "spotify.refresh" => Self::Refresh,
            "spotify.disconnect" => Self::Disconnect,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Playlist {
    pub uri: String,
    pub name: String,
    pub image: Option<String>,
    pub tracks: u64,
    pub owner: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SpotifyState {
    #[serde(rename = "type")]
    pub kind: &'static str,
    /// "setup" = Client-ID fehlt, "login" = Anmeldung läuft/nötig, "ready", "error"
    pub status: &'static str,
    pub message: Option<String>,
    pub client_id: Option<String>,
    /// Anmelde-Link, solange eine Anmeldung läuft (zum Öffnen in einem anderen Browser)
    pub auth_url: Option<String>,
    pub playlists: Vec<Playlist>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Saved {
    client_id: String,
    #[serde(default)]
    refresh_token: String,
}

fn saved_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("spotify.json")
}

fn load_saved() -> Option<Saved> {
    serde_json::from_str(&std::fs::read_to_string(saved_path()).ok()?).ok()
}

fn store(saved: &Saved) {
    if let Ok(text) = serde_json::to_string_pretty(saved) {
        let _ = std::fs::write(saved_path(), text);
    }
}

/// Prozent-Kodierung für URL-Parameter (RFC 3986, unreservierte Zeichen bleiben).
pub fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

fn random_string(len: usize) -> String {
    const CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    (0..len)
        .map(|_| CHARS[rand::random::<usize>() % CHARS.len()] as char)
        .collect()
}

/// PKCE: code_challenge = base64url(sha256(verifier))
pub fn challenge(verifier: &str) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// Holt `name=wert` aus einer Query wie "code=abc&state=xyz".
fn query_value(query: &str, name: &str) -> Option<String> {
    query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        (k == name).then(|| percent_decode(v))
    })
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
                match hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                    Some(b) => {
                        out.push(b);
                        i += 3;
                        continue;
                    }
                    None => out.push(b'%'),
                }
            }
            b'+' => out.push(b' '),
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Wartet einmalig auf den Browser-Rückruf von Spotify auf 127.0.0.1:39872.
fn listen_for_callback(tx: Sender<SpotifyCmd>) {
    std::thread::spawn(move || {
        let listener = match TcpListener::bind(("127.0.0.1", CALLBACK_PORT)) {
            Ok(l) => l,
            Err(e) => {
                let _ = tx.send(SpotifyCmd::CallbackFailed(format!(
                    "Port {CALLBACK_PORT} belegt: {e}"
                )));
                return;
            }
        };
        let _ = listener.set_nonblocking(true);
        let started = Instant::now();
        while started.elapsed() < LOGIN_TIMEOUT {
            let (mut stream, _) = match listener.accept() {
                Ok(c) => c,
                Err(_) => {
                    std::thread::sleep(Duration::from_millis(200));
                    continue;
                }
            };
            let _ = stream.set_nonblocking(false);
            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
            let mut buf = [0u8; 4096];
            let n = stream.read(&mut buf).unwrap_or(0);
            let request = String::from_utf8_lossy(&buf[..n]);
            let path = request.split_whitespace().nth(1).unwrap_or("");
            let Some(query) = path.strip_prefix("/callback?") else {
                let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
                continue;
            };
            let (title, text) = if let Some(code) = query_value(query, "code") {
                let state = query_value(query, "state").unwrap_or_default();
                let _ = tx.send(SpotifyCmd::Callback { code, state });
                (
                    "Fertig!",
                    "PadDeck ist jetzt mit Spotify verbunden. Du kannst dieses Fenster schließen.",
                )
            } else {
                let err = query_value(query, "error").unwrap_or_else(|| "unbekannt".into());
                let _ = tx.send(SpotifyCmd::CallbackFailed(format!(
                    "Spotify hat abgelehnt: {err}"
                )));
                (
                    "Nicht verbunden",
                    "Die Anmeldung wurde abgebrochen. Versuch es auf dem iPad noch einmal.",
                )
            };
            let html = format!(
                "<!doctype html><meta charset=utf-8><title>PadDeck</title>\
                 <body style=\"font-family:system-ui;background:#0E0F12;color:#ECEDEF;display:grid;place-items:center;height:100vh;margin:0\">\
                 <div style=\"text-align:center\"><h1 style=\"color:#B8F26B\">{title}</h1><p>{text}</p></div>"
            );
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{html}",
                html.len()
            );
            return;
        }
        let _ = tx.send(SpotifyCmd::CallbackFailed(
            "Anmeldung nicht abgeschlossen (Zeit abgelaufen)".into(),
        ));
    });
}

struct Session {
    saved: Saved,
    access_token: Option<(String, Instant)>,
    /// laufende Anmeldung: (state, verifier)
    pending: Option<(String, String)>,
    auth_url: Option<String>,
    playlists: Vec<Playlist>,
    status: &'static str,
    message: Option<String>,
}

impl Session {
    fn state(&self) -> SpotifyState {
        SpotifyState {
            kind: "spotify",
            status: self.status,
            message: self.message.clone(),
            client_id: (!self.saved.client_id.is_empty()).then(|| self.saved.client_id.clone()),
            auth_url: self.pending.as_ref().and(self.auth_url.clone()),
            playlists: self.playlists.clone(),
        }
    }

    fn token(&mut self) -> Result<String, String> {
        if let Some((t, until)) = &self.access_token {
            if Instant::now() < *until {
                return Ok(t.clone());
            }
        }
        if self.saved.refresh_token.is_empty() {
            return Err("Nicht angemeldet".into());
        }
        let body = format!(
            "grant_type=refresh_token&refresh_token={}&client_id={}",
            enc(&self.saved.refresh_token),
            enc(&self.saved.client_id)
        );
        let (status, text) = http::request(
            "POST",
            "https://accounts.spotify.com/api/token",
            None,
            Some(("application/x-www-form-urlencoded", &body)),
        )?;
        if status != 200 {
            if status == 400 {
                // Refresh-Token ungültig (z. B. Zugriff in Spotify entzogen): neu anmelden
                self.saved.refresh_token.clear();
                store(&self.saved);
            }
            return Err(format!("Token erneuern fehlgeschlagen ({status})"));
        }
        self.take_tokens(&text)
    }

    fn take_tokens(&mut self, text: &str) -> Result<String, String> {
        let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let access = v["access_token"]
            .as_str()
            .ok_or("keine access_token")?
            .to_string();
        let secs = v["expires_in"].as_u64().unwrap_or(3600).saturating_sub(60);
        if let Some(r) = v["refresh_token"].as_str() {
            self.saved.refresh_token = r.to_string();
            store(&self.saved);
        }
        self.access_token = Some((access.clone(), Instant::now() + Duration::from_secs(secs)));
        Ok(access)
    }

    fn api(
        &mut self,
        method: &str,
        path: &str,
        body: Option<&str>,
    ) -> Result<(u16, String), String> {
        let token = self.token()?;
        let url = if path.starts_with("https://") {
            path.to_string()
        } else {
            format!("{API}{path}")
        };
        let body = body.map(|b| ("application/json", b));
        let (status, text) = http::request(method, &url, Some(&token), body)?;
        if status == 401 {
            // Token abgelaufen: einmal erneuern und wiederholen
            self.access_token = None;
            let token = self.token()?;
            return http::request(method, &url, Some(&token), body);
        }
        Ok((status, text))
    }

    fn load_playlists(&mut self) -> Result<(), String> {
        let mut next = Some("/me/playlists?limit=50".to_string());
        let mut list = Vec::new();
        while let Some(path) = next.take() {
            let (status, text) = self.api("GET", &path, None)?;
            if status != 200 {
                return Err(api_error(status, &text));
            }
            let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
            for p in v["items"].as_array().into_iter().flatten() {
                let Some(uri) = p["uri"].as_str() else {
                    continue;
                };
                list.push(Playlist {
                    uri: uri.to_string(),
                    name: p["name"].as_str().unwrap_or("Playlist").to_string(),
                    image: p["images"]
                        .as_array()
                        .and_then(|imgs| imgs.first())
                        .and_then(|i| i["url"].as_str())
                        .map(str::to_string),
                    tracks: p["tracks"]["total"]
                        .as_u64()
                        .or_else(|| p["items"]["total"].as_u64())
                        .unwrap_or(0),
                    owner: p["owner"]["display_name"]
                        .as_str()
                        .unwrap_or("")
                        .to_string(),
                });
            }
            next = v["next"]
                .as_str()
                .map(str::to_string)
                .filter(|_| list.len() < 500);
        }
        self.playlists = list;
        Ok(())
    }

    fn play(&mut self, uri: &str, shuffle: bool) -> Result<(), String> {
        let body = serde_json::json!({ "context_uri": uri }).to_string();
        let device = self.pick_device()?;
        if let Some(id) = &device {
            let _ = self.api(
                "PUT",
                &format!("/me/player/shuffle?state={shuffle}&device_id={}", enc(id)),
                Some(""),
            );
        }
        let path = match &device {
            Some(id) => format!("/me/player/play?device_id={}", enc(id)),
            None => "/me/player/play".to_string(),
        };
        let (status, text) = self.api("PUT", &path, Some(&body))?;
        match status {
            200..=299 => Ok(()),
            404 => Err("Kein Spotify-Gerät aktiv – öffne Spotify am PC einmal kurz.".into()),
            _ => Err(api_error(status, &text)),
        }
    }

    /// Aktives Gerät, sonst dieser PC (Typ "Computer"), sonst das erste.
    fn pick_device(&mut self) -> Result<Option<String>, String> {
        let (status, text) = self.api("GET", "/me/player/devices", None)?;
        if status != 200 {
            return Ok(None);
        }
        let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        let devices = v["devices"].as_array().cloned().unwrap_or_default();
        let pick = devices
            .iter()
            .find(|d| d["is_active"].as_bool() == Some(true))
            .or_else(|| {
                devices
                    .iter()
                    .find(|d| d["type"].as_str() == Some("Computer"))
            })
            .or_else(|| devices.first());
        Ok(pick.and_then(|d| d["id"].as_str()).map(str::to_string))
    }

    fn start_login(&mut self, client_id: String, tx: &Sender<SpotifyCmd>) {
        if client_id.len() < 16 || !client_id.chars().all(|c| c.is_ascii_alphanumeric()) {
            self.status = "setup";
            self.message = Some(
                "Die Client-ID sieht nicht richtig aus (32 Zeichen aus dem Spotify-Dashboard)."
                    .into(),
            );
            return;
        }
        if client_id != self.saved.client_id {
            self.saved = Saved {
                client_id,
                refresh_token: String::new(),
            };
            store(&self.saved);
        }
        let verifier = random_string(64);
        let state = random_string(16);
        let url = format!(
            "https://accounts.spotify.com/authorize?response_type=code&client_id={}&scope={}&redirect_uri={}&state={}&code_challenge_method=S256&code_challenge={}",
            enc(&self.saved.client_id),
            enc(SCOPES),
            enc(REDIRECT_URI),
            enc(&state),
            challenge(&verifier)
        );
        self.pending = Some((state, verifier));
        self.auth_url = Some(url.clone());
        listen_for_callback(tx.clone());
        crate::launcher::open_url(&url);
        self.status = "login";
        self.message = Some(
            "Am PC hat sich der Browser geöffnet – dort bei Spotify anmelden und zustimmen.".into(),
        );
    }

    fn finish_login(&mut self, code: &str, state: &str) -> Result<(), String> {
        let (expected, verifier) = self.pending.take().ok_or("keine Anmeldung offen")?;
        if expected != state {
            return Err("Anmeldung passt nicht zusammen (state) – bitte nochmal".into());
        }
        let body = format!(
            "grant_type=authorization_code&code={}&redirect_uri={}&client_id={}&code_verifier={}",
            enc(code),
            enc(REDIRECT_URI),
            enc(&self.saved.client_id),
            enc(&verifier)
        );
        let (status, text) = http::request(
            "POST",
            "https://accounts.spotify.com/api/token",
            None,
            Some(("application/x-www-form-urlencoded", &body)),
        )?;
        if status != 200 {
            return Err(api_error(status, &text));
        }
        self.take_tokens(&text)?;
        Ok(())
    }

    /// Playlists neu laden und Status setzen.
    fn refresh(&mut self) {
        if self.saved.client_id.is_empty() {
            self.status = "setup";
            return;
        }
        if self.saved.refresh_token.is_empty() {
            if self.pending.is_none() {
                self.status = "login";
                self.message = Some("Noch nicht angemeldet.".into());
            }
            return;
        }
        match self.load_playlists() {
            Ok(()) => {
                self.status = "ready";
                self.message = None;
            }
            Err(e) => {
                self.status = if self.saved.refresh_token.is_empty() {
                    "login"
                } else {
                    "error"
                };
                self.message = Some(e);
            }
        }
    }
}

fn api_error(status: u16, text: &str) -> String {
    let msg = serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|v| {
            v["error"]["message"]
                .as_str()
                .or_else(|| v["error_description"].as_str())
                .or_else(|| v["error"].as_str())
                .map(str::to_string)
        })
        .unwrap_or_default();
    match status {
        403 if msg.to_lowercase().contains("premium") => "Spotify Premium wird für die Steuerung gebraucht.".into(),
        403 => format!("Spotify verweigert den Zugriff (403). Ist dein Konto in der Developer-App unter „User Management“ eingetragen? {msg}"),
        _ => format!("Spotify-Fehler {status}: {msg}"),
    }
}

pub fn spawn<F>(publish: F) -> Sender<SpotifyCmd>
where
    F: Fn(&'static str, String) + Send + 'static,
{
    let (tx, rx) = mpsc::channel::<SpotifyCmd>();
    let own_tx = tx.clone();
    std::thread::Builder::new()
        .name("paddeck-spotify".into())
        .spawn(move || {
            let saved = load_saved().unwrap_or_default();
            let mut s = Session {
                saved,
                access_token: None,
                pending: None,
                auth_url: None,
                playlists: vec![],
                status: "setup",
                message: None,
            };
            let mut last: Option<SpotifyState> = None;
            let mut refreshed: Option<Instant> = None;
            loop {
                if refreshed.is_none_or(|t| t.elapsed() >= REFRESH_EVERY) {
                    s.refresh();
                    refreshed = Some(Instant::now());
                }
                let state = s.state();
                if last.as_ref() != Some(&state) {
                    if let Ok(json) = serde_json::to_string(&state) {
                        publish("spotify", json);
                    }
                    last = Some(state);
                }
                match rx.recv_timeout(Duration::from_secs(30)) {
                    Ok(SpotifyCmd::Connect { client_id }) => s.start_login(client_id, &own_tx),
                    Ok(SpotifyCmd::Callback { code, state }) => match s.finish_login(&code, &state)
                    {
                        Ok(()) => {
                            println!("Spotify verbunden");
                            refreshed = None;
                        }
                        Err(e) => {
                            s.status = "login";
                            s.message = Some(e);
                        }
                    },
                    Ok(SpotifyCmd::CallbackFailed(e)) => {
                        s.pending = None;
                        s.status = if s.saved.refresh_token.is_empty() {
                            "login"
                        } else {
                            "ready"
                        };
                        s.message = Some(e);
                    }
                    Ok(SpotifyCmd::Play { uri, shuffle }) => {
                        if let Err(e) = s.play(&uri, shuffle) {
                            println!("Spotify: {e}");
                            s.message = Some(e);
                        } else {
                            s.message = None;
                        }
                    }
                    Ok(SpotifyCmd::Refresh) => refreshed = None,
                    Ok(SpotifyCmd::Disconnect) => {
                        s.saved.refresh_token.clear();
                        store(&s.saved);
                        s.access_token = None;
                        s.playlists.clear();
                        s.status = "login";
                        s.message = None;
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        })
        .expect("Spotify-Thread konnte nicht starten");
    tx
}

#[cfg(windows)]
mod http {
    //! HTTPS über den Windows-eigenen HttpClient (nutzt die TLS-Zertifikate von Windows).
    use windows::core::HSTRING;
    use windows::Foundation::Uri;
    use windows::Storage::Streams::UnicodeEncoding;
    use windows::Web::Http::{HttpClient, HttpMethod, HttpRequestMessage, HttpStringContent};

    pub fn request(
        method: &str,
        url: &str,
        bearer: Option<&str>,
        body: Option<(&str, &str)>,
    ) -> Result<(u16, String), String> {
        let run = || -> windows::core::Result<(u16, String)> {
            let client = HttpClient::new()?;
            let m = match method {
                "POST" => HttpMethod::Post()?,
                "PUT" => HttpMethod::Put()?,
                "DELETE" => HttpMethod::Delete()?,
                _ => HttpMethod::Get()?,
            };
            let req = HttpRequestMessage::Create(&m, &Uri::CreateUri(&HSTRING::from(url))?)?;
            let headers = req.Headers()?;
            headers.TryAppendWithoutValidation(
                &HSTRING::from("Cache-Control"),
                &HSTRING::from("no-cache"),
            )?;
            if let Some(token) = bearer {
                headers.TryAppendWithoutValidation(
                    &HSTRING::from("Authorization"),
                    &HSTRING::from(format!("Bearer {token}")),
                )?;
            }
            if let Some((content_type, text)) = body {
                let content = HttpStringContent::CreateFromStringWithEncodingAndMediaType(
                    &HSTRING::from(text),
                    UnicodeEncoding::Utf8,
                    &HSTRING::from(content_type),
                )?;
                req.SetContent(&content)?;
            }
            let resp = client.SendRequestAsync(&req)?.get()?;
            let status = resp.StatusCode()?.0 as u16;
            let text = resp.Content()?.ReadAsStringAsync()?.get()?.to_string();
            Ok((status, text))
        };
        run().map_err(|e| format!("Internet-Fehler: {e}"))
    }
}

#[cfg(not(windows))]
mod http {
    pub fn request(
        _m: &str,
        _u: &str,
        _b: Option<&str>,
        _body: Option<(&str, &str)>,
    ) -> Result<(u16, String), String> {
        Err("Spotify geht nur unter Windows".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_challenge_matches_rfc_example() {
        // Beispiel aus RFC 7636, Anhang B
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn query_and_encoding() {
        assert_eq!(
            query_value("code=AQ%2Bx&state=abc", "code").as_deref(),
            Some("AQ+x")
        );
        assert_eq!(
            query_value("code=a&state=abc", "state").as_deref(),
            Some("abc")
        );
        assert_eq!(query_value("error=access_denied", "code"), None);
        assert_eq!(enc("a b/c"), "a%20b%2Fc");
        assert_eq!(enc("spotify:playlist:1"), "spotify%3Aplaylist%3A1");
        assert_eq!(percent_decode("%zz"), "%zz");
    }

    /// Nur auf Windows mit Internet: `cargo test -- --ignored https`
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn https_reaches_spotify() {
        let (status, text) = http::request(
            "POST",
            "https://accounts.spotify.com/api/token",
            None,
            Some((
                "application/x-www-form-urlencoded",
                "grant_type=refresh_token&refresh_token=x&client_id=x",
            )),
        )
        .unwrap();
        assert_eq!(status, 400, "{text}");
    }

    #[test]
    fn commands() {
        assert!(matches!(
            SpotifyCmd::parse("spotify.play", Some("spotify:playlist:x".into()), Some(1.0)),
            Some(SpotifyCmd::Play { shuffle: true, .. })
        ));
        assert!(SpotifyCmd::parse("spotify.play", None, None).is_none());
    }
}
