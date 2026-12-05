//! Tastenkombis wie "ctrl+shift+m" in Windows-Tastencodes (Virtual Keys) übersetzen.

/// Übersetzt eine Kombi in Tastencodes, in Drück-Reihenfolge. `None` bei unbekannter Taste.
pub fn parse_combo(combo: &str) -> Option<Vec<u16>> {
    let mut keys = Vec::new();
    for part in combo.split('+').map(|p| p.trim().to_ascii_lowercase()) {
        if part.is_empty() {
            return None;
        }
        keys.push(vk(&part)?);
    }
    if keys.is_empty() {
        None
    } else {
        Some(keys)
    }
}

fn vk(name: &str) -> Option<u16> {
    let code = match name {
        "ctrl" | "strg" | "control" => 0x11,
        "shift" | "umschalt" => 0x10,
        "alt" => 0x12,
        "win" | "windows" | "meta" | "super" => 0x5B,
        "esc" | "escape" => 0x1B,
        "tab" => 0x09,
        "space" | "leertaste" => 0x20,
        "enter" | "return" => 0x0D,
        "backspace" => 0x08,
        "delete" | "del" | "entf" => 0x2E,
        "insert" | "einfg" => 0x2D,
        "home" | "pos1" => 0x24,
        "end" | "ende" => 0x23,
        "pageup" => 0x21,
        "pagedown" => 0x22,
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "printscreen" | "print" | "druck" => 0x2C,
        "pause" => 0x13,
        "volumemute" => 0xAD,
        "volumedown" => 0xAE,
        "volumeup" => 0xAF,
        "medianext" => 0xB0,
        "mediaprev" => 0xB1,
        "mediastop" => 0xB2,
        "mediaplaypause" => 0xB3,
        _ => {
            let b = name.as_bytes();
            if b.len() == 1 && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit()) {
                return Some(b[0].to_ascii_uppercase() as u16);
            }
            if let Some(n) = name.strip_prefix('f').and_then(|n| n.parse::<u16>().ok()) {
                if (1..=24).contains(&n) {
                    return Some(0x70 + n - 1);
                }
            }
            return None;
        }
    };
    Some(code)
}

#[cfg(test)]
mod tests {
    use super::parse_combo;

    #[test]
    fn combos() {
        assert_eq!(parse_combo("ctrl+shift+m"), Some(vec![0x11, 0x10, 0x4D]));
        assert_eq!(parse_combo("Win + Shift + S"), Some(vec![0x5B, 0x10, 0x53]));
        assert_eq!(parse_combo("f13"), Some(vec![0x7C]));
        assert_eq!(parse_combo("ctrl+3"), Some(vec![0x11, 0x33]));
        assert_eq!(parse_combo("ctrl+"), None);
        assert_eq!(parse_combo("ctrl+banana"), None);
    }
}
