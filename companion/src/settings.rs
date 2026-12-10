//! Einstellungen des Assistenten: Name, Aussehen der Figur, Anbieter (lokal oder API).
//! Gespeichert in `assistant.json` neben der .exe. Der API-Schlüssel ist unter Windows mit
//! DPAPI verschlüsselt (nur dein Windows-Konto kann ihn lesen) und geht nie an Geräte raus.

use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const LOOKS: &[&str] = &["blob", "robo", "kitty", "orb"];
pub const PROVIDERS: &[&str] = &["ollama", "openai", "anthropic"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AssistantSettings {
    /// Name des Assistenten, gleichzeitig das Aktivierungswort ("Hey Nova")
    pub name: String,
    /// Aussehen der Figur: blob | robo | kitty | orb
    pub look: String,
    /// Farbe der Figur (#rrggbb)
    pub color: String,
    /// Figur über der Taskleiste anzeigen
    pub buddy: bool,
    /// Position auf der Taskleiste: left | center | right
    pub position: String,
    /// Dauerhaft auf den Namen hören (experimentell, braucht mehr CPU)
    pub wake: bool,
    /// ollama | openai (auch Groq, OpenRouter, LM Studio …) | anthropic
    pub provider: String,
    /// leer = Standard des Anbieters
    pub model: String,
    /// leer = Standard des Anbieters
    pub base_url: String,
    /// verschlüsselt (Windows) bzw. Klartext (sonst); nie nach außen
    #[serde(rename = "apiKey")]
    pub api_key_stored: String,
}

impl Default for AssistantSettings {
    fn default() -> Self {
        Self {
            name: "Deck".into(),
            look: "blob".into(),
            color: "#b8f26b".into(),
            buddy: true,
            position: "right".into(),
            wake: false,
            provider: "ollama".into(),
            model: String::new(),
            base_url: String::new(),
            api_key_stored: String::new(),
        }
    }
}

impl AssistantSettings {
    pub fn model(&self) -> String {
        if let Ok(m) = std::env::var("PADDECK_ASSISTANT_MODEL") {
            return m;
        }
        if !self.model.trim().is_empty() {
            return self.model.trim().to_string();
        }
        match self.provider.as_str() {
            "openai" => "gpt-4.1-mini".into(),
            "anthropic" => "claude-haiku-5-5".into(),
            _ => "qwen3.5:4b".into(),
        }
    }

    pub fn base_url(&self) -> String {
        if self.provider == "ollama" {
            if let Ok(u) = std::env::var("PADDECK_OLLAMA_URL") {
                return u.trim_end_matches('/').to_string();
            }
        }
        if !self.base_url.trim().is_empty() {
            return self.base_url.trim().trim_end_matches('/').to_string();
        }
        match self.provider.as_str() {
            "openai" => "https://api.openai.com/v1".into(),
            "anthropic" => "https://api.anthropic.com".into(),
            _ => "http://127.0.0.1:11434".into(),
        }
    }

    pub fn api_key(&self) -> String {
        unprotect(&self.api_key_stored)
    }

    /// Ohne Schlüssel, für Geräte und Dashboard.
    pub fn public(&self) -> Value {
        json!({
            "type": "assistantSettings",
            "name": self.name,
            "look": self.look,
            "color": self.color,
            "buddy": self.buddy,
            "position": self.position,
            "wake": self.wake,
            "provider": self.provider,
            "model": self.model,
            "defaultModel": AssistantSettings { model: String::new(), ..self.clone() }.model(),
            "baseUrl": self.base_url,
            "defaultBaseUrl": AssistantSettings { base_url: String::new(), ..self.clone() }.base_url(),
            "hasKey": !self.api_key_stored.is_empty(),
            "looks": LOOKS,
            "providers": PROVIDERS,
        })
    }

    /// Änderungen aus dem Dashboard übernehmen (nur bekannte Felder, mit Grenzen).
    pub fn apply(&mut self, patch: &Value) {
        let text = |k: &str, max: usize| {
            patch[k]
                .as_str()
                .map(|s| s.trim().chars().take(max).collect::<String>())
        };
        if let Some(n) = text("name", 20) {
            let n: String = n
                .chars()
                .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-')
                .collect();
            if !n.trim().is_empty() {
                self.name = n.trim().to_string();
            }
        }
        if let Some(l) = text("look", 20).filter(|l| LOOKS.contains(&l.as_str())) {
            self.look = l;
        }
        if let Some(c) = text("color", 7).filter(|c| {
            c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit())
        }) {
            self.color = c.to_lowercase();
        }
        if let Some(b) = patch["buddy"].as_bool() {
            self.buddy = b;
        }
        if let Some(p) =
            text("position", 10).filter(|p| ["left", "center", "right"].contains(&p.as_str()))
        {
            self.position = p;
        }
        if let Some(w) = patch["wake"].as_bool() {
            self.wake = w;
        }
        if let Some(p) = text("provider", 20).filter(|p| PROVIDERS.contains(&p.as_str())) {
            if p != self.provider {
                // anderer Anbieter: Modell und Adresse zurück auf Standard
                self.model.clear();
                self.base_url.clear();
            }
            self.provider = p;
        }
        if let Some(m) = text("model", 100) {
            self.model = m;
        }
        if let Some(u) = text("baseUrl", 200) {
            if u.is_empty() || u.starts_with("http://") || u.starts_with("https://") {
                self.base_url = u;
            }
        }
        if let Some(k) = text("apiKey", 400) {
            // leer lassen = Schlüssel behalten; "-" = löschen
            if k == "-" {
                self.api_key_stored.clear();
            } else if !k.is_empty() {
                self.api_key_stored = protect(&k);
            }
        }
    }
}

fn path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("assistant.json")
}

static SETTINGS: Mutex<Option<AssistantSettings>> = Mutex::new(None);

pub fn get() -> AssistantSettings {
    let mut s = SETTINGS.lock().unwrap();
    s.get_or_insert_with(|| {
        std::fs::read_to_string(path())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    })
    .clone()
}

pub fn update(patch: &Value) -> AssistantSettings {
    let mut s = get();
    s.apply(patch);
    if let Ok(text) = serde_json::to_string_pretty(&s) {
        if let Err(e) = std::fs::write(path(), text) {
            eprintln!("assistant.json nicht gespeichert: {e}");
        }
    }
    *SETTINGS.lock().unwrap() = Some(s.clone());
    s
}

#[cfg(windows)]
fn protect(plain: &str) -> String {
    dpapi::protect(plain)
        .map(|b| format!("dpapi:{b}"))
        .unwrap_or_else(|| plain.to_string())
}

#[cfg(windows)]
fn unprotect(stored: &str) -> String {
    match stored.strip_prefix("dpapi:") {
        Some(b) => dpapi::unprotect(b).unwrap_or_default(),
        None => stored.to_string(),
    }
}

#[cfg(not(windows))]
fn protect(plain: &str) -> String {
    plain.to_string()
}

#[cfg(not(windows))]
fn unprotect(stored: &str) -> String {
    stored.to_string()
}

#[cfg(windows)]
mod dpapi {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    fn hex(b: &[u8]) -> String {
        b.iter().map(|x| format!("{x:02x}")).collect()
    }

    fn unhex(s: &str) -> Option<Vec<u8>> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok())
            .collect()
    }

    fn run(data: &[u8], encrypt: bool) -> Option<Vec<u8>> {
        let input = CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as *mut u8,
        };
        let mut out = CRYPT_INTEGER_BLOB::default();
        unsafe {
            let r = if encrypt {
                CryptProtectData(
                    &input,
                    None,
                    None,
                    None,
                    None,
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut out,
                )
            } else {
                CryptUnprotectData(
                    &input,
                    None,
                    None,
                    None,
                    None,
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut out,
                )
            };
            r.ok()?;
            let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            let _ = LocalFree(HLOCAL(out.pbData as _));
            Some(bytes)
        }
    }

    pub fn protect(plain: &str) -> Option<String> {
        run(plain.as_bytes(), true).map(|b| hex(&b))
    }

    pub fn unprotect(stored: &str) -> Option<String> {
        String::from_utf8(run(&unhex(stored)?, false)?).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_validates() {
        let mut s = AssistantSettings::default();
        s.apply(&json!({
            "name": "  Nova<script>  ", "look": "robo", "color": "#FF00AA", "position": "middle",
            "provider": "anthropic", "baseUrl": "file:///etc", "apiKey": "sk-test", "wake": true
        }));
        assert_eq!(s.name, "Novascript");
        assert_eq!(s.look, "robo");
        assert_eq!(s.color, "#ff00aa");
        assert_eq!(s.position, "right");
        assert_eq!(s.provider, "anthropic");
        assert_eq!(s.base_url, "");
        assert_eq!(s.api_key(), "sk-test");
        assert!(s.wake);
        assert_eq!(s.model(), "claude-haiku-5-5");
        s.apply(&json!({ "look": "dragon", "apiKey": "" }));
        assert_eq!(s.look, "robo");
        assert_eq!(s.api_key(), "sk-test");
        s.apply(&json!({ "apiKey": "-" }));
        assert_eq!(s.api_key(), "");
    }

    #[test]
    fn public_has_no_key() {
        let mut s = AssistantSettings::default();
        s.apply(&json!({ "apiKey": "sk-secret" }));
        let p = s.public().to_string();
        assert!(!p.contains("sk-secret"));
        assert!(p.contains("\"hasKey\":true"));
    }
}
