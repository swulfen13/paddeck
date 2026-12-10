//! Die Assistent-Figur als kleines, durchsichtiges Fenster, das auf der Taskleiste sitzt.
//! Das Fenster zeigt nur http://localhost:<port>/buddy.html (WebView2) – Figur, Sprechblase
//! und Push-to-Talk laufen dort über dieselbe Verbindung wie das Dashboard.
//! Dazu das Symbol im Infobereich (Tray): Dashboard öffnen, Figur an/aus, Beenden.
//! Nur unter Windows und nur mit Cargo-Feature `buddy`.

use crate::settings::AssistantSettings;

/// Wird aufgerufen, wenn die Figur im Tray-Menü an- oder ausgeschaltet wird.
pub type OnToggle = Box<dyn Fn(bool) + Send>;

#[cfg(all(windows, feature = "buddy"))]
pub use win::{apply, spawn};

/// Ohne Feature/Windows: nichts tun.
#[cfg(not(all(windows, feature = "buddy")))]
pub fn spawn(_port: u16, _settings: &AssistantSettings, _on_toggle: OnToggle) {}

#[cfg(not(all(windows, feature = "buddy")))]
pub fn apply(_settings: &AssistantSettings) {}

#[cfg(all(windows, feature = "buddy"))]
mod win {
    use std::sync::OnceLock;
    use std::time::{Duration, Instant};

    use tao::dpi::{LogicalSize, PhysicalPosition};
    use tao::event::{Event, StartCause};
    use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
    use tao::platform::windows::{EventLoopBuilderExtWindows, WindowBuilderExtWindows};
    use tao::window::WindowBuilder;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowRect, SystemParametersInfoW, SPI_GETWORKAREA,
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    };
    use wry::WebViewBuilder;

    use super::{AssistantSettings, OnToggle};

    /// Breite des Fensters (logische Pixel); die Höhe kommt von der Seite
    const WIDTH: f64 = 240.0;
    /// so weit ragt die Figur in die Taskleiste hinein ("sitzt drauf")
    const SINK: f64 = 6.0;

    #[derive(Debug)]
    enum Msg {
        Height(f64),
        Apply { visible: bool, position: String },
        OpenSettings,
        OpenDashboard,
        ToggleBuddy,
        Quit,
    }

    static PROXY: OnceLock<EventLoopProxy<Msg>> = OnceLock::new();

    /// Neue Einstellungen (an/aus, Position) ans Fenster geben.
    pub fn apply(s: &AssistantSettings) {
        if let Some(p) = PROXY.get() {
            let _ = p.send_event(Msg::Apply {
                visible: s.buddy,
                position: s.position.clone(),
            });
        }
    }

    fn work_area() -> RECT {
        let mut r = RECT::default();
        unsafe {
            let _ = SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                Some(&mut r as *mut RECT as *mut _),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            );
        }
        r
    }

    /// Läuft gerade etwas im Vollbild (Spiel, Video)? Dann Figur ausblenden.
    fn fullscreen_app() -> bool {
        unsafe {
            let fg = GetForegroundWindow();
            if fg.is_invalid() {
                return false;
            }
            let mut r = RECT::default();
            if GetWindowRect(fg, &mut r).is_err() {
                return false;
            }
            let mon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if !GetMonitorInfoW(mon, &mut mi).as_bool() {
                return false;
            }
            let m = mi.rcMonitor;
            r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
        }
    }

    pub fn spawn(port: u16, settings: &AssistantSettings, on_toggle: OnToggle) {
        let start_visible = settings.buddy;
        let start_position = settings.position.clone();
        std::thread::Builder::new()
            .name("paddeck-buddy".into())
            .spawn(move || run(port, start_visible, start_position, on_toggle))
            .ok();
    }

    fn label(visible: bool) -> &'static str {
        if visible {
            "Figur ausblenden"
        } else {
            "Figur zeigen"
        }
    }

    fn run(port: u16, mut visible: bool, mut position: String, on_toggle: OnToggle) {
        let event_loop = EventLoopBuilder::<Msg>::with_user_event()
            .with_any_thread(true)
            .build();
        let proxy = event_loop.create_proxy();
        let _ = PROXY.set(proxy.clone());

        // Symbol im Infobereich (unten rechts neben der Uhr)
        let dashboard = MenuItem::with_id(
            "dashboard",
            "PadDeck öffnen (QR-Code, Einstellungen)",
            true,
            None,
        );
        let toggle = MenuItem::with_id("buddy", label(visible), true, None);
        let quit = MenuItem::with_id("quit", "PadDeck beenden", true, None);
        let menu = Menu::new();
        let _ = menu.append_items(&[&dashboard, &toggle, &PredefinedMenuItem::separator(), &quit]);
        let mut tray = TrayIconBuilder::new()
            .with_tooltip(format!("PadDeck läuft (Port {port})"))
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false);
        if let Ok(icon) = Icon::from_rgba(include_bytes!("../assets/tray.rgba").to_vec(), 32, 32) {
            tray = tray.with_icon(icon);
        }
        let _tray = tray
            .build()
            .map_err(|e| eprintln!("Tray-Symbol geht nicht: {e}"))
            .ok();
        let p = proxy.clone();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            let msg = match e.id.as_ref() {
                "dashboard" => Msg::OpenDashboard,
                "buddy" => Msg::ToggleBuddy,
                "quit" => Msg::Quit,
                _ => return,
            };
            let _ = p.send_event(msg);
        })));
        let p = proxy.clone();
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = e
            {
                let _ = p.send_event(Msg::OpenDashboard);
            }
        }));

        // die Figur: durchsichtiges Fenster mit WebView2
        let window = WindowBuilder::new()
            .with_title("PadDeck Buddy")
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top(true)
            .with_resizable(false)
            .with_skip_taskbar(true)
            .with_undecorated_shadow(false)
            .with_visible(false)
            .with_inner_size(LogicalSize::new(WIDTH, 122.0))
            .build(&event_loop)
            .map_err(|e| eprintln!("Buddy-Fenster geht nicht: {e}"))
            .ok();
        let ipc = proxy.clone();
        let webview = window.as_ref().and_then(|w| {
            WebViewBuilder::new()
                .with_url(format!("http://localhost:{port}/buddy.html"))
                .with_transparent(true)
                .with_background_color((0, 0, 0, 0))
                .with_ipc_handler(move |req| {
                    let body = req.body();
                    if let Some(h) = body
                        .strip_prefix("size:")
                        .and_then(|h| h.trim().parse::<f64>().ok())
                    {
                        let _ = ipc.send_event(Msg::Height(h.clamp(60.0, 400.0)));
                    } else if body == "settings" {
                        let _ = ipc.send_event(Msg::OpenSettings);
                    }
                })
                .build(w)
                .map_err(|e| {
                    eprintln!("Buddy braucht WebView2 (ist in Windows 10/11 meist drin): {e}")
                })
                .ok()
        });
        // ohne WebView keine Figur, nur das Tray-Symbol
        let window = if webview.is_some() { window } else { None };

        let mut height = 122.0;
        let mut hidden_for_fullscreen = false;
        let place = |window: &tao::window::Window, height: f64, position: &str| {
            let scale = window.scale_factor();
            window.set_inner_size(LogicalSize::new(WIDTH, height));
            let wa = work_area();
            let w = (WIDTH * scale) as i32;
            let h = (height * scale) as i32;
            let margin = (24.0 * scale) as i32;
            let x = match position {
                "left" => wa.left + margin,
                "center" => (wa.left + wa.right - w) / 2,
                _ => wa.right - w - margin,
            };
            let y = wa.bottom - h + (SINK * scale) as i32;
            window.set_outer_position(PhysicalPosition::new(x, y));
        };
        if let Some(w) = &window {
            place(w, height, &position);
            w.set_visible(visible);
        }

        let mut next_check = Instant::now();
        event_loop.run(move |event, _, flow| {
            let _keep = (&webview, &_tray);
            *flow = ControlFlow::WaitUntil(next_check);
            match event {
                Event::NewEvents(StartCause::ResumeTimeReached { .. })
                | Event::NewEvents(StartCause::Init) => {
                    next_check = Instant::now() + Duration::from_secs(2);
                    *flow = ControlFlow::WaitUntil(next_check);
                    if let (true, Some(window)) = (visible, &window) {
                        // Vollbild-Spiel oder -Video: Figur weg; sonst wieder ganz nach vorn (über die Taskleiste)
                        let full = fullscreen_app();
                        if full != hidden_for_fullscreen {
                            hidden_for_fullscreen = full;
                            window.set_visible(!full);
                        }
                        if !full {
                            window.set_always_on_top(true);
                        }
                    }
                }
                Event::UserEvent(Msg::Height(h)) => {
                    if (h - height).abs() > 0.5 {
                        height = h;
                        if let Some(w) = &window {
                            place(w, height, &position);
                        }
                    }
                }
                Event::UserEvent(Msg::Apply {
                    visible: v,
                    position: p,
                }) => {
                    visible = v;
                    position = p;
                    toggle.set_text(label(visible));
                    if let Some(w) = &window {
                        place(w, height, &position);
                        w.set_visible(visible && !hidden_for_fullscreen);
                    }
                }
                Event::UserEvent(Msg::OpenSettings) => {
                    crate::launcher::open_url(&format!("http://localhost:{port}/pc#assistant"));
                }
                Event::UserEvent(Msg::OpenDashboard) => {
                    crate::launcher::open_url(&format!("http://localhost:{port}/pc"));
                }
                Event::UserEvent(Msg::ToggleBuddy) => on_toggle(!visible),
                Event::UserEvent(Msg::Quit) => std::process::exit(0),
                _ => {}
            }
        });
    }
}
