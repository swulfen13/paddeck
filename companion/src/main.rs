//! PadDeck Companion
//!
//! Startet einen WebSocket-Server im lokalen Netz. Das iPad verbindet sich,
//! schickt den Verbindungscode und kann dann Befehle senden. Der PC schickt
//! laufend den Status zurück: Musik, Lautstärken, Mikrofon, offene Apps.

#![cfg_attr(not(windows), allow(dead_code))]
// Mit Figur + Tray ist PadDeck eine normale Windows-App ohne schwarzes Konsolenfenster.
// Zum Fehlersuchen: `PadDeck.exe --console`.
#![cfg_attr(
    all(windows, feature = "buddy", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod assistant;
mod buddy;
mod commands;
mod keys;
mod launcher;
mod media;
mod potato;
mod protocol;
mod settings;
mod spotify;
mod stats;
mod system;
mod voice;
mod web;

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use anyhow::{Context, Result};
use base64::Engine;
use futures_util::{SinkExt, StreamExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, Notify};
use tokio_tungstenite::tungstenite::Message;

use media::{MediaAction, MediaState};
use protocol::{ClientMsg, ServerMsg};
use stats::StatsCmd;
use system::SysCmd;

const DEFAULT_PORT: u16 = 39871;
const MEDIA_POLL_EVERY: Duration = Duration::from_millis(700);
const HELLO_TIMEOUT: Duration = Duration::from_secs(5);

struct Shared {
    token: String,
    pc_name: String,
    /// Letzter Stand je Art ("media", "audio", "windows") als fertiges JSON, für neue Verbindungen.
    latest: Mutex<BTreeMap<&'static str, String>>,
    /// Jede Änderung geht an alle verbundenen iPads.
    updates: broadcast::Sender<String>,
    /// Weckt die Medien-Abfrage nach einem Befehl sofort auf.
    media_refresh: Notify,
    /// Befehle an den System-Thread (Audio, Fenster, Tasten).
    system: Mutex<mpsc::Sender<SysCmd>>,
    /// Befehle an den Systemmonitor (Prozess beenden).
    stats: Mutex<mpsc::Sender<StatsCmd>>,
    /// Programme aus dem Startmenü (ID -> Pfad), für "app.launch".
    catalog: Mutex<launcher::Catalog>,
    /// Befehle an die Potato-Clips-Brücke (Soundboard).
    potato: Mutex<mpsc::Sender<potato::PotatoCmd>>,
    /// Befehle an die Spotify-Anbindung (Playlists).
    spotify: Mutex<mpsc::Sender<spotify::SpotifyCmd>>,
    /// Befehle an die Sprachsteuerung.
    voice: Mutex<mpsc::Sender<voice::VoiceCmd>>,
    /// Verbundene Geräte (Adresse -> Name), fürs PC-Dashboard.
    clients: Mutex<BTreeMap<String, String>>,
}

impl Shared {
    fn publish(&self, kind: &'static str, json: String) {
        self.latest.lock().unwrap().insert(kind, json.clone());
        let _ = self.updates.send(json); // Fehler = gerade niemand verbunden
    }

    fn publish_clients(&self) {
        let list: Vec<serde_json::Value> = self
            .clients
            .lock()
            .unwrap()
            .iter()
            .map(|(addr, name)| serde_json::json!({ "addr": addr, "name": name }))
            .collect();
        self.publish(
            "clients",
            serde_json::json!({ "type": "clients", "devices": list }).to_string(),
        );
    }

    fn latest_json(&self, kind: &str) -> Option<serde_json::Value> {
        let s = self.latest.lock().unwrap().get(kind).cloned()?;
        serde_json::from_str(&s).ok()
    }

    /// Aktueller Stand für die Sprachbefehle (aus den zuletzt verschickten Nachrichten).
    fn voice_context(&self) -> commands::Context {
        use serde_json::Value;
        let s = |v: &Value, k: &str| {
            v.get(k)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        let pairs = |v: Option<Value>, list: &str, id: &str| -> Vec<(String, String)> {
            v.and_then(|v| v.get(list).and_then(Value::as_array).cloned())
                .unwrap_or_default()
                .iter()
                .map(|x| (s(x, id), s(x, "name")))
                .collect()
        };
        let mut ctx = commands::Context::default();
        if let Some(a) = self.latest_json("audio") {
            ctx.master = a.get("master").filter(|m| !m.is_null()).map(|m| {
                (
                    m["volume"].as_f64().unwrap_or(0.0) as f32,
                    m["muted"].as_bool().unwrap_or(false),
                )
            });
            ctx.mic_muted = a
                .get("mic")
                .and_then(|m| m.get("muted"))
                .and_then(Value::as_bool);
            ctx.audio_apps = a
                .get("apps")
                .and_then(Value::as_array)
                .map(|apps| {
                    apps.iter()
                        .map(|x| {
                            (
                                s(x, "id"),
                                s(x, "name"),
                                x["volume"].as_f64().unwrap_or(0.0) as f32,
                                x["muted"].as_bool().unwrap_or(false),
                            )
                        })
                        .collect()
                })
                .unwrap_or_default();
        }
        ctx.playing = self.latest_json("state").and_then(|v| {
            v.get("media")
                .and_then(|m| m.get("playing"))
                .and_then(Value::as_bool)
        });
        ctx.launcher = pairs(self.latest_json("launcher"), "items", "id");
        ctx.windows = pairs(self.latest_json("windows"), "apps", "id");
        ctx.playlists = pairs(self.latest_json("spotify"), "playlists", "uri");
        ctx.sounds = pairs(self.latest_json("soundboard"), "sounds", "id");
        // Freitext für den Assistenten
        let mut info = Vec::new();
        if let Some(m) = self
            .latest_json("state")
            .map(|v| v["media"].clone())
            .filter(|m| m.is_object())
        {
            info.push(format!(
                "Now playing: {} by {} in {} ({}).",
                s(&m, "title"),
                s(&m, "artist"),
                s(&m, "app"),
                if m["playing"].as_bool() == Some(true) {
                    "playing"
                } else {
                    "paused"
                }
            ));
        } else {
            info.push("Nothing is playing.".into());
        }
        if let Some(st) = self.latest_json("stats") {
            let gb = |k: &str| st[k].as_f64().unwrap_or(0.0) / 1e9;
            info.push(format!(
                "CPU {:.0}% ({} cores), RAM {:.1} of {:.0} GB used.",
                st["cpu"].as_f64().unwrap_or(0.0),
                st["cores"].as_u64().unwrap_or(0),
                gb("memUsed"),
                gb("memTotal")
            ));
        }
        if let Some(w) = self.latest_json("windows") {
            let focused = w["focused"].as_str().unwrap_or_default();
            if let Some(app) = w["apps"]
                .as_array()
                .and_then(|a| a.iter().find(|x| x["id"] == focused))
            {
                info.push(format!("Active window: {}.", s(app, "name")));
            }
        }
        info.push(format!("PC name: {}.", self.pc_name));
        ctx.info = info.join(" ");
        ctx
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    #[cfg(windows)]
    if std::env::args().any(|a| a == "--console") {
        // Konsolenfenster für Ausgaben öffnen (die App selbst hat keins)
        unsafe {
            let _ = windows::Win32::System::Console::AllocConsole();
        }
    }
    let port = std::env::var("PADDECK_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(DEFAULT_PORT);

    let first_start = !token_path().exists();
    let token = load_or_create_token()?;
    let pc_name = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "PC".into());
    let (updates, _) = broadcast::channel(64);

    // Der System-Thread braucht `publish`, `Shared` braucht den Sender des Threads:
    // deshalb zuerst einen Platzhalter-Sender und danach den echten eintragen.
    let (placeholder, _) = mpsc::channel();
    let (stats_placeholder, _) = mpsc::channel();
    let (potato_placeholder, _) = mpsc::channel();
    let (spotify_placeholder, _) = mpsc::channel();
    let (voice_placeholder, _) = mpsc::channel();
    let shared = Arc::new(Shared {
        token,
        pc_name,
        latest: Mutex::new(BTreeMap::new()),
        updates,
        media_refresh: Notify::new(),
        system: Mutex::new(placeholder),
        stats: Mutex::new(stats_placeholder),
        catalog: Mutex::new(launcher::Catalog::default()),
        potato: Mutex::new(potato_placeholder),
        spotify: Mutex::new(spotify_placeholder),
        voice: Mutex::new(voice_placeholder),
        clients: Mutex::new(BTreeMap::new()),
    });
    let for_thread = shared.clone();
    let system_tx = system::spawn(move |kind, json| for_thread.publish(kind, json));
    *shared.system.lock().unwrap() = system_tx;
    let for_stats = shared.clone();
    let stats_tx = stats::spawn(move |kind, json| for_stats.publish(kind, json));
    *shared.stats.lock().unwrap() = stats_tx;
    let for_potato = shared.clone();
    let potato_tx = potato::spawn(move |kind, json| for_potato.publish(kind, json));
    *shared.potato.lock().unwrap() = potato_tx;
    let for_spotify = shared.clone();
    let spotify_tx = spotify::spawn(move |kind, json| for_spotify.publish(kind, json));
    *shared.spotify.lock().unwrap() = spotify_tx;
    let rt = tokio::runtime::Handle::current();
    let (for_voice, ctx_voice, exec_voice) = (shared.clone(), shared.clone(), shared.clone());
    let voice_tx = voice::spawn(voice::Hooks {
        publish: Box::new(move |kind, json| for_voice.publish(kind, json)),
        context: Box::new(move || ctx_voice.voice_context()),
        execute: Box::new(move |cmd| {
            let text = cmd.to_string();
            let shared = exec_voice.clone();
            rt.block_on(async move { handle_text(&text, &shared).await });
        }),
    });
    *shared.voice.lock().unwrap() = voice_tx;
    shared.publish("assistantSettings", settings::get().public().to_string());
    {
        // Assistent-Status (Ollama an/aus) regelmäßig fürs Dashboard aktualisieren
        let shared = shared.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(30)).await;
                let Ok((model, hint)) = tokio::task::spawn_blocking(voice::assistant_state).await
                else {
                    continue;
                };
                if let Some(mut st) = shared.latest_json("voice") {
                    let (m, h) = (serde_json::json!(model), serde_json::json!(hint));
                    if st["assistant"] != m || st["assistantHint"] != h {
                        st["assistant"] = m;
                        st["assistantHint"] = h;
                        shared.publish("voice", st.to_string());
                    }
                }
            }
        });
    }
    shared.publish_clients();

    let listener = match TcpListener::bind(("0.0.0.0", port)).await {
        Ok(l) => l,
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
            // PadDeck läuft schon (z. B. per Autostart): einfach das Dashboard zeigen
            println!("PadDeck läuft schon – öffne das Dashboard.");
            launcher::open_url(&format!("http://localhost:{port}/pc"));
            return Ok(());
        }
        Err(e) => return Err(e).with_context(|| format!("Port {port} geht nicht")),
    };

    print_banner(&shared, port);
    {
        // Tray-Menü "Figur zeigen/ausblenden"
        let shared = shared.clone();
        buddy::spawn(
            port,
            &settings::get(),
            Box::new(move |visible| {
                let set = settings::update(&serde_json::json!({ "buddy": visible }));
                buddy::apply(&set);
                shared.publish("assistantSettings", set.public().to_string());
            }),
        );
    }
    if first_start && std::env::args().all(|a| a != "--background") {
        // erster Start: Dashboard mit QR-Code fürs iPad zeigen
        launcher::open_url(&format!("http://localhost:{port}/pc"));
    }
    tokio::spawn(poll_media(shared.clone()));
    tokio::spawn(scan_launcher(shared.clone()));

    loop {
        let (stream, addr) = listener.accept().await?;
        let shared = shared.clone();
        tokio::spawn(async move {
            if let Err(e) = route(stream, addr, shared).await {
                println!("[{addr}] getrennt: {e}");
            }
        });
    }
}

/// Fragt regelmäßig den Medien-Status ab und schickt Änderungen raus.
async fn poll_media(shared: Arc<Shared>) {
    let mut last: Option<Option<MediaState>> = None;
    let mut cover_key: Option<String> = None;
    let mut cover_tries = 0;
    loop {
        let now = tokio::task::spawn_blocking(media::state)
            .await
            .unwrap_or(None);
        if last.as_ref() != Some(&now) {
            shared.publish(
                "media",
                ServerMsg::State {
                    media: now.as_ref(),
                }
                .json(),
            );
        }

        // Albumcover nur bei Songwechsel schicken (ist groß). Manche Apps liefern es
        // erst kurz nach dem Wechsel – dann ein paar Mal erneut versuchen.
        let key = now.as_ref().map(|m| m.track_key());
        if key != cover_key {
            cover_key = key.clone();
            cover_tries = 0;
        }
        if let Some(key) = key.filter(|_| cover_tries < 4) {
            cover_tries += 1;
            let cover = tokio::task::spawn_blocking(media::cover)
                .await
                .ok()
                .flatten();
            let found = cover.is_some();
            let json = serde_json::json!({
                "type": "cover",
                "key": key,
                "mime": cover.as_ref().map(|c| c.mime.clone()),
                "data": cover.map(|c| base64::engine::general_purpose::STANDARD.encode(c.bytes)),
            });
            shared.publish("cover", json.to_string());
            if found {
                cover_tries = 4;
            }
        }

        last = Some(now);
        tokio::select! {
            _ = tokio::time::sleep(MEDIA_POLL_EVERY) => {}
            _ = shared.media_refresh.notified() => {
                // Der App kurz Zeit geben, ihren Zustand zu ändern.
                tokio::time::sleep(Duration::from_millis(150)).await;
            }
        }
    }
}

/// Startmenü beim Start und dann jede Minute neu einlesen (neu installierte Spiele tauchen auf).
async fn scan_launcher(shared: Arc<Shared>) {
    loop {
        if let Ok(catalog) = tokio::task::spawn_blocking(launcher::scan).await {
            let changed = shared.catalog.lock().unwrap().items != catalog.items;
            if changed {
                let json = serde_json::to_string(&launcher::LauncherState {
                    kind: "launcher",
                    items: &catalog.items,
                })
                .unwrap_or_default();
                println!("Startmenü: {} Programme gefunden", catalog.items.len());
                *shared.catalog.lock().unwrap() = catalog;
                shared.publish("launcher", json);
            }
        }
        tokio::time::sleep(Duration::from_secs(60)).await;
    }
}

/// Ein Port für alles: WebSocket (die App) oder normale Seitenaufrufe (die Web-App).
async fn route(stream: TcpStream, addr: SocketAddr, shared: Arc<Shared>) -> Result<()> {
    // Kopf der Anfrage ansehen, ohne ihn zu verbrauchen – tungstenite liest ihn danach selbst
    let mut buf = vec![0u8; 8192];
    let req = tokio::time::timeout(HELLO_TIMEOUT, async {
        loop {
            let n = stream.peek(&mut buf).await?;
            if n == 0 {
                return Ok::<_, std::io::Error>(None);
            }
            if let Some(req) = web::parse_head(&buf[..n]) {
                return Ok(Some(req));
            }
            if n == buf.len() {
                return Ok(None); // Kopf zu groß
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .context("Anfrage unvollständig")??;

    match req {
        Some(req) if req.websocket => handle_client(stream, addr, shared).await,
        Some(req) if req.path.starts_with("/local/") => {
            let port = stream
                .local_addr()
                .map(|a| a.port())
                .unwrap_or(DEFAULT_PORT);
            if !req.is_local(addr.ip()) {
                return Ok(web::respond(
                    stream,
                    &req,
                    "403 Forbidden",
                    "text/plain",
                    b"Nur am PC selbst",
                )
                .await?);
            }
            let path = req.path.split('?').next().unwrap_or_default().to_string();
            match path.as_str() {
                "/local/info.json" => {
                    let body = local_info(&shared, port).to_string();
                    Ok(
                        web::respond(stream, &req, "200 OK", "application/json", body.as_bytes())
                            .await?,
                    )
                }
                "/local/qr.svg" => {
                    let svg = pair_url(&shared, port)
                        .and_then(|url| qrcode::QrCode::new(url.as_bytes()).ok())
                        .map(|code| {
                            code.render::<qrcode::render::svg::Color>()
                                .min_dimensions(240, 240)
                                .quiet_zone(true)
                                .build()
                        })
                        .unwrap_or_default();
                    Ok(
                        web::respond(stream, &req, "200 OK", "image/svg+xml", svg.as_bytes())
                            .await?,
                    )
                }
                _ => Ok(web::respond(stream, &req, "404 Not Found", "text/plain", b"").await?),
            }
        }
        Some(req) => Ok(web::serve(stream, req).await?),
        None => Ok(()),
    }
}

async fn handle_client(stream: TcpStream, addr: SocketAddr, shared: Arc<Shared>) -> Result<()> {
    stream.set_nodelay(true).ok();
    let ws = tokio_tungstenite::accept_async(stream).await?;
    let (mut tx, mut rx) = ws.split();

    // 1. Begrüßung mit Code abwarten
    let hello = tokio::time::timeout(HELLO_TIMEOUT, rx.next())
        .await
        .context("kein Hello erhalten")?;
    let device = match hello {
        Some(Ok(Message::Text(text))) => match serde_json::from_str::<ClientMsg>(&text) {
            Ok(ClientMsg::Hello { token, device }) if token.trim() == shared.token => {
                device.unwrap_or_else(|| "iPad".into())
            }
            _ => {
                let msg = ServerMsg::Error {
                    message: "Falscher Verbindungscode",
                }
                .json();
                tx.send(Message::Text(msg)).await.ok();
                anyhow::bail!("falscher Code");
            }
        },
        _ => anyhow::bail!("unerwartete erste Nachricht"),
    };
    println!("[{addr}] verbunden: {device}");
    shared
        .clients
        .lock()
        .unwrap()
        .insert(addr.to_string(), device.clone());
    shared.publish_clients();
    let result = client_loop(&mut tx, &mut rx, &shared, addr.ip().is_loopback()).await;
    shared.clients.lock().unwrap().remove(&addr.to_string());
    shared.publish_clients();
    println!("[{addr}] {device} hat getrennt");
    result
}

type WsTx = futures_util::stream::SplitSink<tokio_tungstenite::WebSocketStream<TcpStream>, Message>;
type WsRx = futures_util::stream::SplitStream<tokio_tungstenite::WebSocketStream<TcpStream>>;

async fn client_loop(
    tx: &mut WsTx,
    rx: &mut WsRx,
    shared: &Arc<Shared>,
    local: bool,
) -> Result<()> {
    let welcome = ServerMsg::Welcome {
        pc: &shared.pc_name,
        version: env!("CARGO_PKG_VERSION"),
    };
    tx.send(Message::Text(welcome.json())).await?;
    let mut updates = shared.updates.subscribe();
    let snapshot: Vec<String> = shared.latest.lock().unwrap().values().cloned().collect();
    for json in snapshot {
        tx.send(Message::Text(json)).await?;
    }

    // 2. Befehle empfangen und Status weiterleiten
    loop {
        tokio::select! {
            incoming = rx.next() => match incoming {
                Some(Ok(Message::Text(text))) if text.contains("\"assistant.settings\"") => {
                    // Einstellungen (inkl. API-Schlüssel) nur vom PC selbst ändern lassen
                    let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
                    if local && v["action"] == "assistant.settings" {
                        let set = settings::update(&v["settings"]);
                        buddy::apply(&set);
                        shared.publish("assistantSettings", set.public().to_string());
                    } else if v["action"] == "assistant.settings" {
                        println!("Assistent-Einstellungen nur am PC änderbar – ignoriert");
                    } else {
                        handle_text(&text, shared).await;
                    }
                }
                Some(Ok(Message::Text(text))) => handle_text(&text, shared).await,
                Some(Ok(Message::Binary(bytes))) => {
                    // Sprachaufnahme vom Gerät: 16 kHz, mono, i16 little endian
                    let pcm: Vec<i16> = bytes
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .take(voice::MAX_CLIENT_SAMPLES)
                        .map(|b| i16::from_le_bytes(*b))
                        .collect();
                    voice::send(&shared.voice.lock().unwrap(), voice::VoiceCmd::Audio(pcm));
                }
                Some(Ok(Message::Close(_))) | None => break,
                Some(Ok(_)) => {} // Ping/Pong ignorieren
                Some(Err(e)) => return Err(e.into()),
            },
            update = updates.recv() => match update {
                Ok(json) => tx.send(Message::Text(json)).await?,
                Err(broadcast::error::RecvError::Lagged(_)) => {
                    // Zu langsam gewesen: einfach den aktuellen Stand von allem schicken.
                    let snapshot: Vec<String> = shared.latest.lock().unwrap().values().cloned().collect();
                    for json in snapshot {
                        tx.send(Message::Text(json)).await?;
                    }
                }
                Err(broadcast::error::RecvError::Closed) => break,
            },
        }
    }
    Ok(())
}

async fn handle_text(text: &str, shared: &Shared) {
    let (action, target, value, combo) = match serde_json::from_str::<ClientMsg>(text) {
        Ok(ClientMsg::Cmd {
            action,
            target,
            value,
            combo,
        }) => (action, target, value, combo),
        Ok(ClientMsg::Hello { .. }) => return,
        Err(e) => {
            println!("Kaputte Nachricht ({e}): {text}");
            return;
        }
    };

    if let Some(a) = MediaAction::parse(&action) {
        let _ = tokio::task::spawn_blocking(move || media::run(a)).await;
        shared.media_refresh.notify_one();
        return;
    }

    if let Some(cmd) = spotify::SpotifyCmd::parse(&action, target.clone(), value) {
        println!("Befehl: {action}");
        let _ = shared.spotify.lock().unwrap().send(cmd);
        return;
    }

    if let Some(cmd) = potato::PotatoCmd::parse(&action, target.clone()) {
        println!("Befehl: {action}");
        let _ = shared.potato.lock().unwrap().send(cmd);
        return;
    }

    match action.as_str() {
        "voice.listen" | "voice.hold" | "voice.release" | "voice.download" => {
            let tx = shared.voice.lock().unwrap().clone();
            match action.as_str() {
                // antippen: zuhören bis Ruhe ist (nochmal = stopp)
                "voice.listen" => voice::PTT.toggle(&tx),
                // Push-to-Talk: halten = aufnehmen bis Loslassen
                "voice.hold" => voice::PTT.press(&tx),
                "voice.release" => voice::PTT.release(),
                _ => voice::send(&tx, voice::VoiceCmd::Download),
            }
            return;
        }
        "voice.text" => {
            // getippter Befehl oder Frage (z. B. aus dem PC-Dashboard)
            if let Some(t) = target.clone() {
                let ctx = shared.voice_context();
                let q = t.clone();
                let thinking = shared
                    .latest_json("voice")
                    .filter(|st| st["status"] == "idle")
                    .map(|mut st| {
                        st["status"] = "thinking".into();
                        st
                    });
                if let Some(st) = &thinking {
                    shared.publish("voice", st.to_string());
                }
                let (cmds, say, ok) =
                    tokio::task::spawn_blocking(move || assistant::respond(&q, &ctx))
                        .await
                        .unwrap_or_else(|_| (vec![], "Error".into(), false));
                for c in cmds {
                    Box::pin(handle_text(&c.to_string(), shared)).await;
                }
                let mut st = shared
                    .latest_json("voice")
                    .unwrap_or_else(|| serde_json::json!({"type": "voice"}));
                if thinking.is_some() {
                    st["status"] = "idle".into();
                }
                st["heard"] = t.into();
                st["say"] = say.into();
                st["ok"] = ok.into();
                shared.publish("voice", st.to_string());
            }
            return;
        }
        _ => {}
    }

    if let Some(p) = launcher::Power::parse(&action) {
        println!("Befehl: {action}");
        let _ = tokio::task::spawn_blocking(move || launcher::power(p)).await;
        return;
    }

    if action == "app.launch" {
        let path = target
            .as_ref()
            .and_then(|t| shared.catalog.lock().unwrap().paths.get(t).cloned());
        match path {
            Some(path) => {
                println!("Starte: {}", path.display());
                let _ = tokio::task::spawn_blocking(move || launcher::launch(&path)).await;
            }
            None => println!("app.launch: unbekannte ID {target:?}"),
        }
        return;
    }

    if action == "process.kill" {
        match target {
            Some(target) => {
                println!("Befehl: Prozess beenden: {target}");
                let _ = shared.stats.lock().unwrap().send(StatsCmd::Kill { target });
            }
            None => println!("process.kill ohne target"),
        }
        return;
    }

    let cmd = match (action.as_str(), target, value, combo) {
        ("audio.setVolume", Some(target), Some(value), _) => SysCmd::SetVolume { target, value },
        ("audio.toggleMute", Some(target), _, _) => SysCmd::ToggleMute { target },
        ("mic.toggleMute", _, _, _) => SysCmd::ToggleMic,
        ("window.focus", Some(target), _, _) => SysCmd::Focus { target },
        ("keys.send", _, _, Some(combo)) => SysCmd::Keys { combo },
        ("spotify.like", _, _, _) => SysCmd::SpotifyLike,
        ("audio.setOutput", Some(id), _, _) => SysCmd::SetOutput { id },
        ("audio.setInput", Some(id), _, _) => SysCmd::SetInput { id },
        _ => {
            println!("Unbekannter oder unvollständiger Befehl: {text}");
            return;
        }
    };
    if !matches!(cmd, SysCmd::SetVolume { .. }) {
        println!("Befehl: {action}");
    }
    let _ = shared.system.lock().unwrap().send(cmd);
}

/// Der Verbindungscode bleibt gleich, solange die Datei neben der .exe liegt.
fn load_or_create_token() -> Result<String> {
    let path = token_path();
    if let Ok(existing) = std::fs::read_to_string(&path) {
        let t = existing.trim().to_string();
        if t.len() == 6 && t.chars().all(|c| c.is_ascii_digit()) {
            return Ok(t);
        }
    }
    let t = format!("{:06}", rand::random::<u32>() % 1_000_000);
    std::fs::write(&path, &t)
        .with_context(|| format!("kann {} nicht schreiben", path.display()))?;
    Ok(t)
}

fn token_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("paddeck-token.txt")
}

/// Alle IPv4-Adressen; virtuelle Adapter (Hyper-V, VirtualBox, VPN) markiert.
/// Link zum Koppeln fürs iPad (erste echte Netzwerk-IP)
fn pair_url(shared: &Shared, port: u16) -> Option<String> {
    local_ips()
        .into_iter()
        .find(|(_, _, virtual_)| !virtual_)
        .map(|(ip, _, _)| format!("http://{ip}:{port}/?code={}", shared.token))
}

/// Für das PC-Dashboard (nur über localhost abrufbar)
fn local_info(shared: &Shared, port: u16) -> serde_json::Value {
    let ips: Vec<serde_json::Value> = local_ips()
        .into_iter()
        .map(|(ip, name, virtual_)| serde_json::json!({ "ip": ip, "name": name, "virtual": virtual_ }))
        .collect();
    serde_json::json!({
        "code": shared.token,
        "pc": shared.pc_name,
        "port": port,
        "version": env!("CARGO_PKG_VERSION"),
        "url": pair_url(shared, port),
        "ips": ips,
        "hotkey": voice::HOTKEY_LABEL,
    })
}

fn local_ips() -> Vec<(String, String, bool)> {
    let mut out = Vec::new();
    if let Ok(list) = local_ip_address::list_afinet_netifas() {
        for (name, ip) in list {
            let std::net::IpAddr::V4(v4) = ip else {
                continue;
            };
            if v4.is_loopback() || v4.is_link_local() {
                continue;
            }
            let lower = name.to_lowercase();
            let virtual_ = [
                "vethernet",
                "virtualbox",
                "vmware",
                "hyper-v",
                "wsl",
                "vpn",
                "tap",
                "tailscale",
                "zerotier",
            ]
            .iter()
            .any(|v| lower.contains(v))
                || v4.octets()[0] == 172
                || (v4.octets()[0] == 192 && v4.octets()[1] == 168 && v4.octets()[2] == 56);
            out.push((v4.to_string(), name, virtual_));
        }
    }
    out.sort_by_key(|(_, _, v)| *v);
    out
}

fn print_banner(shared: &Shared, port: u16) {
    println!();
    println!("  PadDeck Companion v{}", env!("CARGO_PKG_VERSION"));
    println!("  ─────────────────────────────");
    println!("  PC:     {}", shared.pc_name);
    println!("  Port:   {port}");
    println!("  Code:   {}", shared.token);
    println!();
    let ips = local_ips();
    if ips.is_empty() {
        println!("  IP:     nicht gefunden – im Terminal 'ipconfig' eingeben");
    }
    for (i, (ip, name, virtual_)) in ips.iter().enumerate() {
        let tag = if i == 0 && !virtual_ {
            "  <- diese aufs iPad"
        } else if *virtual_ {
            "  (virtuell, nicht nehmen)"
        } else {
            ""
        };
        println!("  IP:     {ip:<16} {name}{tag}");
    }
    println!();

    // Link + QR-Code: auf dem iPad mit der Kamera scannen -> Safari öffnet PadDeck direkt
    if let Some((ip, _, false)) = ips.first() {
        let url = format!("http://{ip}:{port}/?code={}", shared.token);
        println!("  Auf dem iPad in Safari öffnen (oder QR-Code mit der Kamera scannen):");
        println!("  {url}");
        println!();
        if let Ok(code) = qrcode::QrCode::new(url.as_bytes()) {
            use qrcode::render::unicode::Dense1x2;
            let qr = code
                .render::<Dense1x2>()
                .dark_color(Dense1x2::Light)
                .light_color(Dense1x2::Dark)
                .quiet_zone(true)
                .build();
            for line in qr.lines() {
                println!("  {line}");
            }
            println!();
        }
        println!(
            "  Tipp: In Safari \"Teilen -> Zum Home-Bildschirm\" = PadDeck als App im Vollbild."
        );
        println!();
    }
    println!("  PC-Dashboard (Sprachbefehle, QR-Code): http://localhost:{port}/pc");
    println!(
        "  Sprachbefehl überall am PC: {} (Englisch, z. B. \"next song\")",
        voice::HOTKEY_LABEL
    );
    println!();
    println!("  Windows fragt evtl. nach der Firewall: 'Private Netzwerke' erlauben.");
    println!();
}
