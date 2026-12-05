//! Programme starten (alles aus dem Startmenü, inkl. Steam-Spiele) und Power-Aktionen
//! (Sperren, Bildschirm aus, Energiesparen, Neustart, Herunterfahren).

use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct LaunchItem {
    pub id: String,
    pub name: String,
    /// Unterordner im Startmenü, z. B. "Steam" – leer, wenn direkt im Startmenü
    pub folder: String,
}

#[derive(Debug, Serialize)]
pub struct LauncherState<'a> {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub items: &'a [LaunchItem],
}

/// Ergebnis eines Scans: Liste fürs iPad + ID -> Pfad zum Starten.
#[derive(Default)]
pub struct Catalog {
    pub items: Vec<LaunchItem>,
    pub paths: HashMap<String, PathBuf>,
}

/// Einträge, die man nie starten will.
const SKIP_WORDS: &[&str] = &[
    "uninstall",
    "deinstall",
    "readme",
    "read me",
    "release notes",
    "help",
    "hilfe",
    "manual",
    "handbuch",
    "website",
    "support",
    "license",
    "lizenz",
    "changelog",
    "documentation",
];

fn start_menu_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(p) = std::env::var("ProgramData") {
        dirs.push(Path::new(&p).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Ok(p) = std::env::var("APPDATA") {
        dirs.push(Path::new(&p).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    dirs
}

pub fn scan() -> Catalog {
    let mut found: BTreeMap<String, (LaunchItem, PathBuf)> = BTreeMap::new();
    for root in start_menu_dirs() {
        walk(&root, &root, 0, &mut found);
    }
    let mut catalog = Catalog::default();
    for (_, (item, path)) in found {
        catalog.paths.insert(item.id.clone(), path);
        catalog.items.push(item);
    }
    catalog
}

fn walk(
    root: &Path,
    dir: &Path,
    depth: usize,
    found: &mut BTreeMap<String, (LaunchItem, PathBuf)>,
) {
    if depth > 3 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(root, &path, depth + 1, found);
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext != "lnk" && ext != "url" {
            continue;
        }
        let Some(name) = path
            .file_stem()
            .and_then(|s| s.to_str())
            .map(str::to_string)
        else {
            continue;
        };
        let lower = name.to_lowercase();
        if SKIP_WORDS.iter().any(|w| lower.contains(w)) {
            continue;
        }
        let folder = path
            .parent()
            .and_then(|p| p.strip_prefix(root).ok())
            .map(|p| p.to_string_lossy().replace('\\', " / "))
            .unwrap_or_default();
        // Gleicher Name in beiden Startmenüs (alle Benutzer / nur du): nur einmal zeigen.
        let key = lower.clone();
        if found.contains_key(&key) {
            continue;
        }
        let id = stable_id(&path);
        found.insert(key, (LaunchItem { id, name, folder }, path));
    }
}

fn stable_id(path: &Path) -> String {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    path.to_string_lossy().to_lowercase().hash(&mut h);
    format!("{:016x}", h.finish())
}

#[derive(Debug, Clone, Copy)]
pub enum Power {
    Lock,
    MonitorOff,
    Sleep,
    Restart,
    Shutdown,
}

impl Power {
    pub fn parse(action: &str) -> Option<Self> {
        Some(match action {
            "power.lock" => Self::Lock,
            "power.monitorOff" => Self::MonitorOff,
            "power.sleep" => Self::Sleep,
            "power.restart" => Self::Restart,
            "power.shutdown" => Self::Shutdown,
            _ => return None,
        })
    }
}

#[cfg(windows)]
mod imp {
    use std::os::windows::process::CommandExt;
    use std::path::Path;

    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::System::Power::SetSuspendState;
    use windows::Win32::System::Shutdown::LockWorkStation;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::{
        PostMessageW, SC_MONITORPOWER, SW_SHOWNORMAL, WM_SYSCOMMAND,
    };

    use super::Power;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const HWND_BROADCAST: isize = 0xFFFF;

    pub fn launch(path: &Path) {
        let file = HSTRING::from(path.as_os_str());
        let verb = HSTRING::from("open");
        unsafe {
            let result = ShellExecuteW(
                None,
                &verb,
                &file,
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
            if result.0 as isize <= 32 {
                println!(
                    "Starten fehlgeschlagen ({}): {}",
                    result.0 as isize,
                    path.display()
                );
            }
        }
    }

    /// Link im Standardbrowser öffnen.
    pub fn open_url(url: &str) {
        let file = HSTRING::from(url);
        let verb = HSTRING::from("open");
        unsafe {
            ShellExecuteW(
                None,
                &verb,
                &file,
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
        }
    }

    pub fn power(action: Power) {
        unsafe {
            match action {
                Power::Lock => {
                    let _ = LockWorkStation();
                }
                Power::MonitorOff => {
                    let _ = PostMessageW(
                        HWND(HWND_BROADCAST as *mut core::ffi::c_void),
                        WM_SYSCOMMAND,
                        WPARAM(SC_MONITORPOWER as usize),
                        LPARAM(2),
                    );
                }
                Power::Sleep => {
                    let _ = SetSuspendState(false, false, false);
                }
                Power::Restart => shutdown("/r"),
                Power::Shutdown => shutdown("/s"),
            }
        }
    }

    fn shutdown(flag: &str) {
        let _ = std::process::Command::new("shutdown")
            .args([flag, "/t", "0"])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
}

#[cfg(not(windows))]
mod imp {
    use std::path::Path;

    use super::Power;

    pub fn launch(path: &Path) {
        println!("(kein Windows) würde starten: {}", path.display());
    }
    pub fn power(action: Power) {
        println!("(kein Windows) Power: {action:?}");
    }
    pub fn open_url(url: &str) {
        println!("(kein Windows) würde öffnen: {url}");
    }
}

pub use imp::{launch, open_url, power};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walk_finds_shortcuts_and_skips_uninstallers() {
        let root = std::env::temp_dir().join(format!("paddeck-test-{}", std::process::id()));
        let steam = root.join("Steam");
        std::fs::create_dir_all(&steam).unwrap();
        std::fs::write(root.join("Discord.lnk"), b"").unwrap();
        std::fs::write(root.join("Uninstall Discord.lnk"), b"").unwrap();
        std::fs::write(steam.join("Rocket League.url"), b"").unwrap();
        std::fs::write(steam.join("notes.txt"), b"").unwrap();

        let mut found = BTreeMap::new();
        walk(&root, &root, 0, &mut found);
        let names: Vec<_> = found
            .values()
            .map(|(i, _)| (i.name.as_str(), i.folder.as_str()))
            .collect();
        assert_eq!(names, vec![("Discord", ""), ("Rocket League", "Steam")]);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
