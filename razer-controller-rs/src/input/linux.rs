//! Iniezione input su Linux tramite uinput e mappatura nomi tasti <-> evdev.
//!
//! I dispositivi virtuali (mouse e tastiera) sono creati una sola volta e
//! condivisi da hook, motori delle macro e clic automatico. Gli eventi emessi
//! arrivano al sistema come input normale, su X11 e su Wayland.

use super::{order_keys, KEY_HOLD_MS};
use evdev::uinput::VirtualDevice;
use evdev::{
    AttributeSet, BusType, Device, EventSummary, InputEvent, InputId, KeyCode, KeyEvent,
    RelativeAxisCode, RelativeAxisEvent,
};
use std::fs;
use std::io;
use std::os::fd::RawFd;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::thread::JoinHandle;

pub(crate) const VIRTUAL_MOUSE_NAME: &str = "Mouse Control Center Virtual Mouse";
pub(crate) const VIRTUAL_KEYBOARD_NAME: &str = "Mouse Control Center Virtual Keyboard";

struct VirtualDevices {
    mouse: Mutex<VirtualDevice>,
    keyboard: Mutex<VirtualDevice>,
}

static DEVICES: OnceLock<Result<VirtualDevices, String>> = OnceLock::new();

/// Crea i dispositivi uinput se mancano. Ritorna l'errore se `/dev/uinput`
/// non è accessibile o il kernel rifiuta la creazione.
pub fn ensure_devices() -> Result<(), String> {
    match DEVICES.get_or_init(create_devices) {
        Ok(_) => Ok(()),
        Err(message) => Err(message.clone()),
    }
}

fn create_devices() -> Result<VirtualDevices, String> {
    let mouse = create_mouse().map_err(|e| format!("mouse virtuale: {e}"))?;
    let keyboard = create_keyboard().map_err(|e| format!("tastiera virtuale: {e}"))?;
    Ok(VirtualDevices {
        mouse: Mutex::new(mouse),
        keyboard: Mutex::new(keyboard),
    })
}

fn create_mouse() -> io::Result<VirtualDevice> {
    let mut keys = AttributeSet::<KeyCode>::new();
    for key in [
        KeyCode::BTN_LEFT,
        KeyCode::BTN_RIGHT,
        KeyCode::BTN_MIDDLE,
        KeyCode::BTN_SIDE,
        KeyCode::BTN_EXTRA,
    ] {
        keys.insert(key);
    }
    let mut axes = AttributeSet::<RelativeAxisCode>::new();
    for axis in [
        RelativeAxisCode::REL_X,
        RelativeAxisCode::REL_Y,
        RelativeAxisCode::REL_WHEEL,
        RelativeAxisCode::REL_HWHEEL,
        RelativeAxisCode::REL_WHEEL_HI_RES,
        RelativeAxisCode::REL_HWHEEL_HI_RES,
    ] {
        axes.insert(axis);
    }
    VirtualDevice::builder()?
        .name(VIRTUAL_MOUSE_NAME)
        .input_id(InputId::new(BusType::BUS_VIRTUAL, 0x0000, 0x0001, 1))
        .with_keys(&keys)?
        .with_relative_axes(&axes)?
        .build()
}

fn create_keyboard() -> io::Result<VirtualDevice> {
    // Tutti i codici tastiera standard (1..=0xFF): così qualsiasi tasto
    // scelto nella configurazione può essere inviato senza limiti fissi.
    let mut keys = AttributeSet::<KeyCode>::new();
    for code in 1u16..=0xFF {
        keys.insert(KeyCode::new(code));
    }
    VirtualDevice::builder()?
        .name(VIRTUAL_KEYBOARD_NAME)
        .input_id(InputId::new(BusType::BUS_VIRTUAL, 0x0000, 0x0002, 1))
        .with_keys(&keys)?
        .build()
}

fn mouse() -> Result<MutexGuard<'static, VirtualDevice>, String> {
    ensure_devices()?;
    let Some(Ok(devices)) = DEVICES.get() else {
        return Err("Dispositivi virtuali non disponibili.".into());
    };
    devices
        .mouse
        .lock()
        .map_err(|_| "Dispositivo virtuale occupato.".to_string())
}

fn keyboard() -> Result<MutexGuard<'static, VirtualDevice>, String> {
    ensure_devices()?;
    let Some(Ok(devices)) = DEVICES.get() else {
        return Err("Dispositivi virtuali non disponibili.".into());
    };
    devices
        .keyboard
        .lock()
        .map_err(|_| "Dispositivo virtuale occupato.".to_string())
}

fn emit_mouse(events: &[InputEvent]) -> bool {
    if events.is_empty() {
        return true;
    }
    let Ok(mut device) = mouse() else {
        return false;
    };
    device.emit(events).is_ok()
}

fn emit_keyboard(events: &[InputEvent]) -> bool {
    if events.is_empty() {
        return true;
    }
    let Ok(mut device) = keyboard() else {
        return false;
    };
    device.emit(events).is_ok()
}

/// Passa al mouse virtuale eventi già filtrati presi da un mouse fisico.
pub(crate) fn emit_mouse_raw(events: &[InputEvent]) -> bool {
    emit_mouse(events)
}

/// Evento di un mouse fisico che il mouse virtuale può ricevere.
pub(crate) fn is_forwardable_mouse_event(event: &InputEvent) -> bool {
    match event.destructure() {
        EventSummary::Key(_, key, _) => mouse_button_for_code(key).is_some(),
        EventSummary::RelativeAxis(_, axis, _) => matches!(
            axis,
            RelativeAxisCode::REL_X
                | RelativeAxisCode::REL_Y
                | RelativeAxisCode::REL_WHEEL
                | RelativeAxisCode::REL_HWHEEL
                | RelativeAxisCode::REL_WHEEL_HI_RES
                | RelativeAxisCode::REL_HWHEEL_HI_RES
        ),
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// MAPPA TASTI
// ---------------------------------------------------------------------------

/// Codice evdev di un tasto a partire dal nome usato nella configurazione.
///
/// Accetta i nomi già usati su Windows ("ctrl", "enter", "pgup", "f5"),
/// lettere, numeri, segni di punteggiatura e codici grezzi "keyNNN".
pub fn key_code_for(name: &str) -> Option<KeyCode> {
    let key = name.trim().to_lowercase();
    if key.is_empty() {
        return None;
    }

    if let Some(raw) = key.strip_prefix("key") {
        if !raw.is_empty() && raw.len() <= 3 {
            if let Ok(code) = raw.parse::<u16>() {
                if code > 0 && code <= 0xFF {
                    return Some(KeyCode::new(code));
                }
            }
        }
    }

    let named = match key.as_str() {
        "ctrl" | "control" => KeyCode::KEY_LEFTCTRL,
        "rctrl" => KeyCode::KEY_RIGHTCTRL,
        "shift" => KeyCode::KEY_LEFTSHIFT,
        "rshift" => KeyCode::KEY_RIGHTSHIFT,
        "alt" => KeyCode::KEY_LEFTALT,
        "ralt" | "altgr" => KeyCode::KEY_RIGHTALT,
        "win" | "meta" | "super" => KeyCode::KEY_LEFTMETA,
        "rwin" => KeyCode::KEY_RIGHTMETA,
        "tab" => KeyCode::KEY_TAB,
        "enter" | "return" | "invio" => KeyCode::KEY_ENTER,
        "esc" | "escape" => KeyCode::KEY_ESC,
        "space" | "spazio" => KeyCode::KEY_SPACE,
        "backspace" | "back" => KeyCode::KEY_BACKSPACE,
        "delete" | "del" | "canc" => KeyCode::KEY_DELETE,
        "insert" | "ins" => KeyCode::KEY_INSERT,
        "home" => KeyCode::KEY_HOME,
        "end" => KeyCode::KEY_END,
        "pgup" | "pageup" => KeyCode::KEY_PAGEUP,
        "pgdn" | "pagedown" | "pgdown" => KeyCode::KEY_PAGEDOWN,
        "up" | "arrowup" | "su" => KeyCode::KEY_UP,
        "down" | "arrowdown" | "giu" | "giù" => KeyCode::KEY_DOWN,
        "left" | "arrowleft" | "sinistra" => KeyCode::KEY_LEFT,
        "right" | "arrowright" | "destra" => KeyCode::KEY_RIGHT,
        "caps" | "capslock" => KeyCode::KEY_CAPSLOCK,
        "numlock" => KeyCode::KEY_NUMLOCK,
        "scrolllock" => KeyCode::KEY_SCROLLLOCK,
        "printscreen" | "prtsc" | "stamp" => KeyCode::KEY_SYSRQ,
        "pause" => KeyCode::KEY_PAUSE,
        "menu" | "apps" => KeyCode::KEY_COMPOSE,
        "comma" | "virgola" => KeyCode::KEY_COMMA,
        "period" | "dot" | "punto" => KeyCode::KEY_DOT,
        "slash" | "barra" => KeyCode::KEY_SLASH,
        "semicolon" => KeyCode::KEY_SEMICOLON,
        "quote" | "apostrophe" => KeyCode::KEY_APOSTROPHE,
        "lbracket" => KeyCode::KEY_LEFTBRACE,
        "rbracket" => KeyCode::KEY_RIGHTBRACE,
        "backslash" => KeyCode::KEY_BACKSLASH,
        "minus" | "dash" | "meno" => KeyCode::KEY_MINUS,
        "equal" | "equals" | "plus" | "piu" | "più" => KeyCode::KEY_EQUAL,
        "backtick" | "grave" => KeyCode::KEY_GRAVE,
        "mute" => KeyCode::KEY_MUTE,
        "volumedown" => KeyCode::KEY_VOLUMEDOWN,
        "volumeup" => KeyCode::KEY_VOLUMEUP,
        "playpause" => KeyCode::KEY_PLAYPAUSE,
        "nextsong" | "nexttrack" => KeyCode::KEY_NEXTSONG,
        "prevsong" | "previoustrack" => KeyCode::KEY_PREVIOUSSONG,
        _ => KeyCode::new(0),
    };
    if named != KeyCode::KEY_RESERVED {
        return Some(named);
    }

    if let Some(number) = key.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()) {
        let code = match number {
            1 => Some(KeyCode::KEY_F1),
            2 => Some(KeyCode::KEY_F2),
            3 => Some(KeyCode::KEY_F3),
            4 => Some(KeyCode::KEY_F4),
            5 => Some(KeyCode::KEY_F5),
            6 => Some(KeyCode::KEY_F6),
            7 => Some(KeyCode::KEY_F7),
            8 => Some(KeyCode::KEY_F8),
            9 => Some(KeyCode::KEY_F9),
            10 => Some(KeyCode::KEY_F10),
            11 => Some(KeyCode::KEY_F11),
            12 => Some(KeyCode::KEY_F12),
            13 => Some(KeyCode::KEY_F13),
            14 => Some(KeyCode::KEY_F14),
            15 => Some(KeyCode::KEY_F15),
            16 => Some(KeyCode::KEY_F16),
            17 => Some(KeyCode::KEY_F17),
            18 => Some(KeyCode::KEY_F18),
            19 => Some(KeyCode::KEY_F19),
            20 => Some(KeyCode::KEY_F20),
            21 => Some(KeyCode::KEY_F21),
            22 => Some(KeyCode::KEY_F22),
            23 => Some(KeyCode::KEY_F23),
            24 => Some(KeyCode::KEY_F24),
            _ => None,
        };
        if code.is_some() {
            return code;
        }
    }

    let mut chars = key.chars();
    let ch = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    let code = match ch {
        'a' => KeyCode::KEY_A,
        'b' => KeyCode::KEY_B,
        'c' => KeyCode::KEY_C,
        'd' => KeyCode::KEY_D,
        'e' => KeyCode::KEY_E,
        'f' => KeyCode::KEY_F,
        'g' => KeyCode::KEY_G,
        'h' => KeyCode::KEY_H,
        'i' => KeyCode::KEY_I,
        'j' => KeyCode::KEY_J,
        'k' => KeyCode::KEY_K,
        'l' => KeyCode::KEY_L,
        'm' => KeyCode::KEY_M,
        'n' => KeyCode::KEY_N,
        'o' => KeyCode::KEY_O,
        'p' => KeyCode::KEY_P,
        'q' => KeyCode::KEY_Q,
        'r' => KeyCode::KEY_R,
        's' => KeyCode::KEY_S,
        't' => KeyCode::KEY_T,
        'u' => KeyCode::KEY_U,
        'v' => KeyCode::KEY_V,
        'w' => KeyCode::KEY_W,
        'x' => KeyCode::KEY_X,
        'y' => KeyCode::KEY_Y,
        'z' => KeyCode::KEY_Z,
        '0' => KeyCode::KEY_0,
        '1' => KeyCode::KEY_1,
        '2' => KeyCode::KEY_2,
        '3' => KeyCode::KEY_3,
        '4' => KeyCode::KEY_4,
        '5' => KeyCode::KEY_5,
        '6' => KeyCode::KEY_6,
        '7' => KeyCode::KEY_7,
        '8' => KeyCode::KEY_8,
        '9' => KeyCode::KEY_9,
        ',' => KeyCode::KEY_COMMA,
        '.' => KeyCode::KEY_DOT,
        '/' => KeyCode::KEY_SLASH,
        ';' => KeyCode::KEY_SEMICOLON,
        '\'' => KeyCode::KEY_APOSTROPHE,
        '[' => KeyCode::KEY_LEFTBRACE,
        ']' => KeyCode::KEY_RIGHTBRACE,
        '\\' => KeyCode::KEY_BACKSLASH,
        '-' => KeyCode::KEY_MINUS,
        '=' | '+' => KeyCode::KEY_EQUAL,
        '`' => KeyCode::KEY_GRAVE,
        _ => return None,
    };
    Some(code)
}

/// Nome canonico di un tasto evdev, compatibile con `key_code_for`.
pub fn key_name_from_code(code: KeyCode) -> String {
    let name = match code {
        KeyCode::KEY_LEFTCTRL => Some("ctrl"),
        KeyCode::KEY_RIGHTCTRL => Some("rctrl"),
        KeyCode::KEY_LEFTSHIFT => Some("shift"),
        KeyCode::KEY_RIGHTSHIFT => Some("rshift"),
        KeyCode::KEY_LEFTALT => Some("alt"),
        KeyCode::KEY_RIGHTALT => Some("ralt"),
        KeyCode::KEY_LEFTMETA => Some("win"),
        KeyCode::KEY_RIGHTMETA => Some("rwin"),
        KeyCode::KEY_TAB => Some("tab"),
        KeyCode::KEY_ENTER => Some("enter"),
        KeyCode::KEY_KPENTER => Some("enter"),
        KeyCode::KEY_ESC => Some("esc"),
        KeyCode::KEY_SPACE => Some("space"),
        KeyCode::KEY_BACKSPACE => Some("backspace"),
        KeyCode::KEY_DELETE => Some("delete"),
        KeyCode::KEY_INSERT => Some("insert"),
        KeyCode::KEY_HOME => Some("home"),
        KeyCode::KEY_END => Some("end"),
        KeyCode::KEY_PAGEUP => Some("pgup"),
        KeyCode::KEY_PAGEDOWN => Some("pgdn"),
        KeyCode::KEY_UP => Some("up"),
        KeyCode::KEY_DOWN => Some("down"),
        KeyCode::KEY_LEFT => Some("left"),
        KeyCode::KEY_RIGHT => Some("right"),
        KeyCode::KEY_CAPSLOCK => Some("caps"),
        KeyCode::KEY_NUMLOCK => Some("numlock"),
        KeyCode::KEY_SCROLLLOCK => Some("scrolllock"),
        KeyCode::KEY_SYSRQ => Some("printscreen"),
        KeyCode::KEY_PAUSE => Some("pause"),
        KeyCode::KEY_COMPOSE => Some("menu"),
        KeyCode::KEY_COMMA => Some("comma"),
        KeyCode::KEY_DOT => Some("period"),
        KeyCode::KEY_SLASH => Some("slash"),
        KeyCode::KEY_SEMICOLON => Some("semicolon"),
        KeyCode::KEY_APOSTROPHE => Some("quote"),
        KeyCode::KEY_LEFTBRACE => Some("lbracket"),
        KeyCode::KEY_RIGHTBRACE => Some("rbracket"),
        KeyCode::KEY_BACKSLASH => Some("backslash"),
        KeyCode::KEY_MINUS => Some("minus"),
        KeyCode::KEY_EQUAL => Some("equal"),
        KeyCode::KEY_GRAVE => Some("backtick"),
        KeyCode::KEY_MUTE => Some("mute"),
        KeyCode::KEY_VOLUMEDOWN => Some("volumedown"),
        KeyCode::KEY_VOLUMEUP => Some("volumeup"),
        KeyCode::KEY_PLAYPAUSE => Some("playpause"),
        KeyCode::KEY_NEXTSONG => Some("nextsong"),
        KeyCode::KEY_PREVIOUSSONG => Some("prevsong"),
        _ => None,
    };
    if let Some(name) = name {
        return name.to_string();
    }
    if let Some(letter) = letter_name(code) {
        return letter.to_string();
    }
    if let Some(digit) = digit_name(code) {
        return digit.to_string();
    }
    if let Some(number) = function_key_number(code) {
        return format!("f{number}");
    }
    format!("key{}", code.0)
}

fn letter_name(code: KeyCode) -> Option<char> {
    let name = match code {
        KeyCode::KEY_A => 'a',
        KeyCode::KEY_B => 'b',
        KeyCode::KEY_C => 'c',
        KeyCode::KEY_D => 'd',
        KeyCode::KEY_E => 'e',
        KeyCode::KEY_F => 'f',
        KeyCode::KEY_G => 'g',
        KeyCode::KEY_H => 'h',
        KeyCode::KEY_I => 'i',
        KeyCode::KEY_J => 'j',
        KeyCode::KEY_K => 'k',
        KeyCode::KEY_L => 'l',
        KeyCode::KEY_M => 'm',
        KeyCode::KEY_N => 'n',
        KeyCode::KEY_O => 'o',
        KeyCode::KEY_P => 'p',
        KeyCode::KEY_Q => 'q',
        KeyCode::KEY_R => 'r',
        KeyCode::KEY_S => 's',
        KeyCode::KEY_T => 't',
        KeyCode::KEY_U => 'u',
        KeyCode::KEY_V => 'v',
        KeyCode::KEY_W => 'w',
        KeyCode::KEY_X => 'x',
        KeyCode::KEY_Y => 'y',
        KeyCode::KEY_Z => 'z',
        _ => return None,
    };
    Some(name)
}

fn digit_name(code: KeyCode) -> Option<char> {
    let name = match code {
        KeyCode::KEY_0 => '0',
        KeyCode::KEY_1 => '1',
        KeyCode::KEY_2 => '2',
        KeyCode::KEY_3 => '3',
        KeyCode::KEY_4 => '4',
        KeyCode::KEY_5 => '5',
        KeyCode::KEY_6 => '6',
        KeyCode::KEY_7 => '7',
        KeyCode::KEY_8 => '8',
        KeyCode::KEY_9 => '9',
        _ => return None,
    };
    Some(name)
}

fn function_key_number(code: KeyCode) -> Option<u8> {
    let number = match code {
        KeyCode::KEY_F1 => 1,
        KeyCode::KEY_F2 => 2,
        KeyCode::KEY_F3 => 3,
        KeyCode::KEY_F4 => 4,
        KeyCode::KEY_F5 => 5,
        KeyCode::KEY_F6 => 6,
        KeyCode::KEY_F7 => 7,
        KeyCode::KEY_F8 => 8,
        KeyCode::KEY_F9 => 9,
        KeyCode::KEY_F10 => 10,
        KeyCode::KEY_F11 => 11,
        KeyCode::KEY_F12 => 12,
        KeyCode::KEY_F13 => 13,
        KeyCode::KEY_F14 => 14,
        KeyCode::KEY_F15 => 15,
        KeyCode::KEY_F16 => 16,
        KeyCode::KEY_F17 => 17,
        KeyCode::KEY_F18 => 18,
        KeyCode::KEY_F19 => 19,
        KeyCode::KEY_F20 => 20,
        KeyCode::KEY_F21 => 21,
        KeyCode::KEY_F22 => 22,
        KeyCode::KEY_F23 => 23,
        KeyCode::KEY_F24 => 24,
        _ => return None,
    };
    Some(number)
}

/// Codice evdev di F1..F12.
pub(super) fn function_code(number: u8) -> Option<u16> {
    key_code_for(&format!("f{number}")).map(|code| code.0)
}

/// Vero se il nome indica un tasto conosciuto.
pub fn is_known_key(name: &str) -> bool {
    key_code_for(name).is_some()
}

/// Una scorciatoia è valida solo se tutti i tasti sono conosciuti.
pub fn combo_is_valid(keys: &[String]) -> bool {
    !keys.is_empty() && keys.iter().all(|key| is_known_key(key))
}

/// Messaggio mostrato quando gli input inviati non sono accettati.
pub const BLOCKED_MESSAGE: &str =
    "Input non inviati: controlla i permessi su /dev/uinput e /dev/input.";
/// Messaggio mostrato quando mancano i dispositivi virtuali.
pub const UNAVAILABLE_MESSAGE: &str =
    "Input non disponibili: controlla i permessi su /dev/uinput e /dev/input.";

// ---------------------------------------------------------------------------
// INIEZIONE
// ---------------------------------------------------------------------------

fn is_modifier(code: KeyCode) -> bool {
    matches!(
        code,
        KeyCode::KEY_LEFTCTRL
            | KeyCode::KEY_RIGHTCTRL
            | KeyCode::KEY_LEFTSHIFT
            | KeyCode::KEY_RIGHTSHIFT
            | KeyCode::KEY_LEFTALT
            | KeyCode::KEY_RIGHTALT
            | KeyCode::KEY_LEFTMETA
            | KeyCode::KEY_RIGHTMETA
    )
}

/// Pressione completa di una combinazione di tasti.
pub fn send_key_combo_codes(codes: &[KeyCode]) -> bool {
    let ordered = order_keys(codes, is_modifier);
    if ordered.is_empty() {
        return false;
    }
    let downs: Vec<InputEvent> = ordered
        .iter()
        .map(|code| KeyEvent::new(*code, 1).into())
        .collect();
    let ups: Vec<InputEvent> = ordered
        .iter()
        .rev()
        .map(|code| KeyEvent::new(*code, 0).into())
        .collect();
    let down_ok = emit_keyboard(&downs);
    std::thread::sleep(std::time::Duration::from_millis(KEY_HOLD_MS));
    let up_ok = emit_keyboard(&ups);
    down_ok && up_ok
}

fn mouse_code_for_button(button: &str) -> KeyCode {
    match button {
        "right" => KeyCode::BTN_RIGHT,
        "middle" => KeyCode::BTN_MIDDLE,
        "x1" => KeyCode::BTN_SIDE,
        "x2" => KeyCode::BTN_EXTRA,
        _ => KeyCode::BTN_LEFT,
    }
}

pub(crate) fn mouse_button_for_code(code: KeyCode) -> Option<&'static str> {
    match code {
        KeyCode::BTN_LEFT => Some("left"),
        KeyCode::BTN_RIGHT => Some("right"),
        KeyCode::BTN_MIDDLE => Some("middle"),
        KeyCode::BTN_SIDE => Some("x1"),
        KeyCode::BTN_EXTRA => Some("x2"),
        _ => None,
    }
}

pub fn send_mouse_click(button: &str, action: &str) -> bool {
    let code = mouse_code_for_button(button);
    let mut sent = true;
    if action == "down" || action == "click" {
        sent &= emit_mouse(&[KeyEvent::new(code, 1).into()]);
    }
    if action == "up" || action == "click" {
        sent &= emit_mouse(&[KeyEvent::new(code, 0).into()]);
    }
    sent
}

pub fn send_mouse_wheel(delta: i32) {
    let clicks = if delta.abs() >= 120 {
        delta / 120
    } else if delta != 0 {
        delta.signum()
    } else {
        0
    };
    if clicks != 0 {
        emit_mouse(&[RelativeAxisEvent::new(RelativeAxisCode::REL_WHEEL, clicks).into()]);
    }
}

pub fn send_key_stroke(key: &str, action: &str) -> bool {
    let Some(code) = key_code_for(key) else {
        return false;
    };
    let mut sent = true;
    if action == "down" || action == "press" {
        sent &= emit_keyboard(&[KeyEvent::new(code, 1).into()]);
    }
    if action == "up" || action == "press" {
        sent &= emit_keyboard(&[KeyEvent::new(code, 0).into()]);
    }
    sent
}

/// Sposta il puntatore di (dx, dy) pixel usando il mouse virtuale.
pub fn move_cursor_relative(dx: i32, dy: i32) -> bool {
    if dx == 0 && dy == 0 {
        return true;
    }
    let mut events: Vec<InputEvent> = Vec::with_capacity(2);
    if dx != 0 {
        events.push(RelativeAxisEvent::new(RelativeAxisCode::REL_X, dx).into());
    }
    if dy != 0 {
        events.push(RelativeAxisEvent::new(RelativeAxisCode::REL_Y, dy).into());
    }
    emit_mouse(&events)
}

/// Posiziona il puntatore a coordinate schermo assolute.
///
/// Su X11 usa XWarpPointer. Su Wayland puro non esiste un protocollo portabile
/// per spostare il puntatore in coordinate assolute: la funzione ritorna false.
pub fn move_cursor(x: i32, y: i32) -> bool {
    if std::env::var_os("DISPLAY").is_none() {
        return false;
    }
    let Ok(xlib) = x11_dl::xlib::Xlib::open() else {
        return false;
    };
    unsafe {
        let display = (xlib.XOpenDisplay)(std::ptr::null());
        if display.is_null() {
            return false;
        }
        let root = (xlib.XDefaultRootWindow)(display);
        (xlib.XWarpPointer)(display, 0, root, 0, 0, 0, 0, x, y);
        (xlib.XFlush)(display);
        (xlib.XCloseDisplay)(display);
    }
    true
}

// ---------------------------------------------------------------------------
// UTILITÀ DISPOSITIVI FISICI
// ---------------------------------------------------------------------------

/// Attende che il file descriptor abbia eventi da leggere, con timeout.
/// Ritorna `Ok(true)` se c'è qualcosa da leggere, `Ok(false)` al timeout.
pub(crate) fn wait_readable(fd: RawFd, timeout_ms: i32) -> io::Result<bool> {
    let mut poll = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    let result = unsafe { libc::poll(&mut poll, 1, timeout_ms) };
    if result < 0 {
        let error = io::Error::last_os_error();
        if error.kind() == io::ErrorKind::Interrupted {
            return Ok(false);
        }
        return Err(error);
    }
    if result == 0 {
        return Ok(false);
    }
    if poll.revents & libc::POLLIN != 0 {
        Ok(true)
    } else if poll.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0 {
        Err(io::Error::new(
            io::ErrorKind::BrokenPipe,
            "dispositivo disconnesso",
        ))
    } else {
        Ok(false)
    }
}

/// Nodi evdev presenti in `/dev/input/event*`, ordinati per nome.
pub(crate) fn event_paths() -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir("/dev/input") else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("event"))
        })
        .collect();
    paths.sort();
    paths
}

/// Legge tutti gli eventi disponibili senza bloccare. Ritorna `false` se il
/// dispositivo si è disconnesso o ha dato errore.
pub(crate) fn read_available(device: &mut Device, mut on_event: impl FnMut(InputEvent)) -> bool {
    loop {
        match device.fetch_events() {
            Ok(events) => {
                let mut any = false;
                for event in events {
                    any = true;
                    on_event(event);
                }
                if !any {
                    return true;
                }
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => return true,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => return false,
        }
    }
}

/// Toglie dalla lista i thread di lettura terminati e li ricongiunge.
pub(crate) fn reap_readers(list: &mut Vec<(PathBuf, JoinHandle<()>)>) {
    let mut index = 0;
    while index < list.len() {
        if list[index].1.is_finished() {
            let (_, handle) = list.remove(index);
            let _ = handle.join();
        } else {
            index += 1;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DeviceClass {
    Mouse,
    Keyboard,
    Other,
}

/// Classifica un nodo evdev in mouse, tastiera o altro.
pub(crate) fn classify_device(device: &Device) -> DeviceClass {
    let name = device.name().unwrap_or("").to_lowercase();
    if name.starts_with("mouse control center") {
        return DeviceClass::Other;
    }
    let Some(keys) = device.supported_keys() else {
        return DeviceClass::Other;
    };
    let has_key = |key: KeyCode| keys.contains(key);
    let relative = device.supported_relative_axes();
    let has_rel = |axis: RelativeAxisCode| relative.is_some_and(|axes| axes.contains(axis));

    let is_touchpad =
        has_key(KeyCode::BTN_TOOL_FINGER) || name.contains("touchpad") || name.contains("trackpad");
    let has_keyboard_keys = has_key(KeyCode::KEY_A) && has_key(KeyCode::KEY_Z);
    let is_mouse = has_key(KeyCode::BTN_LEFT)
        && has_rel(RelativeAxisCode::REL_X)
        && has_rel(RelativeAxisCode::REL_Y)
        && !is_touchpad
        && !has_keyboard_keys;
    if is_mouse {
        return DeviceClass::Mouse;
    }
    if has_keyboard_keys && has_key(KeyCode::KEY_ENTER) && !has_key(KeyCode::BTN_LEFT) {
        return DeviceClass::Keyboard;
    }
    DeviceClass::Other
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::function_key_code;

    #[test]
    fn key_names_roundtrip_for_mapping_and_macros() {
        let names = [
            "ctrl",
            "shift",
            "alt",
            "win",
            "tab",
            "enter",
            "esc",
            "space",
            "backspace",
            "delete",
            "insert",
            "home",
            "end",
            "pgup",
            "pgdn",
            "up",
            "down",
            "left",
            "right",
            "caps",
            "numlock",
            "scrolllock",
            "printscreen",
            "pause",
            "menu",
            "comma",
            "period",
            "slash",
            "semicolon",
            "quote",
            "lbracket",
            "rbracket",
            "backslash",
            "minus",
            "equal",
            "backtick",
            "a",
            "z",
            "0",
            "9",
            "f1",
            "f12",
            "f24",
            "mute",
            "volumeup",
            "playpause",
        ];
        for name in names {
            let code = key_code_for(name).unwrap_or_else(|| panic!("{name} deve esistere"));
            let back = key_name_from_code(code);
            assert_eq!(
                key_code_for(&back),
                Some(code),
                "{name} -> {code:?} -> {back}"
            );
        }
    }

    #[test]
    fn function_hotkeys_map_to_linux_codes() {
        assert_eq!(function_key_code("F6"), Some(KeyCode::KEY_F6.0));
        assert_eq!(function_key_code("f10"), Some(KeyCode::KEY_F10.0));
        assert_eq!(function_key_code("F13"), None);
        assert_eq!(function_key_code("x"), None);
    }

    #[test]
    fn combo_puts_modifiers_first_without_duplicates() {
        let ordered = order_keys(
            &[
                key_code_for("c").unwrap(),
                key_code_for("ctrl").unwrap(),
                key_code_for("ctrl").unwrap(),
            ],
            is_modifier,
        );
        assert_eq!(ordered, vec![KeyCode::KEY_LEFTCTRL, KeyCode::KEY_C]);
    }

    #[test]
    fn mouse_buttons_map_both_ways() {
        for (name, code) in [
            ("left", KeyCode::BTN_LEFT),
            ("right", KeyCode::BTN_RIGHT),
            ("middle", KeyCode::BTN_MIDDLE),
            ("x1", KeyCode::BTN_SIDE),
            ("x2", KeyCode::BTN_EXTRA),
        ] {
            assert_eq!(mouse_code_for_button(name), code);
            assert_eq!(mouse_button_for_code(code), Some(name));
        }
    }

    #[test]
    fn unknown_shortcut_is_rejected() {
        assert_eq!(key_code_for("nonunvcftasto"), None);
        assert_eq!(key_code_for(""), None);
        assert_eq!(key_code_for("key256"), None);
    }
}
