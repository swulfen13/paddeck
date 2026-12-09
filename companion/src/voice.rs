//! Sprachsteuerung, komplett lokal: Whisper (whisper.cpp) erkennt englische Befehle,
//! `commands.rs` macht daraus PadDeck-Befehle.
//!
//! Wege zum Sprechen:
//! - Tastenkombi Strg+Alt+V am PC (global) → nimmt mit dem PC-Mikro auf
//! - Knopf auf dem iPad / im PC-Dashboard ("voice.listen") → ebenfalls PC-Mikro
//! - Audio vom Gerät selbst (z. B. iPad-Mikro, wo der Browser es erlaubt): Binär-Nachricht
//!   mit 16-kHz-Mono-PCM (i16, little endian)
//!
//! Das Sprachmodell (~140 MB) lädt die Companion beim ersten Benutzen herunter.
//! Ohne Cargo-Feature `voice` meldet dieses Modul nur "nicht verfügbar".

#![cfg_attr(not(feature = "voice"), allow(dead_code))]

use serde::Serialize;
use serde_json::Value;

use crate::commands::Context;

pub const HOTKEY_LABEL: &str = "Strg+Alt+V";
/// Höchstens so viel Audio vom Gerät annehmen (15 s bei 16 kHz)
pub const MAX_CLIENT_SAMPLES: usize = 16_000 * 15;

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
    match crate::commands::interpret(text, &ctx) {
        Some(out) => {
            for c in &out.commands {
                (hooks.execute)(c);
            }
            (!out.commands.is_empty(), out.say)
        }
        None => (false, "Sorry, I didn't get that".into()),
    }
}

#[cfg(not(feature = "voice"))]
pub fn spawn(hooks: Hooks) -> std::sync::mpsc::Sender<VoiceCmd> {
    let (tx, rx) = std::sync::mpsc::channel::<VoiceCmd>();
    std::thread::spawn(move || {
        hooks.send(&VoiceState {
            kind: "voice",
            available: false,
            status: "off",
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
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{self, Receiver, Sender};
    use std::sync::Arc;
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
        /// Hotkey während einer Aufnahme = Aufnahme beenden
        recording: Arc<AtomicBool>,
        stop: Arc<AtomicBool>,
    }

    impl Engine {
        fn set(&mut self, f: impl FnOnce(&mut VoiceState)) {
            f(&mut self.state);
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
            let hint = crate::commands::prompt_hint(&(self.hooks.context)());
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
        let recording = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));
        hotkey::start(tx.clone(), recording.clone(), stop.clone());
        let model_ready = model_path().is_file();
        std::thread::Builder::new()
            .name("paddeck-voice".into())
            .spawn(move || {
                let e = Engine {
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
                    recording,
                    stop,
                };
                e.hooks.send(&e.state);
                run(e, rx);
            })
            .expect("Voice-Thread konnte nicht starten");
        tx
    }

    fn run(mut e: Engine, rx: Receiver<VoiceCmd>) {
        while let Ok(cmd) = rx.recv() {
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
                VoiceCmd::Listen => {
                    if e.recording.load(Ordering::SeqCst) {
                        e.stop.store(true, Ordering::SeqCst);
                        continue;
                    }
                    // Modell vorher laden, damit nach dem Sprechen nicht gewartet werden muss
                    if let Err(err) = e.ensure_model() {
                        e.set(|s| {
                            s.status = "error";
                            s.error = Some(err);
                        });
                        continue;
                    }
                    e.set(|s| {
                        s.status = "listening";
                        s.heard = None;
                        s.say = None;
                        s.ok = None;
                        s.error = None;
                    });
                    e.stop.store(false, Ordering::SeqCst);
                    e.recording.store(true, Ordering::SeqCst);
                    let result = mic::record(&e.stop);
                    e.recording.store(false, Ordering::SeqCst);
                    // Befehle, die währenddessen kamen (z. B. doppelt gedrückt), verwerfen
                    while let Ok(VoiceCmd::Listen) = rx.try_recv() {}
                    match result {
                        Ok(samples) => e.handle_audio(samples),
                        Err(err) => e.set(|s| {
                            s.status = "error";
                            s.error = Some(err);
                        }),
                    }
                }
            }
        }
    }

    /// PC-Mikrofon (nur Windows). Nimmt auf, bis nach dem Sprechen kurz Stille ist.
    mod mic {
        #[cfg(not(windows))]
        pub fn name() -> Option<String> {
            None
        }

        #[cfg(not(windows))]
        pub fn record(_stop: &std::sync::atomic::AtomicBool) -> Result<Vec<f32>, String> {
            Err("PC-Mikrofon gibt es nur unter Windows".into())
        }

        #[cfg(windows)]
        pub use win::{name, record};

        #[cfg(windows)]
        mod win {
            use std::sync::atomic::{AtomicBool, Ordering};
            use std::sync::{Arc, Mutex};
            use std::time::{Duration, Instant};

            use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
            use cpal::{SampleFormat, SizedSample};

            const MAX_TIME: Duration = Duration::from_secs(7);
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

            pub fn record(stop: &AtomicBool) -> Result<Vec<f32>, String> {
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
                        speech_at.get_or_insert_with(Instant::now);
                    }
                    let done_talking = speech_at.is_some() && last_loud.elapsed() >= END_SILENCE;
                    let nothing = speech_at.is_none() && elapsed >= WAIT_FOR_SPEECH;
                    if done_talking || nothing || elapsed >= MAX_TIME || stop.load(Ordering::SeqCst)
                    {
                        break;
                    }
                }
                drop(s);
                if speech_at.is_none() {
                    return Ok(Vec::new());
                }
                let samples = std::mem::take(&mut *buf.lock().unwrap());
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

    /// Globale Tastenkombi Strg+Alt+V (nur Windows).
    mod hotkey {
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::mpsc::Sender;
        use std::sync::Arc;

        use super::VoiceCmd;

        #[cfg(windows)]
        pub const LABEL: Option<&str> = Some(super::super::HOTKEY_LABEL);
        #[cfg(not(windows))]
        pub const LABEL: Option<&str> = None;

        #[cfg(not(windows))]
        pub fn start(_tx: Sender<VoiceCmd>, _recording: Arc<AtomicBool>, _stop: Arc<AtomicBool>) {
            let _ = Ordering::SeqCst;
        }

        #[cfg(windows)]
        pub fn start(tx: Sender<VoiceCmd>, recording: Arc<AtomicBool>, stop: Arc<AtomicBool>) {
            use windows::Win32::UI::Input::KeyboardAndMouse::{
                RegisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
            };
            use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY};

            std::thread::Builder::new()
                .name("paddeck-hotkey".into())
                .spawn(move || unsafe {
                    if RegisterHotKey(None, 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 'V' as u32)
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
                            if recording.load(Ordering::SeqCst) {
                                stop.store(true, Ordering::SeqCst);
                            } else {
                                let _ = tx.send(VoiceCmd::Listen);
                            }
                        }
                    }
                })
                .ok();
        }
    }

    #[cfg(test)]
    mod tests {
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
