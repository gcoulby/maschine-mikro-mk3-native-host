//! Keyboard output via SendInput. Combos like "Ctrl+Shift+S".
//! Press = modifiers then key down; release = reverse order key up.

/// Parse a combo into virtual-key codes. Returns an error naming the bad part.
pub fn parse(combo: &str) -> Result<Vec<u16>, String> {
    let mut out = Vec::new();
    for part in combo.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        out.push(vk(part).ok_or_else(|| format!("unknown key \"{part}\""))?);
    }
    if out.is_empty() {
        return Err("empty key combo".into());
    }
    Ok(out)
}

fn vk(name: &str) -> Option<u16> {
    let n = name.to_ascii_lowercase();
    if n.len() == 1 {
        let c = n.as_bytes()[0];
        if c.is_ascii_lowercase() {
            return Some((c - b'a' + 0x41) as u16);
        }
        if c.is_ascii_digit() {
            return Some(c as u16);
        }
    }
    if let Some(f) = n.strip_prefix('f') {
        if let Ok(k) = f.parse::<u16>() {
            if (1..=24).contains(&k) {
                return Some(0x70 + k - 1);
            }
        }
    }
    Some(match n.as_str() {
        "ctrl" | "control" => 0x11,
        "shift" => 0x10,
        "alt" => 0x12,
        "win" | "meta" | "super" => 0x5B,
        "space" => 0x20,
        "enter" | "return" => 0x0D,
        "tab" => 0x09,
        "esc" | "escape" => 0x1B,
        "backspace" => 0x08,
        "delete" | "del" => 0x2E,
        "insert" | "ins" => 0x2D,
        "home" => 0x24,
        "end" => 0x23,
        "pageup" | "pgup" => 0x21,
        "pagedown" | "pgdn" => 0x22,
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "minus" | "-" => 0xBD,
        "equals" | "plus" | "=" => 0xBB,
        "comma" | "," => 0xBC,
        "period" | "." => 0xBE,
        "slash" | "/" => 0xBF,
        "semicolon" | ";" => 0xBA,
        "quote" | "'" => 0xDE,
        "lbracket" | "[" => 0xDB,
        "rbracket" | "]" => 0xDD,
        "backslash" | "\\" => 0xDC,
        "backquote" | "`" => 0xC0,
        "numpad0" => 0x60, "numpad1" => 0x61, "numpad2" => 0x62, "numpad3" => 0x63, "numpad4" => 0x64,
        "numpad5" => 0x65, "numpad6" => 0x66, "numpad7" => 0x67, "numpad8" => 0x68, "numpad9" => 0x69,
        "mediaplaypause" | "playpause" => 0xB3,
        "medianext" => 0xB0,
        "mediaprev" => 0xB1,
        "mediastop" => 0xB2,
        "volumeup" => 0xAF,
        "volumedown" => 0xAE,
        "volumemute" | "mute" => 0xAD,
        _ => return None,
    })
}

fn is_extended(vk: u16) -> bool {
    matches!(vk, 0x21..=0x28 | 0x2D | 0x2E | 0x5B | 0xAD..=0xB3)
}

#[cfg(windows)]
pub fn send(combo: &str, down: bool) -> Result<(), String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    let keys = parse(combo)?;
    let order: Vec<u16> = if down { keys } else { keys.into_iter().rev().collect() };
    let inputs: Vec<INPUT> = order
        .iter()
        .map(|&k| {
            let mut flags = if down { KEYBD_EVENT_FLAGS(0) } else { KEYEVENTF_KEYUP };
            if is_extended(k) {
                flags |= KEYEVENTF_EXTENDEDKEY;
            }
            let scan = unsafe { MapVirtualKeyW(k as u32, MAPVK_VK_TO_VSC) } as u16;
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT { wVk: VIRTUAL_KEY(k), wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 },
                },
            }
        })
        .collect();
    let n = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    if n as usize != inputs.len() {
        return Err(format!("SendInput sent {n}/{} events (blocked by UIPI?)", inputs.len()));
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn send(combo: &str, _down: bool) -> Result<(), String> {
    parse(combo)?;
    Err("key shortcuts are Windows-only for now".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_combos() {
        assert_eq!(parse("Ctrl+Shift+S").unwrap(), vec![0x11, 0x10, 0x53]);
        assert_eq!(parse("Space").unwrap(), vec![0x20]);
        assert_eq!(parse("F5").unwrap(), vec![0x74]);
        assert_eq!(parse("ctrl + z").unwrap(), vec![0x11, 0x5A]);
        assert!(parse("Ctrl+Bogus").is_err());
        assert!(parse("").is_err());
    }
}
