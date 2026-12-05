//! System-Steuerung: Lautstärken (Master, pro App, Mikrofon), offene Fenster,
//! Fokus und Tastenkombis. Läuft auf einem eigenen Thread, weil die Windows-
//! Audio-Schnittstellen (COM) an einen Thread gebunden sind.

use std::sync::mpsc;

use serde::Serialize;

/// Befehle vom iPad an den System-Thread.
#[derive(Debug)]
pub enum SysCmd {
    /// `target`: "master" oder App-ID (z. B. "spotify"), `value`: 0.0–1.0
    SetVolume {
        target: String,
        value: f32,
    },
    ToggleMute {
        target: String,
    },
    ToggleMic,
    Focus {
        target: String,
    },
    Keys {
        combo: String,
    },
    /// Standard-Ausgabegerät setzen (ID aus `AudioState.outputs`)
    SetOutput {
        id: String,
    },
    /// Standard-Mikrofon setzen (ID aus `AudioState.inputs`)
    SetInput {
        id: String,
    },
    /// Aktuellen Song in Spotify liken (Alt+Shift+B), ohne dass du das Fenster wechseln musst.
    SpotifyLike,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Channel {
    pub volume: f32,
    pub muted: bool,
    pub peak: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AppAudio {
    pub id: String,
    pub name: String,
    pub volume: f32,
    pub muted: bool,
    pub peak: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MicState {
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OutputDevice {
    pub id: String,
    pub name: String,
    #[serde(rename = "default")]
    pub is_default: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AudioState {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub master: Option<Channel>,
    pub mic: Option<MicState>,
    pub apps: Vec<AppAudio>,
    /// Lautsprecher, Headset usw. – zum Umschalten
    pub outputs: Vec<OutputDevice>,
    /// Mikrofone – zum Umschalten
    pub inputs: Vec<OutputDevice>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WinApp {
    pub id: String,
    pub name: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WindowsState {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub apps: Vec<WinApp>,
    pub focused: Option<String>,
}

/// Startet den System-Thread. `publish(art, json)` wird bei jeder Änderung aufgerufen.
pub fn spawn<F>(publish: F) -> mpsc::Sender<SysCmd>
where
    F: Fn(&'static str, String) + Send + 'static,
{
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("paddeck-system".into())
        .spawn(move || imp::run(rx, publish))
        .expect("System-Thread konnte nicht starten");
    tx
}

#[cfg_attr(not(windows), allow(dead_code))]
/// Auf 2 Nachkommastellen runden, damit nicht jedes Rauschen eine Nachricht auslöst.
fn round2(v: f32) -> f32 {
    (v.clamp(0.0, 1.0) * 100.0).round() / 100.0
}

/// "msedge" -> "Edge", "spotify" -> "Spotify", unbekannt -> erster Buchstabe groß.
pub fn friendly_name(id: &str) -> String {
    let known = match id {
        "system" => "Systemklänge",
        "msedge" => "Edge",
        "chrome" => "Chrome",
        "firefox" => "Firefox",
        "opera" | "opera_gx" => "Opera",
        "brave" => "Brave",
        "spotify" => "Spotify",
        "discord" | "discordptb" | "discordcanary" => "Discord",
        "steam" | "steamwebhelper" => "Steam",
        "obs64" | "obs" => "OBS",
        "code" => "VS Code",
        "explorer" => "Explorer",
        "vlc" => "VLC",
        "teams" | "ms-teams" => "Teams",
        "whatsapp" => "WhatsApp",
        "applicationframehost" => "Windows-App",
        "epicgameslauncher" => "Epic Games",
        "taskmgr" => "Task-Manager",
        "windowsterminal" => "Terminal",
        "surfshark" => "Surfshark",
        "notepad" => "Editor",
        "claude" => "Claude",
        "riotclientservices" | "riotclientux" => "Riot Client",
        "valorant-win64-shipping" => "Valorant",
        "fortniteclient-win64-shipping" => "Fortnite",
        "robloxplayerbeta" => "Roblox",
        "robloxstudiobeta" => "Roblox Studio",
        _ => {
            let mut c = id.chars();
            return match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => String::new(),
            };
        }
    };
    known.to_string()
}

#[cfg(windows)]
mod imp {
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::sync::mpsc::{Receiver, RecvTimeoutError};
    use std::time::{Duration, Instant};

    use windows::core::{Interface, PWSTR};
    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, S_OK, TRUE};
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
    use windows::Win32::Media::Audio::{
        eCapture, eConsole, eMultimedia, eRender, AudioSessionStateExpired, EDataFlow,
        IAudioSessionControl2, IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator,
        ISimpleAudioVolume, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED,
        STGM_READ,
    };
    use windows::Win32::System::Threading::{
        GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
        KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, VIRTUAL_KEY,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetForegroundWindow, GetWindow, GetWindowLongW, GetWindowTextW,
        GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetForegroundWindow, ShowWindow,
        GWL_EXSTYLE, GW_OWNER, SW_RESTORE, SW_SHOWMINNOACTIVE, WS_EX_TOOLWINDOW,
    };

    use super::*;
    use crate::keys::parse_combo;

    const TICK: Duration = Duration::from_millis(100);
    const WINDOWS_EVERY: Duration = Duration::from_secs(1);
    const DEVICES_EVERY: Duration = Duration::from_secs(3);

    pub fn run<F: Fn(&'static str, String)>(rx: Receiver<SysCmd>, publish: F) {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let mut audio = Audio::default();
        let windows = Windows::default();
        let mut last_audio: Option<AudioState> = None;
        let mut last_windows: Option<WindowsState> = None;
        let mut audio_at = Instant::now() - TICK;
        let mut windows_at = Instant::now() - WINDOWS_EVERY;

        loop {
            match rx.recv_timeout(TICK) {
                Ok(cmd) => {
                    let focus = matches!(cmd, SysCmd::Focus { .. });
                    handle(cmd, &mut audio, &windows);
                    // Weitere wartende Befehle gleich mit abarbeiten (z. B. Fader-Ziehen).
                    while let Ok(cmd) = rx.try_recv() {
                        handle(cmd, &mut audio, &windows);
                    }
                    if focus {
                        windows_at = Instant::now() - WINDOWS_EVERY;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }

            if audio_at.elapsed() >= Duration::from_millis(80) {
                audio_at = Instant::now();
                let state = audio.state();
                if last_audio.as_ref() != Some(&state) {
                    if let Ok(json) = serde_json::to_string(&state) {
                        publish("audio", json);
                    }
                    last_audio = Some(state);
                }
            }

            if windows_at.elapsed() >= WINDOWS_EVERY {
                windows_at = Instant::now();
                let state = windows.state();
                if last_windows.as_ref() != Some(&state) {
                    if let Ok(json) = serde_json::to_string(&state) {
                        publish("windows", json);
                    }
                    last_windows = Some(state);
                }
            }
        }
    }

    fn handle(cmd: SysCmd, audio: &mut Audio, windows: &Windows) {
        match cmd {
            SysCmd::SetVolume { target, value } => audio.set_volume(&target, value.clamp(0.0, 1.0)),
            SysCmd::ToggleMute { target } => audio.toggle_mute(&target),
            SysCmd::ToggleMic => audio.toggle_mic(),
            SysCmd::Focus { target } => windows.focus(&target),
            SysCmd::Keys { combo } => match parse_combo(&combo) {
                Some(keys) => send_keys(&keys),
                None => println!("Unbekannte Tastenkombi: {combo}"),
            },
            SysCmd::SpotifyLike => windows.spotify_like(),
            SysCmd::SetOutput { id } => audio.set_default(&id, false),
            SysCmd::SetInput { id } => audio.set_default(&id, true),
        }
    }

    // ───────────────────────── Audio ─────────────────────────

    struct Render {
        endpoint: IAudioEndpointVolume,
        meter: IAudioMeterInformation,
        sessions: IAudioSessionManager2,
    }

    struct Session {
        id: String,
        volume: ISimpleAudioVolume,
        meter: Option<IAudioMeterInformation>,
    }

    #[derive(Default)]
    struct Audio {
        enumerator: Option<IMMDeviceEnumerator>,
        render: Option<Render>,
        mic: Option<IAudioEndpointVolume>,
        outputs: Vec<OutputDevice>,
        inputs: Vec<OutputDevice>,
        devices_at: Option<Instant>,
        names: HashMap<u32, String>,
    }

    impl Audio {
        /// Standardgeräte neu holen (alle paar Sekunden, falls du z. B. das Headset wechselst).
        fn refresh_devices(&mut self) {
            if self.devices_at.is_some_and(|t| t.elapsed() < DEVICES_EVERY) {
                return;
            }
            self.devices_at = Some(Instant::now());
            unsafe {
                if self.enumerator.is_none() {
                    self.enumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok();
                }
                let Some(en) = &self.enumerator else { return };
                self.render = en
                    .GetDefaultAudioEndpoint(eRender, eMultimedia)
                    .ok()
                    .and_then(|dev| {
                        Some(Render {
                            endpoint: dev.Activate(CLSCTX_ALL, None).ok()?,
                            meter: dev.Activate(CLSCTX_ALL, None).ok()?,
                            sessions: dev.Activate(CLSCTX_ALL, None).ok()?,
                        })
                    });
                self.mic = en
                    .GetDefaultAudioEndpoint(eCapture, eConsole)
                    .ok()
                    .and_then(|dev| dev.Activate(CLSCTX_ALL, None).ok());
                self.outputs = list_devices(en, eRender);
                self.inputs = list_devices(en, eCapture);
            }
        }

        fn set_default(&mut self, id: &str, input: bool) {
            let list = if input { &self.inputs } else { &self.outputs };
            if !list.iter().any(|o| o.id == id) {
                println!("Unbekanntes Audiogerät: {id}");
                return;
            }
            match unsafe { set_default_endpoint(id) } {
                Ok(()) => println!(
                    "{} gewechselt",
                    if input { "Mikrofon" } else { "Ausgabegerät" }
                ),
                Err(e) => println!("Gerät wechseln fehlgeschlagen: {e}"),
            }
            self.devices_at = None; // sofort neu einlesen
            self.refresh_devices();
        }

        fn sessions(&mut self) -> Vec<Session> {
            let mut out = Vec::new();
            let Some(render) = &self.render else {
                return out;
            };
            unsafe {
                let Ok(list) = render.sessions.GetSessionEnumerator() else {
                    return out;
                };
                let count = list.GetCount().unwrap_or(0);
                for i in 0..count {
                    let Ok(ctl) = list.GetSession(i) else {
                        continue;
                    };
                    if ctl
                        .GetState()
                        .map(|s| s == AudioSessionStateExpired)
                        .unwrap_or(true)
                    {
                        continue;
                    }
                    let Ok(ctl2) = ctl.cast::<IAudioSessionControl2>() else {
                        continue;
                    };
                    let id = if ctl2.IsSystemSoundsSession() == S_OK {
                        "system".to_string()
                    } else {
                        let Ok(pid) = ctl2.GetProcessId() else {
                            continue;
                        };
                        if pid == 0 {
                            continue;
                        }
                        match self.names.get(&pid) {
                            Some(n) => n.clone(),
                            None => {
                                let Some(n) = exe_id(pid) else { continue };
                                self.names.insert(pid, n.clone());
                                n
                            }
                        }
                    };
                    let Ok(volume) = ctl.cast::<ISimpleAudioVolume>() else {
                        continue;
                    };
                    out.push(Session {
                        id,
                        volume,
                        meter: ctl.cast().ok(),
                    });
                }
            }
            if self.names.len() > 500 {
                self.names.clear();
            }
            out
        }

        fn state(&mut self) -> AudioState {
            self.refresh_devices();
            let master = self.render.as_ref().and_then(|r| unsafe {
                Some(Channel {
                    volume: round2(r.endpoint.GetMasterVolumeLevelScalar().ok()?),
                    muted: r.endpoint.GetMute().ok()?.as_bool(),
                    peak: round2(r.meter.GetPeakValue().unwrap_or(0.0)),
                })
            });
            let mic = self.mic.as_ref().and_then(|m| unsafe {
                Some(MicState {
                    muted: m.GetMute().ok()?.as_bool(),
                })
            });

            // Mehrere Sitzungen derselben App (z. B. Chrome) zu einem Fader zusammenfassen.
            let mut apps: Vec<AppAudio> = Vec::new();
            for s in self.sessions() {
                let (volume, muted, peak) = unsafe {
                    (
                        s.volume.GetMasterVolume().unwrap_or(1.0),
                        s.volume.GetMute().map(|b| b.as_bool()).unwrap_or(false),
                        s.meter
                            .as_ref()
                            .and_then(|m| m.GetPeakValue().ok())
                            .unwrap_or(0.0),
                    )
                };
                match apps.iter_mut().find(|a| a.id == s.id) {
                    Some(a) => {
                        a.peak = a.peak.max(round2(peak));
                        a.muted &= muted;
                    }
                    None => apps.push(AppAudio {
                        name: friendly_name(&s.id),
                        id: s.id,
                        volume: round2(volume),
                        muted,
                        peak: round2(peak),
                    }),
                }
            }
            // Systemklänge ans Ende, sonst alphabetisch – so springen die Fader nicht herum.
            apps.sort_by(|a, b| (a.id == "system", &a.name).cmp(&(b.id == "system", &b.name)));

            AudioState {
                kind: "audio",
                master,
                mic,
                apps,
                outputs: self.outputs.clone(),
                inputs: self.inputs.clone(),
            }
        }

        fn set_volume(&mut self, target: &str, value: f32) {
            self.refresh_devices();
            unsafe {
                if target == "master" {
                    if let Some(r) = &self.render {
                        let _ = r
                            .endpoint
                            .SetMasterVolumeLevelScalar(value, std::ptr::null());
                    }
                    return;
                }
                for s in self.sessions().iter().filter(|s| s.id == target) {
                    let _ = s.volume.SetMasterVolume(value, std::ptr::null());
                }
            }
        }

        fn toggle_mute(&mut self, target: &str) {
            self.refresh_devices();
            unsafe {
                if target == "master" {
                    if let Some(r) = &self.render {
                        let muted = r.endpoint.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                        let _ = r.endpoint.SetMute(!muted, std::ptr::null());
                    }
                    return;
                }
                let sessions: Vec<Session> = self
                    .sessions()
                    .into_iter()
                    .filter(|s| s.id == target)
                    .collect();
                let all_muted = sessions
                    .iter()
                    .all(|s| s.volume.GetMute().map(|b| b.as_bool()).unwrap_or(false));
                for s in &sessions {
                    let _ = s.volume.SetMute(!all_muted, std::ptr::null());
                }
            }
        }

        fn toggle_mic(&mut self) {
            self.refresh_devices();
            if let Some(m) = &self.mic {
                unsafe {
                    let muted = m.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                    let _ = m.SetMute(!muted, std::ptr::null());
                }
            }
        }
    }

    unsafe fn device_id(dev: &IMMDevice) -> Option<String> {
        let raw = dev.GetId().ok()?;
        let id = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0 as *const c_void));
        id
    }

    unsafe fn device_name(dev: &IMMDevice) -> Option<String> {
        let store = dev.OpenPropertyStore(STGM_READ).ok()?;
        let value = store.GetValue(&PKEY_Device_FriendlyName).ok()?;
        let name = value.to_string();
        (!name.is_empty()).then_some(name)
    }

    /// Alle aktiven Geräte einer Richtung (Ausgabe oder Mikro), das Standardgerät markiert.
    unsafe fn list_devices(en: &IMMDeviceEnumerator, flow: EDataFlow) -> Vec<OutputDevice> {
        let role = if flow == eCapture {
            eConsole
        } else {
            eMultimedia
        };
        let default_id = en
            .GetDefaultAudioEndpoint(flow, role)
            .ok()
            .and_then(|d| device_id(&d));
        let Ok(list) = en.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE) else {
            return vec![];
        };
        let count = list.GetCount().unwrap_or(0);
        let mut out = Vec::new();
        for i in 0..count {
            let Ok(dev) = list.Item(i) else { continue };
            let Some(id) = device_id(&dev) else { continue };
            let name = device_name(&dev).unwrap_or_else(|| "Unbekanntes Gerät".into());
            out.push(OutputDevice {
                is_default: Some(&id) == default_id.as_ref(),
                id,
                name,
            });
        }
        out.sort_by_key(|o| o.name.to_lowercase());
        out
    }

    // Windows hat keine offizielle Schnittstelle zum Wechseln des Standardgeräts. Diese
    // (undokumentierte, aber seit Windows 7 stabile) nutzen auch EarTrumpet und SoundSwitch.
    #[allow(non_snake_case)]
    mod policy {
        use std::ffi::c_void;
        use windows::core::GUID;
        use windows::core::{IUnknown, IUnknown_Vtbl, HRESULT, PCWSTR};
        use windows::Win32::Media::Audio::{eCommunications, eConsole, eMultimedia, ERole};
        use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

        const CLSID_POLICY_CONFIG_CLIENT: GUID =
            GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

        #[windows::core::interface("f8679f50-850a-41cf-9c72-430f290290c8")]
        pub unsafe trait IPolicyConfig: IUnknown {
            fn GetMixFormat(&self, id: PCWSTR, format: *mut *mut c_void) -> HRESULT;
            fn GetDeviceFormat(
                &self,
                id: PCWSTR,
                default: i32,
                format: *mut *mut c_void,
            ) -> HRESULT;
            fn ResetDeviceFormat(&self, id: PCWSTR) -> HRESULT;
            fn SetDeviceFormat(
                &self,
                id: PCWSTR,
                endpoint: *mut c_void,
                mix: *mut c_void,
            ) -> HRESULT;
            fn GetProcessingPeriod(
                &self,
                id: PCWSTR,
                default: i32,
                a: *mut i64,
                b: *mut i64,
            ) -> HRESULT;
            fn SetProcessingPeriod(&self, id: PCWSTR, period: *mut i64) -> HRESULT;
            fn GetShareMode(&self, id: PCWSTR, mode: *mut c_void) -> HRESULT;
            fn SetShareMode(&self, id: PCWSTR, mode: *mut c_void) -> HRESULT;
            fn GetPropertyValue(
                &self,
                id: PCWSTR,
                key: *const c_void,
                value: *mut c_void,
            ) -> HRESULT;
            fn SetPropertyValue(
                &self,
                id: PCWSTR,
                key: *const c_void,
                value: *mut c_void,
            ) -> HRESULT;
            fn SetDefaultEndpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
            fn SetEndpointVisibility(&self, id: PCWSTR, visible: i32) -> HRESULT;
        }

        pub unsafe fn set_default_endpoint(id: &str) -> windows::core::Result<()> {
            let policy: IPolicyConfig =
                CoCreateInstance(&CLSID_POLICY_CONFIG_CLIENT, None, CLSCTX_ALL)?;
            let wide: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
            for role in [eConsole, eMultimedia, eCommunications] {
                policy
                    .SetDefaultEndpoint(PCWSTR(wide.as_ptr()), role)
                    .ok()?;
            }
            Ok(())
        }
    }
    use policy::set_default_endpoint;

    /// Prozess-ID -> App-ID, z. B. 1234 -> "spotify"
    unsafe fn exe_id(pid: u32) -> Option<String> {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(handle);
        ok.ok()?;
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        let file = path.rsplit('\\').next()?.to_lowercase();
        Some(file.trim_end_matches(".exe").to_string())
    }

    // ───────────────────────── Fenster ─────────────────────────

    #[derive(Default)]
    struct Windows {
        /// App-ID -> oberstes Fenster dieser App (für Fokus)
        handles: std::cell::RefCell<HashMap<String, isize>>,
    }

    unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let list = &mut *(lparam.0 as *mut Vec<HWND>);
        list.push(hwnd);
        TRUE
    }

    impl Windows {
        fn state(&self) -> WindowsState {
            let mut hwnds: Vec<HWND> = Vec::new();
            let me = unsafe { GetCurrentProcessId() };
            unsafe {
                let _ = EnumWindows(Some(collect), LPARAM(&mut hwnds as *mut Vec<HWND> as isize));
            }
            let mut apps: Vec<WinApp> = Vec::new();
            let mut handles = HashMap::new();
            let mut ids_by_pid: HashMap<u32, Option<String>> = HashMap::new();

            for hwnd in hwnds {
                let Some(title) = (unsafe { app_window_title(hwnd) }) else {
                    continue;
                };
                let mut pid = 0u32;
                unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
                if pid == me {
                    continue;
                }
                let id = ids_by_pid
                    .entry(pid)
                    .or_insert_with(|| unsafe { exe_id(pid) })
                    .clone();
                let Some(id) = id else { continue };
                if matches!(
                    id.as_str(),
                    "textinputhost" | "shellexperiencehost" | "searchhost"
                ) {
                    continue;
                }
                // Fenster kommen in Z-Reihenfolge: das erste pro App ist das oberste.
                if handles.contains_key(&id) {
                    continue;
                }
                handles.insert(id.clone(), hwnd.0 as isize);
                // Windows-Store-Apps laufen alle im selben Host: dort ist der Fenstertitel der Name.
                let name = if id == "applicationframehost" {
                    title.clone()
                } else {
                    friendly_name(&id)
                };
                apps.push(WinApp { name, id, title });
            }

            let focused = unsafe {
                let fg = GetForegroundWindow();
                let mut pid = 0u32;
                GetWindowThreadProcessId(fg, Some(&mut pid));
                ids_by_pid.get(&pid).cloned().flatten()
            };

            // Feste Reihenfolge (nach Name), damit die Leiste auf dem iPad nicht springt.
            apps.sort_by_key(|a| a.name.to_lowercase());
            *self.handles.borrow_mut() = handles;
            WindowsState {
                kind: "windows",
                apps,
                focused,
            }
        }

        fn focus(&self, target: &str) {
            let Some(&raw) = self.handles.borrow().get(target) else {
                println!("Kein Fenster für {target}");
                return;
            };
            unsafe { bring_to_front(HWND(raw as *mut c_void)) };
        }

        /// Spotify kurz nach vorne holen, Alt+Shift+B drücken und zurück zum vorherigen Fenster.
        fn spotify_like(&self) {
            if !self.handles.borrow().contains_key("spotify") {
                let _ = self.state(); // Fensterliste auffrischen
            }
            let Some(&raw) = self.handles.borrow().get("spotify") else {
                println!("Spotify-Fenster nicht gefunden (läuft Spotify nur im Infobereich?)");
                return;
            };
            let spotify = HWND(raw as *mut c_void);
            unsafe {
                let previous = GetForegroundWindow();
                let was_minimized = IsIconic(spotify).as_bool();
                if previous != spotify {
                    bring_to_front(spotify);
                    std::thread::sleep(Duration::from_millis(150));
                }
                // Alt + Shift + B = Song liken / entliken
                send_keys(&[0x12, 0x10, 0x42]);
                std::thread::sleep(Duration::from_millis(100));
                if was_minimized {
                    let _ = ShowWindow(spotify, SW_SHOWMINNOACTIVE);
                }
                if previous != spotify && !previous.0.is_null() {
                    bring_to_front(previous);
                }
            }
            println!("Spotify: Song geliked/entliked");
        }
    }

    unsafe fn bring_to_front(hwnd: HWND) {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        // Windows erlaubt Fokuswechsel nur nach einer Eingabe: kurz Alt antippen.
        send_raw(&[(0x12, false), (0x12, true)]);
        let _ = SetForegroundWindow(hwnd);
    }

    /// Titel, falls das Fenster ein "richtiges" App-Fenster in der Taskleiste ist.
    unsafe fn app_window_title(hwnd: HWND) -> Option<String> {
        if !IsWindowVisible(hwnd).as_bool() {
            return None;
        }
        if GetWindow(hwnd, GW_OWNER)
            .map(|o| !o.0.is_null())
            .unwrap_or(false)
        {
            return None;
        }
        if (GetWindowLongW(hwnd, GWL_EXSTYLE) as u32) & WS_EX_TOOLWINDOW.0 != 0 {
            return None;
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut u32 as *mut c_void,
            std::mem::size_of::<u32>() as u32,
        );
        if cloaked != 0 {
            return None;
        }
        let mut buf = [0u16; 256];
        let len = GetWindowTextW(hwnd, &mut buf);
        if len <= 0 {
            return None;
        }
        let title = String::from_utf16_lossy(&buf[..len as usize]);
        if title == "Program Manager" {
            return None;
        }
        Some(title)
    }

    // ───────────────────────── Tasten ─────────────────────────

    fn is_extended(vk: u16) -> bool {
        matches!(vk, 0x21..=0x28 | 0x2D | 0x2E | 0x5B | 0x2C)
    }

    /// Drückt alle Tasten der Reihe nach und lässt sie rückwärts wieder los.
    fn send_keys(keys: &[u16]) {
        let mut events: Vec<(u16, bool)> = keys.iter().map(|&k| (k, false)).collect();
        events.extend(keys.iter().rev().map(|&k| (k, true)));
        send_raw(&events);
    }

    fn send_raw(events: &[(u16, bool)]) {
        let inputs: Vec<INPUT> = events
            .iter()
            .map(|&(vk, up)| {
                let mut flags = KEYBD_EVENT_FLAGS(0);
                if up {
                    flags |= KEYEVENTF_KEYUP;
                }
                if is_extended(vk) {
                    flags |= KEYEVENTF_EXTENDEDKEY;
                }
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: VIRTUAL_KEY(vk),
                            wScan: 0,
                            dwFlags: flags,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                }
            })
            .collect();
        unsafe {
            SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    //! Ohne Windows: leere Werte, Befehle werden nur ausgegeben.
    use std::sync::mpsc::Receiver;

    use super::*;

    pub fn run<F: Fn(&'static str, String)>(rx: Receiver<SysCmd>, publish: F) {
        let audio = AudioState {
            kind: "audio",
            master: None,
            mic: None,
            apps: vec![],
            outputs: vec![],
            inputs: vec![],
        };
        let windows = WindowsState {
            kind: "windows",
            apps: vec![],
            focused: None,
        };
        publish("audio", serde_json::to_string(&audio).unwrap_or_default());
        publish(
            "windows",
            serde_json::to_string(&windows).unwrap_or_default(),
        );
        while let Ok(cmd) = rx.recv() {
            println!("(kein Windows) {cmd:?}");
        }
    }
}
