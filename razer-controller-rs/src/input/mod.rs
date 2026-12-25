//! Iniezione di mouse e tastiera e nomi dei tasti.
//!
//! I due sistemi espongono la stessa interfaccia: `send_mouse_click`,
//! `send_mouse_wheel`, `send_key_stroke`, `move_cursor`,
//! `move_cursor_relative`, `ensure_devices`, `is_known_key`,
//! `combo_is_valid` e i messaggi di errore.

#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(target_os = "linux", path = "linux.rs")]
mod platform;

pub use platform::*;

/// Durata della pressione: sotto i 20 ms alcuni giochi non la vedono.
const KEY_HOLD_MS: u64 = 35;

/// Modificatori prima, poi gli altri tasti, senza doppioni.
fn order_keys<T: Copy + PartialEq>(keys: &[T], is_modifier: fn(T) -> bool) -> Vec<T> {
    let mut ordered: Vec<T> = Vec::with_capacity(keys.len());
    for key in keys {
        if !ordered.contains(key) {
            ordered.push(*key);
        }
    }
    let mut result: Vec<T> = ordered
        .iter()
        .copied()
        .filter(|k| is_modifier(*k))
        .collect();
    result.extend(ordered.iter().copied().filter(|k| !is_modifier(*k)));
    result
}

/// Codice del tasto F1..F12 usato come scorciatoia globale ("F6").
pub fn function_key_code(name: &str) -> Option<u16> {
    let key = name.trim().to_lowercase();
    let number: u8 = key.strip_prefix('f')?.parse().ok()?;
    if (1..=12).contains(&number) {
        platform::function_code(number)
    } else {
        None
    }
}
