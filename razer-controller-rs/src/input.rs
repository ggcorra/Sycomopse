//! Iniezione input tramite Win32 SendInput e mappatura dei codici virtuali.
//! Su piattaforme diverse da Windows le funzioni non fanno nulla.

/// Codice virtuale Windows di un nome di tasto.
///
/// Accetta nomi ("ctrl", "enter", "pgup", "f5"), lettere, numeri, segni di
/// punteggiatura e i nomi "vkXX" prodotti dal registratore di macro.
pub fn vk_for(name: &str) -> Option<u16> {
    let key = name.trim().to_lowercase();
    if key.is_empty() {
        return None;
    }

    // Nomi fuori tabella scritti dal registratore: "vk2e".
    if let Some(hex) = key.strip_prefix("vk") {
        if !hex.is_empty() && hex.len() <= 2 {
            if let Ok(vk) = u16::from_str_radix(hex, 16) {
                if vk > 0 {
                    return Some(vk);
                }
            }
        }
    }

    let named = match key.as_str() {
        "ctrl" | "control" => 0x11,
        "rctrl" => 0xA3,
        "shift" => 0x10,
        "rshift" => 0xA1,
        "alt" => 0x12,
        "ralt" | "altgr" => 0xA5,
        "win" | "meta" | "super" => 0x5B,
        "rwin" => 0x5C,
        "tab" => 0x09,
        "enter" | "return" | "invio" => 0x0D,
        "esc" | "escape" => 0x1B,
        "space" | "spazio" => 0x20,
        "backspace" | "back" => 0x08,
        "delete" | "del" | "canc" => 0x2E,
        "insert" | "ins" => 0x2D,
        "home" => 0x24,
        "end" => 0x23,
        "pgup" | "pageup" => 0x21,
        "pgdn" | "pagedown" | "pgdown" => 0x22,
        "up" | "arrowup" | "su" => 0x26,
        "down" | "arrowdown" | "giu" | "giù" => 0x28,
        "left" | "arrowleft" | "sinistra" => 0x25,
        "right" | "arrowright" | "destra" => 0x27,
        "caps" | "capslock" => 0x14,
        "numlock" => 0x90,
        "scrolllock" => 0x91,
        "printscreen" | "prtsc" | "stamp" => 0x2C,
        "pause" => 0x13,
        "menu" | "apps" => 0x5D,
        "comma" | "virgola" => 0xBC,
        "period" | "dot" | "punto" => 0xBE,
        "slash" | "barra" => 0xBF,
        "semicolon" => 0xBA,
        "quote" | "apostrophe" => 0xDE,
        "lbracket" => 0xDB,
        "rbracket" => 0xDD,
        "backslash" => 0xDC,
        "minus" | "dash" | "meno" => 0xBD,
        "equal" | "equals" => 0xBB,
        "plus" | "piu" | "più" => 0xBB,
        "backtick" | "grave" => 0xC0,
        _ => 0,
    };
    if named != 0 {
        return Some(named);
    }

    if let Some(number) = key.strip_prefix('f').and_then(|n| n.parse::<u16>().ok()) {
        if (1..=24).contains(&number) {
            return Some(0x6F + number);
        }
    }

    let mut chars = key.chars();
    let ch = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    match ch {
        'a'..='z' | '0'..='9' => Some(ch.to_ascii_uppercase() as u16),
        ',' => Some(0xBC),
        '.' => Some(0xBE),
        '/' => Some(0xBF),
        ';' => Some(0xBA),
        '\'' => Some(0xDE),
        '[' => Some(0xDB),
        ']' => Some(0xDD),
        '\\' => Some(0xDC),
        '-' => Some(0xBD),
        '=' | '+' => Some(0xBB),
        '`' => Some(0xC0),
        _ => None,
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn key_name_from_vk(vk: u32) -> String {
    let name = match vk {
        0x11 => Some("ctrl"),
        0x10 => Some("shift"),
        0x12 => Some("alt"),
        0x5B => Some("win"),
        0x09 => Some("tab"),
        0x0D => Some("enter"),
        0x1B => Some("esc"),
        0x20 => Some("space"),
        0x08 => Some("backspace"),
        0x25 => Some("left"),
        0x26 => Some("up"),
        0x27 => Some("right"),
        0x28 => Some("down"),
        0x2D => Some("insert"),
        0x2E => Some("delete"),
        0x24 => Some("home"),
        0x23 => Some("end"),
        0x21 => Some("pgup"),
        0x22 => Some("pgdn"),
        0xBC => Some("comma"),
        0xBE => Some("period"),
        0xBF => Some("slash"),
        0xBA => Some("semicolon"),
        0xDE => Some("quote"),
        0xDB => Some("lbracket"),
        0xDD => Some("rbracket"),
        0xDC => Some("backslash"),
        0xBD => Some("minus"),
        0xBB => Some("equal"),
        0xC0 => Some("backtick"),
        _ => None,
    };

    if let Some(name) = name {
        return name.to_string();
    }
    if (0x70..=0x7B).contains(&vk) {
        return format!("f{}", vk - 0x6F);
    }
    if (0x41..=0x5A).contains(&vk) {
        return ((vk as u8) as char).to_ascii_lowercase().to_string();
    }
    if (0x30..=0x39).contains(&vk) {
        return ((vk as u8) as char).to_string();
    }
    format!("vk{vk:02x}")
}

/// Tasto virtuale della funzione F1..F12 a partire dal nome hotkey ("F6").
pub fn function_key_vk(name: &str) -> Option<u16> {
    let key = name.trim().to_uppercase();
    let number: u16 = key.strip_prefix('F')?.parse().ok()?;
    if (1..=12).contains(&number) {
        Some(0x6F + number)
    } else {
        None
    }
}

#[cfg(windows)]
mod imp {
    use super::vk_for;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT,
        KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE,
        MAPVK_VK_TO_VSC, MOUSEINPUT, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
        MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
        MOUSEEVENTF_WHEEL, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSE_EVENT_FLAGS, VIRTUAL_KEY,
    };
    use windows::Win32::UI::WindowsAndMessaging::SetCursorPos;

    const XBUTTON1: u32 = 0x0001;
    const XBUTTON2: u32 = 0x0002;
    /// Durata della pressione: sotto i 20 ms alcuni giochi non la vedono.
    const KEY_HOLD_MS: u64 = 35;

    fn send(inputs: &[INPUT]) -> bool {
        if inputs.is_empty() {
            return true;
        }
        let sent = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
        sent as usize == inputs.len()
    }

    fn mouse_input(flags: MOUSE_EVENT_FLAGS, data: u32) -> INPUT {
        INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: 0,
                    dy: 0,
                    mouseData: data,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    fn is_extended_vk(vk: u16) -> bool {
        matches!(
            vk,
            0x21..=0x28 | 0x2C | 0x2D | 0x2E | 0x6F | 0x90 | 0xA3 | 0xA5 | 0x5B | 0x5C
        )
    }

    fn key_input(vk: u16, up: bool) -> INPUT {
        let mut flags: u32 = 0;
        if up {
            flags |= KEYEVENTF_KEYUP.0;
        }
        if is_extended_vk(vk) {
            flags |= KEYEVENTF_EXTENDEDKEY.0;
        }

        // Il codice scansione fa vedere il tasto anche alle app che leggono il
        // raw input; i tasti del tastierino dipendono da NumLock e restano su VK.
        let mut scan = 0u16;
        if !(0x60..=0x6F).contains(&vk) {
            let mapped = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } as u16;
            if mapped != 0 {
                scan = mapped;
                flags |= KEYEVENTF_SCANCODE.0;
            }
        }
        let use_scan = scan != 0;

        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: if use_scan { VIRTUAL_KEY(0) } else { VIRTUAL_KEY(vk) },
                    wScan: scan,
                    dwFlags: KEYBD_EVENT_FLAGS(flags),
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    fn is_modifier(vk: u16) -> bool {
        matches!(
            vk,
            0x10 | 0x11 | 0x12 | 0x5B | 0x5C | 0xA0 | 0xA1 | 0xA2 | 0xA3 | 0xA4 | 0xA5
        )
    }

    /// Modificatori prima, poi gli altri tasti, senza doppioni.
    fn order_keys(vks: &[u16]) -> Vec<u16> {
        let mut ordered: Vec<u16> = Vec::with_capacity(vks.len());
        for vk in vks {
            if !ordered.contains(vk) {
                ordered.push(*vk);
            }
        }
        let mut result: Vec<u16> = ordered.iter().copied().filter(|vk| is_modifier(*vk)).collect();
        result.extend(ordered.iter().copied().filter(|vk| !is_modifier(*vk)));
        result
    }

    /// Pressione completa di una combinazione di tasti. Ritorna `false` se
    /// Windows ha rifiutato l'iniezione (per esempio verso una finestra elevata).
    pub fn send_key_combo_vks(vks: &[u16]) -> bool {
        let ordered = order_keys(vks);
        if ordered.is_empty() {
            return false;
        }
        let downs: Vec<INPUT> = ordered.iter().map(|vk| key_input(*vk, false)).collect();
        let ups: Vec<INPUT> = ordered.iter().rev().map(|vk| key_input(*vk, true)).collect();
        let down_ok = send(&downs);
        std::thread::sleep(std::time::Duration::from_millis(KEY_HOLD_MS));
        let up_ok = send(&ups);
        down_ok && up_ok
    }

    pub fn send_mouse_click(button: &str, action: &str) -> bool {
        let (down, up, data) = match button {
            "right" => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0),
            "middle" => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
            "x1" => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, XBUTTON1),
            "x2" => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, XBUTTON2),
            _ => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0),
        };

        let mut inputs: Vec<INPUT> = Vec::with_capacity(2);
        if action == "down" || action == "click" {
            inputs.push(mouse_input(down, data));
        }
        if action == "up" || action == "click" {
            inputs.push(mouse_input(up, data));
        }
        send(&inputs)
    }

    pub fn send_mouse_wheel(delta: i32) {
        let input = mouse_input(MOUSEEVENTF_WHEEL, delta as u32);
        send(&[input]);
    }

    pub fn send_key_stroke(key: &str, action: &str) -> bool {
        let Some(vk) = vk_for(key) else {
            return false;
        };
        let mut inputs: Vec<INPUT> = Vec::with_capacity(2);
        if action == "down" || action == "press" {
            inputs.push(key_input(vk, false));
        }
        if action == "up" || action == "press" {
            inputs.push(key_input(vk, true));
        }
        send(&inputs)
    }

    pub fn move_cursor(x: i32, y: i32) {
        unsafe {
            let _ = SetCursorPos(x, y);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    #[allow(dead_code)]
    pub fn send_key_combo_vks(_vks: &[u16]) -> bool {
        true
    }
    pub fn send_mouse_click(_button: &str, _action: &str) -> bool {
        true
    }
    pub fn send_mouse_wheel(_delta: i32) {}
    pub fn send_key_stroke(_key: &str, _action: &str) -> bool {
        true
    }
    pub fn move_cursor(_x: i32, _y: i32) {}
}

pub use imp::*;
