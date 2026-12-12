//! Iniezione input tramite Win32 SendInput e mappatura dei codici virtuali.
//! Su piattaforme diverse da Windows le funzioni non fanno nulla.

pub fn vk_for(name: &str) -> Option<u16> {
    let key = name.trim().to_lowercase();
    let vk = match key.as_str() {
        "ctrl" | "control" => 0x11,
        "shift" => 0x10,
        "alt" => 0x12,
        "win" => 0x5B,
        "tab" => 0x09,
        "enter" => 0x0D,
        "esc" | "escape" => 0x1B,
        "space" => 0x20,
        "backspace" => 0x08,
        "f1" => 0x70,
        "f2" => 0x71,
        "f3" => 0x72,
        "f4" => 0x73,
        "f5" => 0x74,
        "f6" => 0x75,
        "f7" => 0x76,
        "f8" => 0x77,
        "f9" => 0x78,
        "f10" => 0x79,
        "f11" => 0x7A,
        "f12" => 0x7B,
        _ => {
            let mut chars = key.chars();
            let ch = chars.next()?;
            if chars.next().is_none() {
                let upper = ch.to_ascii_uppercase();
                if upper.is_ascii_alphanumeric() {
                    return Some(upper as u16);
                }
            }
            return None;
        }
    };
    Some(vk)
}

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
        0x70..=0x7B => None,
        0x41..=0x5A => None,
        0x30..=0x39 => None,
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
    format!("vk{:02x}", vk)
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
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYBD_EVENT_FLAGS,
        KEYEVENTF_KEYUP, MOUSEINPUT, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
        MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
        MOUSEEVENTF_WHEEL, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSE_EVENT_FLAGS,
        VIRTUAL_KEY,
    };
    use windows::Win32::UI::WindowsAndMessaging::SetCursorPos;

    const XBUTTON1: u32 = 0x0001;
    const XBUTTON2: u32 = 0x0002;

    fn send(inputs: &[INPUT]) {
        if inputs.is_empty() {
            return;
        }
        unsafe {
            SendInput(inputs, std::mem::size_of::<INPUT>() as i32);
        }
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

    fn key_input(vk: u16, up: bool) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(vk),
                    wScan: 0,
                    dwFlags: if up {
                        KEYEVENTF_KEYUP
                    } else {
                        KEYBD_EVENT_FLAGS(0)
                    },
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    pub fn send_mouse_click(button: &str, action: &str) {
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
        send(&inputs);
    }

    pub fn send_mouse_wheel(delta: i32) {
        let input = mouse_input(MOUSEEVENTF_WHEEL, delta as u32);
        send(&[input]);
    }

    pub fn send_key_stroke(key: &str, action: &str) {
        let Some(vk) = vk_for(key) else {
            return;
        };
        let mut inputs: Vec<INPUT> = Vec::with_capacity(2);
        if action == "down" || action == "press" {
            inputs.push(key_input(vk, false));
        }
        if action == "up" || action == "press" {
            inputs.push(key_input(vk, true));
        }
        send(&inputs);
    }

    pub fn send_key_combination(keys: &[String]) {
        let vks: Vec<u16> = keys.iter().filter_map(|k| vk_for(k)).collect();
        let downs: Vec<INPUT> = vks.iter().map(|vk| key_input(*vk, false)).collect();
        send(&downs);
        std::thread::sleep(std::time::Duration::from_millis(10));
        let ups: Vec<INPUT> = vks.iter().rev().map(|vk| key_input(*vk, true)).collect();
        send(&ups);
    }

    pub fn move_cursor(x: i32, y: i32) {
        unsafe {
            let _ = SetCursorPos(x, y);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn send_mouse_click(_button: &str, _action: &str) {}
    pub fn send_mouse_wheel(_delta: i32) {}
    pub fn send_key_stroke(_key: &str, _action: &str) {}
    pub fn send_key_combination(_keys: &[String]) {}
    pub fn move_cursor(_x: i32, _y: i32) {}
}

pub use imp::*;
