//! Sprachsteuerung, komplett lokal: Whisper (whisper.cpp) erkennt englische Befehle,
//! `commands.rs` macht daraus PadDeck-Befehle.
//!
//! Wege zum Sprechen:
//! - Tastenkombi Strg+Alt+Leertaste am PC (global) → nimmt mit dem PC-Mikro auf
//! - Knopf auf dem iPad / im PC-Dashboard ("voice.listen") → ebenfalls PC-Mikro
//! - Audio vom Gerät selbst (z. B. iPad-Mikro, wo der Browser es erlaubt): Binär-Nachricht
//!   mit 16-kHz-Mono-PCM (i16, little endian)
//!
//! Das Sprachmodell (~140 MB) lädt die Companion beim ersten Benutzen herunter.
//! Ohne Cargo-Feature `voice` meldet dieses Modul nur "nicht verfügbar".

#![cfg_attr(not(feature = "voice"), allow(dead_code))]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;

use crate::commands::Context;

/// Nicht Strg+Alt+V: das benutzt Potato Clips schon für den Stimmeffekt.
pub const HOTKEY_LABEL: &str = "Strg+Alt+Leertaste";
/// Höchstens so viel Audio vom Gerät annehmen (15 s bei 16 kHz)
pub const MAX_CLIENT_SAMPLES: usize = 16_000 * 15;

/// Push-to-Talk: gedrückt halten = aufnehmen bis zum Loslassen,
/// kurz tippen = aufnehmen bis nach dem Sprechen kurz Ruhe ist.
pub struct Ptt {
    /// Taste/Knopf wird gerade gehalten
    pub held: AtomicBool,
    /// Aufnahme jetzt beenden
    pub stop: AtomicBool,
    /// PC-Mikro nimmt gerade auf
    pub recording: AtomicBool,
    pressed: Mutex<Option<Instant>>,
}

/// Kürzer gedrückt = "Tippen", länger = "Halten"
const TAP: Duration = Duration::from_millis(350);

/// Jeder Befehl an die Sprachsteuerung beendet ein laufendes Lauschen auf den Namen.
pub static WAKE_INTERRUPT: AtomicBool = AtomicBool::new(false);

/// Befehl an die Sprachsteuerung schicken (unterbricht das Lauschen auf den Namen).
pub fn send(tx: &Sender<VoiceCmd>, cmd: VoiceCmd) {
    WAKE_INTERRUPT.store(true, Ordering::SeqCst);
    let _ = tx.send(cmd);
}

pub static PTT: Ptt = Ptt {
    held: AtomicBool::new(false),
    stop: AtomicBool::new(false),
    recording: AtomicBool::new(false),
    pressed: Mutex::new(None),
};

impl Ptt {
    /// Knopf/Taste runter. Läuft schon eine Aufnahme, beendet das sie.
    pub fn press(&self, tx: &Sender<VoiceCmd>) {
        if self.recording.load(Ordering::SeqCst) {
            self.stop.store(true, Ordering::SeqCst);
            return;
        }
        self.stop.store(false, Ordering::SeqCst);
        self.held.store(true, Ordering::SeqCst);
        *self.pressed.lock().unwrap() = Some(Instant::now());
        send(tx, VoiceCmd::Listen);
    }

    /// Knopf/Taste losgelassen: nach langem Halten Aufnahme beenden,
    /// nach kurzem Tippen weiter zuhören bis Ruhe ist.
    pub fn release(&self) {
        let held_long = self
            .pressed
            .lock()
            .unwrap()
            .take()
            .is_some_and(|t| t.elapsed() >= TAP);
        self.held.store(false, Ordering::SeqCst);
        if held_long {
            self.stop.store(true, Ordering::SeqCst);
        }
    }

    /// Einmal antippen (alter Knopf ohne Halten): an/aus
    pub fn toggle(&self, tx: &Sender<VoiceCmd>) {
        self.press(tx);
        self.held.store(false, Ordering::SeqCst);
        *self.pressed.lock().unwrap() = None;
    }
}

#[derive(Debug)]
pub enum VoiceCmd {
    /// Mit dem PC-Mikro zuhören (Hotkey oder Knopf). Läuft schon eine Aufnahme: beenden.
    Listen,
    /// Fertige Aufnahme von einem Gerät (16 kHz mono)
    Audio(Vec<i16>),
    /// Modell jetzt herunterladen
    Download,
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct VoiceState {
    #[serde(rename = "type")]
    pub kind: &'static str,
    /// false = diese Companion wurde ohne Sprachsteuerung gebaut
    pub available: bool,
    /// off | needsModel | downloading | loading | idle | listening | thinking | error
    pub status: &'static str,
    /// Download-Fortschritt 0–1
    pub progress: Option<f32>,
    /// zuletzt erkannter Text
    pub heard: Option<String>,
    /// was daraufhin passiert ist
    pub say: Option<String>,
    pub ok: Option<bool>,
    pub hotkey: Option<&'static str>,
    /// Name des PC-Mikros
    pub mic: Option<String>,
    pub error: Option<String>,
    /// Modell des lokalen Assistenten (Ollama), wenn er bereit ist
    pub assistant: Option<String>,
    /// Ollama läuft, Modell fehlt: dieser Befehl lädt es
    #[serde(rename = "assistantHint")]
    pub assistant_hint: Option<String>,
    /// hört dauerhaft auf den Namen
    pub wake: bool,
}

/// Verbindung zum Rest der Companion.
pub struct Hooks {
    pub publish: Box<dyn Fn(&'static str, String) + Send>,
    /// aktueller Stand (Apps, Playlists, …) für die Befehlserkennung
    pub context: Box<dyn Fn() -> Context + Send>,
    /// einen Befehl ausführen, als käme er vom iPad
    pub execute: Box<dyn Fn(&Value) + Send>,
}

impl Hooks {
    fn send(&self, state: &VoiceState) {
        if let Ok(json) = serde_json::to_string(state) {
            (self.publish)("voice", json);
        }
    }
}

/// Erkannten Text auswerten und ausführen. Gibt (ok, Antwortsatz) zurück.
pub fn act(text: &str, hooks: &Hooks) -> (bool, String) {
    let ctx = (hooks.context)();
    let (commands, say, ok) = crate::assistant::respond(text, &ctx);
    for c in &commands {
        (hooks.execute)(c);
    }
    (ok, say)
}

/// Hat jemand den Namen gesagt? Gibt den Rest des Satzes zurück ("" = nur der Name).
/// Unscharf, weil Whisper Namen gern etwas anders schreibt ("Noah" statt "Nova").
pub fn wake_match(text: &str, name: &str) -> Option<String> {
    let clean = |t: &str| -> Vec<String> {
        t.to_lowercase()
            .split(|c: char| !c.is_alphanumeric() && c != '\'')
            .filter(|w| !w.is_empty())
            .map(str::to_string)
            .collect()
    };
    let words = clean(text);
    let name_words = clean(name);
    if name_words.is_empty() || words.is_empty() {
        return None;
    }
    let skip = words
        .iter()
        .take_while(|w| {
            matches!(
                w.as_str(),
                "hey" | "hi" | "hello" | "ok" | "okay" | "yo" | "a"
            )
        })
        .count()
        .min(2);
    let n = name_words.len();
    if words.len() < skip + n {
        return None;
    }
    let said = words[skip..skip + n].join(" ");
    let wanted = name_words.join(" ");
    let close = strsim::jaro_winkler(&said, &wanted) >= 0.86;
    // ganz kurze Namen nur exakt (sonst feuert "Deck" bei "check")
    let ok = if wanted.len() <= 4 {
        said == wanted || (skip > 0 && close)
    } else {
        close
    };
    ok.then(|| words[skip + n..].join(" "))
}

/// Für die Anzeige: Modellname, wenn der Assistent bereit ist, sonst ein Hinweis.
pub fn assistant_state() -> (Option<String>, Option<String>) {
    match crate::assistant::status() {
        crate::assistant::Status::Ready(m) => (Some(m), None),
        crate::assistant::Status::NoModel(m) => (None, Some(format!("ollama pull {m}"))),
        crate::assistant::Status::NoKey(p) => (None, Some(format!("API key for {p} missing"))),
        crate::assistant::Status::NoOllama => (None, None),
    }
}

#[cfg(not(feature = "voice"))]
pub fn spawn(hooks: Hooks) -> Sender<VoiceCmd> {
    let (tx, rx) = std::sync::mpsc::channel::<VoiceCmd>();
    std::thread::spawn(move || {
        let (assistant, assistant_hint) = assistant_state();
        hooks.send(&VoiceState {
            kind: "voice",
            available: false,
            status: "off",
            assistant,
            assistant_hint,
            ..Default::default()
        });
        while rx.recv().is_ok() {
            println!("Sprachsteuerung ist in dieser Companion nicht eingebaut (Feature 'voice').");
        }
    });
    tx
}

#[cfg(feature = "voice")]
pub use engine::spawn;

#[cfg(feature = "voice")]
mod engine {
    use std::path::PathBuf;
    use std::process::Command;
    use std::sync::atomic::Ordering;
    use std::sync::mpsc::{self, Receiver, Sender};
    use std::time::{Duration, Instant};

    use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

    use super::*;

    const MODEL_URL: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main";

    fn model_name() -> String {
        std::env::var("PADDECK_WHISPER_MODEL").unwrap_or_else(|_| "base.en".into())
    }

    /// Ungefähre Größe für die Fortschrittsanzeige
    fn expected_size(name: &str) -> u64 {
        match name {
            "tiny.en" | "tiny" => 77_700_000,
            "small.en" | "small" => 487_600_000,
            _ => 148_000_000,
        }
    }

    fn model_path() -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."))
            .join("models")
            .join(format!("ggml-{}.bin", model_name()))
    }

    struct Engine {
        hooks: Hooks,
        state: VoiceState,
        ctx: Option<WhisperContext>,
    }

    impl Engine {
        fn set(&mut self, f: impl FnOnce(&mut VoiceState)) {
            f(&mut self.state);
            (self.state.assistant, self.state.assistant_hint) = assistant_state();
            self.state.wake = cfg!(windows) && crate::settings::get().wake;
            self.hooks.send(&self.state);
        }

        fn ensure_model(&mut self) -> Result<(), String> {
            if self.ctx.is_some() {
                return Ok(());
            }
            let path = model_path();
            if !path.is_file() {
                self.download(&path)?;
            }
            self.set(|s| {
                s.status = "loading";
                s.progress = None;
            });
            let ctx = WhisperContext::new_with_params(
                path.to_string_lossy().as_ref(),
                WhisperContextParameters::default(),
            )
            .map_err(|e| {
                format!(
                    "Sprachmodell kaputt? {e} – lösche den Ordner 'models' und versuch es nochmal"
                )
            })?;
            self.ctx = Some(ctx);
            self.set(|s| s.status = "idle");
            Ok(())
        }

        /// Download mit curl (ist in Windows 10/11 eingebaut), Fortschritt über die Dateigröße.
        fn download(&mut self, path: &PathBuf) -> Result<(), String> {
            let name = model_name();
            let dir = path.parent().ok_or("kein Ordner")?;
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            let part = path.with_extension("part");
            let url = format!("{MODEL_URL}/ggml-{name}.bin");
            println!("Lade Sprachmodell {name} herunter …");
            self.set(|s| {
                s.status = "downloading";
                s.progress = Some(0.0);
                s.error = None;
            });
            let mut child = Command::new("curl")
                .args(["-L", "--fail", "--silent", "--show-error", "-o"])
                .arg(&part)
                .arg(&url)
                .spawn()
                .map_err(|e| format!("curl nicht gefunden: {e}"))?;
            let total = expected_size(&name) as f32;
            loop {
                if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
                    if !status.success() {
                        let _ = std::fs::remove_file(&part);
                        return Err("Download des Sprachmodells fehlgeschlagen (Internet?)".into());
                    }
                    break;
                }
                let done = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0) as f32;
                let p = (done / total).min(0.99);
                if self
                    .state
                    .progress
                    .map(|old| p - old >= 0.02)
                    .unwrap_or(true)
                {
                    self.set(|s| s.progress = Some((p * 100.0).round() / 100.0));
                }
                std::thread::sleep(Duration::from_millis(300));
            }
            if std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0) < 10_000_000 {
                let _ = std::fs::remove_file(&part);
                return Err("Sprachmodell unvollständig heruntergeladen".into());
            }
            std::fs::rename(&part, path).map_err(|e| e.to_string())?;
            println!("Sprachmodell gespeichert: {}", path.display());
            Ok(())
        }

        fn transcribe(&mut self, samples: &[f32]) -> Result<String, String> {
            let hint = format!(
                "Hey {}. {}",
                crate::settings::get().name,
                crate::commands::prompt_hint(&(self.hooks.context)())
            );
            let ctx = self.ctx.as_ref().ok_or("Modell nicht geladen")?;
            let mut state = ctx.create_state().map_err(|e| e.to_string())?;
            let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
            params.set_language(Some("en"));
            let threads = std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4)
                .min(8);
            params.set_n_threads(threads as i32);
            params.set_no_context(true);
            params.set_single_segment(true);
            params.set_print_special(false);
            params.set_print_progress(false);
            params.set_print_realtime(false);
            params.set_print_timestamps(false);
            params.set_initial_prompt(&hint);
            state.full(params, samples).map_err(|e| e.to_string())?;
            let text: String = state
                .as_iter()
                .filter_map(|seg| seg.to_str_lossy().ok().map(|t| t.into_owned()))
                .collect::<Vec<_>>()
                .join(" ");
            Ok(clean(&text))
        }

        fn handle_audio(&mut self, samples: Vec<f32>) {
            if samples.len() < 16_000 / 4 {
                self.set(|s| {
                    s.status = "idle";
                    s.ok = Some(false);
                    s.heard = None;
                    s.say = Some("I didn't hear anything".into());
                });
                return;
            }
            if let Err(e) = self.ensure_model() {
                self.set(|s| {
                    s.status = "error";
                    s.error = Some(e);
                });
                return;
            }
            self.set(|s| s.status = "thinking");
            let started = Instant::now();
            match self.transcribe(&pad(samples)) {
                Ok(text) if !text.is_empty() => {
                    let (ok, say) = act(&text, &self.hooks);
                    println!(
                        "Voice: „{text}“ -> {say} ({} ms)",
                        started.elapsed().as_millis()
                    );
                    self.set(|s| {
                        s.status = "idle";
                        s.heard = Some(text);
                        s.say = Some(say);
                        s.ok = Some(ok);
                        s.error = None;
                    });
                }
                Ok(_) => self.set(|s| {
                    s.status = "idle";
                    s.heard = None;
                    s.say = Some("I didn't hear anything".into());
                    s.ok = Some(false);
                }),
                Err(e) => self.set(|s| {
                    s.status = "error";
                    s.error = Some(e);
                }),
            }
        }
    }

    /// Whisper braucht mindestens ~1 s: kurze Aufnahmen mit Stille auffüllen.
    fn pad(mut samples: Vec<f32>) -> Vec<f32> {
        if samples.len() < 16_000 + 1_600 {
            samples.resize(16_000 + 1_600, 0.0);
        }
        samples
    }

    /// Typische Whisper-Ausgaben bei Stille/Geräuschen entfernen.
    fn clean(text: &str) -> String {
        let t = text.trim_matches(|c: char| c.is_whitespace() || ",.;:!?-…".contains(c));
        let lower = t.to_lowercase();
        let junk = [
            "[blank_audio]",
            "(silence)",
            "[silence]",
            "(music)",
            "[music]",
            "(noise)",
            "you",
            "thank you.",
            "thanks for watching!",
        ];
        if t.is_empty()
            || junk.contains(&lower.as_str())
            || junk.contains(&format!("{lower}.").as_str())
            || (t.starts_with('[') && t.ends_with(']'))
            || (t.starts_with('(') && t.ends_with(')'))
        {
            return String::new();
        }
        t.to_string()
    }

    pub fn spawn(hooks: Hooks) -> Sender<VoiceCmd> {
        whisper_rs::install_logging_hooks(); // whisper.cpp-Ausgaben nicht in die Konsole kippen
        let (tx, rx) = mpsc::channel::<VoiceCmd>();
        hotkey::start(tx.clone());
        let model_ready = model_path().is_file();
        std::thread::Builder::new()
            .name("paddeck-voice".into())
            .spawn(move || {
                let mut e = Engine {
                    hooks,
                    state: VoiceState {
                        kind: "voice",
                        available: true,
                        status: if model_ready { "idle" } else { "needsModel" },
                        hotkey: hotkey::LABEL,
                        mic: mic::name(),
                        ..Default::default()
                    },
                    ctx: None,
                };
                e.set(|_| {});
                run(e, rx);
            })
            .expect("Voice-Thread konnte nicht starten");
        tx
    }

    fn run(mut e: Engine, rx: Receiver<VoiceCmd>) {
        use std::sync::mpsc::{RecvTimeoutError, TryRecvError};
        let mut wake_broken = false;
        loop {
            let wake = cfg!(windows) && !wake_broken && crate::settings::get().wake;
            let cmd = if wake {
                match rx.try_recv() {
                    Ok(c) => c,
                    Err(TryRecvError::Empty) => {
                        if let Err(err) = e.wake_cycle(&rx) {
                            wake_broken = true;
                            e.set(|s| {
                                s.status = "error";
                                s.error = Some(err);
                            });
                        }
                        continue;
                    }
                    Err(TryRecvError::Disconnected) => break,
                }
            } else {
                match rx.recv_timeout(Duration::from_secs(1)) {
                    Ok(c) => c,
                    Err(RecvTimeoutError::Timeout) => {
                        wake_broken = wake_broken && crate::settings::get().wake; // wieder einschalten = neuer Versuch
                        continue;
                    }
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            };
            WAKE_INTERRUPT.store(false, Ordering::SeqCst);
            match cmd {
                VoiceCmd::Download => {
                    if let Err(err) = e.ensure_model() {
                        e.set(|s| {
                            s.status = "error";
                            s.error = Some(err);
                        });
                    }
                }
                VoiceCmd::Audio(pcm) => {
                    let samples = pcm.iter().map(|v| *v as f32 / 32768.0).collect();
                    e.handle_audio(samples);
                }
                VoiceCmd::Listen => e.listen(&rx),
            }
        }
    }

    impl Engine {
        /// Mit dem PC-Mikro einen Befehl aufnehmen und ausführen.
        fn listen(&mut self, rx: &Receiver<VoiceCmd>) {
            // Modell vorher laden, damit nach dem Sprechen nicht gewartet werden muss
            if let Err(err) = self.ensure_model() {
                self.set(|s| {
                    s.status = "error";
                    s.error = Some(err);
                });
                return;
            }
            if PTT.stop.load(Ordering::SeqCst) {
                // schon losgelassen, während das Modell noch lud
                self.set(|s| s.status = "idle");
                return;
            }
            self.set(|s| {
                s.status = "listening";
                s.heard = None;
                s.say = None;
                s.ok = None;
                s.error = None;
            });
            PTT.recording.store(true, Ordering::SeqCst);
            let result = mic::record(&PTT, false);
            PTT.recording.store(false, Ordering::SeqCst);
            PTT.stop.store(false, Ordering::SeqCst);
            // Befehle, die währenddessen kamen (z. B. doppelt gedrückt), verwerfen
            while let Ok(VoiceCmd::Listen) = rx.try_recv() {}
            match result {
                Ok(samples) => self.handle_audio(samples),
                Err(err) => self.set(|s| {
                    s.status = "error";
                    s.error = Some(err);
                }),
            }
        }

        /// Einmal auf den Namen lauschen (bis zu ~10 s). Nur Fehler beim Mikro/Modell geben Err.
        fn wake_cycle(&mut self, rx: &Receiver<VoiceCmd>) -> Result<(), String> {
            self.ensure_model()?;
            WAKE_INTERRUPT.store(false, Ordering::SeqCst);
            let samples = mic::record(&PTT, true)?;
            if samples.len() < 16_000 / 3 || WAKE_INTERRUPT.load(Ordering::SeqCst) {
                return Ok(());
            }
            let text = self.transcribe(&pad(samples))?;
            let name = crate::settings::get().name;
            let Some(rest) = super::wake_match(&text, &name) else {
                return Ok(());
            };
            println!("Wake: „{text}“");
            if rest.is_empty() {
                // nur der Name: jetzt den Befehl abwarten
                PTT.stop.store(false, Ordering::SeqCst);
                PTT.held.store(false, Ordering::SeqCst);
                self.listen(rx);
            } else {
                self.set(|s| s.status = "thinking");
                let (ok, say) = act(&rest, &self.hooks);
                self.set(|s| {
                    s.status = "idle";
                    s.heard = Some(text.clone());
                    s.say = Some(say);
                    s.ok = Some(ok);
                    s.error = None;
                });
            }
            Ok(())
        }
    }

    /// PC-Mikrofon (nur Windows). Nimmt auf, bis nach dem Sprechen kurz Stille ist.
    mod mic {
        #[cfg(not(windows))]
        pub fn name() -> Option<String> {
            None
        }

        #[cfg(not(windows))]
        pub fn record(_ptt: &crate::voice::Ptt, _wake: bool) -> Result<Vec<f32>, String> {
            Err("PC-Mikrofon gibt es nur unter Windows".into())
        }

        #[cfg(windows)]
        pub use win::{name, record};

        #[cfg(windows)]
        mod win {
            use std::sync::atomic::Ordering;
            use std::sync::{Arc, Mutex};
            use std::time::{Duration, Instant};

            use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
            use cpal::{SampleFormat, SizedSample};

            const MAX_TIME: Duration = Duration::from_secs(7);
            const MAX_HELD: Duration = Duration::from_secs(15);
            const WAIT_FOR_SPEECH: Duration = Duration::from_secs(4);
            const END_SILENCE: Duration = Duration::from_millis(800);

            pub fn name() -> Option<String> {
                let dev = cpal::default_host().default_input_device()?;
                dev.description().ok().map(|d| d.name().to_string())
            }

            fn stream<T>(
                dev: &cpal::Device,
                config: cpal::StreamConfig,
                buf: Arc<Mutex<Vec<f32>>>,
                to_f32: fn(T) -> f32,
            ) -> Result<cpal::Stream, String>
            where
                T: SizedSample + Copy + Send + 'static,
            {
                let channels = config.channels as usize;
                dev.build_input_stream::<T, _, _>(
                    config,
                    move |data: &[T], _| {
                        let mut b = buf.lock().unwrap();
                        for frame in data.chunks(channels.max(1)) {
                            let sum: f32 = frame.iter().map(|s| to_f32(*s)).sum();
                            b.push(sum / frame.len() as f32);
                        }
                    },
                    |err| eprintln!("Mikrofon-Fehler: {err}"),
                    None,
                )
                .map_err(|e| format!("Mikrofon lässt sich nicht öffnen: {e}"))
            }

            /// `wake`: auf den Namen lauschen – lange auf Sprache warten, nur den gesprochenen Teil
            /// zurückgeben, bei jedem anderen Befehl (`WAKE_INTERRUPT`) sofort abbrechen.
            pub fn record(ptt: &crate::voice::Ptt, wake: bool) -> Result<Vec<f32>, String> {
                let dev = cpal::default_host()
                    .default_input_device()
                    .ok_or("Kein Mikrofon am PC gefunden")?;
                let supported = dev.default_input_config().map_err(|e| e.to_string())?;
                let rate = supported.sample_rate();
                let config = supported.config();
                let buf = Arc::new(Mutex::new(Vec::<f32>::new()));
                let s = match supported.sample_format() {
                    SampleFormat::F32 => stream::<f32>(&dev, config, buf.clone(), |v| v)?,
                    SampleFormat::I16 => {
                        stream::<i16>(&dev, config, buf.clone(), |v| v as f32 / 32768.0)?
                    }
                    SampleFormat::I32 => {
                        stream::<i32>(&dev, config, buf.clone(), |v| v as f32 / 2_147_483_648.0)?
                    }
                    SampleFormat::U16 => stream::<u16>(&dev, config, buf.clone(), |v| {
                        (v as f32 - 32768.0) / 32768.0
                    })?,
                    other => {
                        return Err(format!("Mikrofon-Format {other:?} wird nicht unterstützt"))
                    }
                };
                s.play().map_err(|e| e.to_string())?;

                // Einfache Sprach-Erkennung über die Lautstärke: erst Grundrauschen messen,
                // dann warten bis gesprochen wird, dann bis wieder 0,8 s Ruhe ist.
                let started = Instant::now();
                let window = (rate as usize / 20).max(1); // 50 ms
                let mut noise: Option<f32> = None;
                let mut speech_at: Option<Instant> = None;
                let mut last_loud = Instant::now();
                let mut speech_index = 0usize;
                loop {
                    std::thread::sleep(Duration::from_millis(50));
                    let level = {
                        let b = buf.lock().unwrap();
                        let tail = &b[b.len().saturating_sub(window)..];
                        (tail.iter().map(|v| v * v).sum::<f32>() / tail.len().max(1) as f32).sqrt()
                    };
                    let elapsed = started.elapsed();
                    if elapsed < Duration::from_millis(250) {
                        noise = Some(noise.map_or(level, |n| n.max(level)));
                        continue;
                    }
                    let threshold = (noise.unwrap_or(0.0) * 2.5).max(0.012);
                    if level > threshold {
                        last_loud = Instant::now();
                        if speech_at.is_none() {
                            speech_at = Some(Instant::now());
                            // 0,3 s vor dem Sprechen behalten
                            speech_index = buf
                                .lock()
                                .unwrap()
                                .len()
                                .saturating_sub(rate as usize * 3 / 10 + window);
                        }
                    }
                    if wake {
                        if crate::voice::WAKE_INTERRUPT.load(Ordering::SeqCst) {
                            return Ok(Vec::new());
                        }
                        let talked = speech_at.map(|t| t.elapsed()).unwrap_or_default();
                        let done = speech_at.is_some()
                            && last_loud.elapsed() >= Duration::from_millis(700);
                        if done
                            || talked >= Duration::from_secs(6)
                            || (speech_at.is_none() && elapsed >= Duration::from_secs(10))
                        {
                            break;
                        }
                        continue;
                    }
                    // beim Halten zählt nur das Loslassen
                    let held = ptt.held.load(Ordering::SeqCst);
                    let done_talking =
                        !held && speech_at.is_some() && last_loud.elapsed() >= END_SILENCE;
                    let nothing = !held && speech_at.is_none() && elapsed >= WAIT_FOR_SPEECH;
                    let max = if held { MAX_HELD } else { MAX_TIME };
                    if done_talking || nothing || elapsed >= max || ptt.stop.load(Ordering::SeqCst)
                    {
                        break;
                    }
                }
                drop(s);
                if speech_at.is_none() {
                    return Ok(Vec::new());
                }
                let mut samples = std::mem::take(&mut *buf.lock().unwrap());
                if wake {
                    samples.drain(..speech_index.min(samples.len()));
                }
                Ok(resample(&samples, rate, 16_000))
            }

            /// Lineares Umrechnen auf 16 kHz (reicht für Sprache).
            fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
                if from == to || input.is_empty() {
                    return input.to_vec();
                }
                let ratio = from as f64 / to as f64;
                let len = (input.len() as f64 / ratio) as usize;
                (0..len)
                    .map(|i| {
                        let pos = i as f64 * ratio;
                        let idx = pos as usize;
                        let frac = (pos - idx as f64) as f32;
                        let a = input[idx];
                        let b = *input.get(idx + 1).unwrap_or(&a);
                        a + (b - a) * frac
                    })
                    .collect()
            }
        }
    }

    /// Globale Tastenkombi Strg+Alt+Leertaste (nur Windows).
    mod hotkey {
        use std::sync::mpsc::Sender;

        use super::VoiceCmd;

        #[cfg(windows)]
        pub const LABEL: Option<&str> = Some(super::super::HOTKEY_LABEL);
        #[cfg(not(windows))]
        pub const LABEL: Option<&str> = None;

        #[cfg(not(windows))]
        pub fn start(_tx: Sender<VoiceCmd>) {}

        #[cfg(windows)]
        pub fn start(tx: Sender<VoiceCmd>) {
            use std::time::{Duration, Instant};
            use windows::Win32::UI::Input::KeyboardAndMouse::{
                GetAsyncKeyState, RegisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, VK_SPACE,
            };
            use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY};

            std::thread::Builder::new()
                .name("paddeck-hotkey".into())
                .spawn(move || unsafe {
                    if RegisterHotKey(
                        None,
                        1,
                        MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                        VK_SPACE.0 as u32,
                    )
                    .is_err()
                    {
                        println!(
                            "Tastenkombi {} ist schon belegt – Sprachbefehle nur über den Knopf.",
                            super::super::HOTKEY_LABEL
                        );
                        return;
                    }
                    let mut msg = MSG::default();
                    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                        if msg.message == WM_HOTKEY {
                            crate::voice::PTT.press(&tx);
                            // Push-to-Talk: warten, bis die Leertaste losgelassen wird
                            let start = Instant::now();
                            while GetAsyncKeyState(VK_SPACE.0 as i32) < 0
                                && start.elapsed() < Duration::from_secs(20)
                            {
                                std::thread::sleep(Duration::from_millis(25));
                            }
                            crate::voice::PTT.release();
                        }
                    }
                })
                .ok();
        }
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn wake_words() {
            use super::super::wake_match;
            assert_eq!(
                wake_match("Hey Nova, next song.", "Nova").as_deref(),
                Some("next song")
            );
            assert_eq!(
                wake_match("Hey Noah, pause the music", "Nova").as_deref(),
                Some("pause the music")
            );
            assert_eq!(wake_match("Now play something", "Nova"), None);
            assert_eq!(wake_match("Nova.", "Nova").as_deref(), Some(""));
            assert_eq!(wake_match("I told her about it", "Nova"), None);
            assert_eq!(wake_match("check this out", "Deck"), None);
            assert_eq!(
                wake_match("Hey deck, volume up", "Deck").as_deref(),
                Some("volume up")
            );
            assert_eq!(
                wake_match("Hey Dec volume up", "Deck").as_deref(),
                Some("volume up")
            );
            assert_eq!(
                wake_match("Mister Robot play", "Mister Robot").as_deref(),
                Some("play")
            );
        }

        #[test]
        fn push_to_talk() {
            use super::super::*;
            let p = Ptt {
                held: AtomicBool::new(false),
                stop: AtomicBool::new(false),
                recording: AtomicBool::new(false),
                pressed: Mutex::new(None),
            };
            let (tx, rx) = std::sync::mpsc::channel();
            // kurz tippen: Aufnahme läuft weiter (bis Ruhe)
            p.press(&tx);
            assert!(matches!(rx.try_recv(), Ok(VoiceCmd::Listen)));
            p.release();
            assert!(!p.held.load(Ordering::SeqCst) && !p.stop.load(Ordering::SeqCst));
            // halten: Loslassen beendet
            p.press(&tx);
            assert!(matches!(rx.try_recv(), Ok(VoiceCmd::Listen)));
            *p.pressed.lock().unwrap() = Some(Instant::now() - Duration::from_millis(600));
            p.release();
            assert!(p.stop.load(Ordering::SeqCst));
            // drücken während Aufnahme: beendet, keine neue
            p.recording.store(true, Ordering::SeqCst);
            p.stop.store(false, Ordering::SeqCst);
            p.press(&tx);
            assert!(p.stop.load(Ordering::SeqCst));
            assert!(rx.try_recv().is_err());
        }

        #[test]
        fn cleans_whisper_noise() {
            assert_eq!(super::clean(" [BLANK_AUDIO] "), "");
            assert_eq!(super::clean("(music)"), "");
            assert_eq!(super::clean(" Next song. "), "Next song");
            assert_eq!(super::clean(". . mute my mic."), "mute my mic");
            assert_eq!(super::clean("Thank you."), "");
        }
    }
}
