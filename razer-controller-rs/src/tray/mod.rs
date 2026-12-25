//! Icona nell'area di notifica: `start`, `TrayHandle::hide_window` e
//! `can_hide_window` hanno la stessa firma sui due sistemi.

#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(target_os = "linux", path = "linux.rs")]
mod platform;

pub use platform::*;

/// Termina il processo: nessun thread resta attivo.
pub fn exit_now() -> ! {
    std::process::exit(0)
}
