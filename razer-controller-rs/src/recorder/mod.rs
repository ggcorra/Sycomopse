//! Registratore macro globale (mouse + tastiera) con timestamp relativi.

use crate::events::{AppEvent, AppSender};
use serde_json::{json, Value};
use std::sync::Mutex;
use std::time::Instant;

#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(target_os = "linux", path = "linux.rs")]
mod platform;

pub use platform::{start_recorder, RecorderHandle};

/// Aggiunge un passo con il ritardo dal precedente e avvisa la GUI.
fn push_step(events: &Mutex<Vec<Value>>, last: &Mutex<Instant>, tx: &AppSender, mut action: Value) {
    let now = Instant::now();
    let Ok(mut last) = last.lock() else {
        return;
    };
    let delta = now.duration_since(*last).as_secs_f64();
    *last = now;
    drop(last);
    let delay = ((delta * 10000.0).round() / 10000.0).max(0.001);
    action["delay"] = json!(delay);

    if let Ok(mut events) = events.lock() {
        events.push(action.clone());
    }
    let _ = tx.send(AppEvent::RecordedStep(action));
}
