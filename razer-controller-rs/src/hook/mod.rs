//! Hook globale dei tasti del mouse e delle scorciatoie, con rimappatura e
//! soppressione dell'evento originale. La cattura è specifica del sistema
//! (`windows.rs`, `linux.rs`); le azioni delle mappe sono qui.

use crate::events::{AppEvent, AppSender};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::sleep;
use std::time::Duration;

#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(target_os = "linux", path = "linux.rs")]
mod platform;

#[cfg(target_os = "linux")]
pub use platform::subscribe_mouse_tap;
pub use platform::{start_hook, HookHandle};

/// Stato delle azioni rimappate, comune ai due sistemi.
struct Dispatcher {
    mappings: Arc<RwLock<Value>>,
    tx: AppSender,
    rapid: Mutex<HashMap<String, Arc<AtomicBool>>>,
    running: AtomicBool,
}

impl Dispatcher {
    fn new(mappings: Arc<RwLock<Value>>, tx: AppSender) -> Self {
        Dispatcher {
            mappings,
            tx,
            rapid: Mutex::new(HashMap::new()),
            running: AtomicBool::new(false),
        }
    }

    fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    fn set_running(&self, running: bool) {
        self.running.store(running, Ordering::SeqCst);
    }

    /// Scorciatoia globale numero `index` (0 = F6 predefinito).
    fn hotkey(&self, index: usize) {
        let event = match index {
            0 => AppEvent::ToggleAutoclicker,
            1 => AppEvent::NextProfile,
            2 => AppEvent::ToggleRecord,
            3 => AppEvent::TogglePlay,
            _ => return,
        };
        let _ = self.tx.send(event);
    }

    /// Ferma le ripetizioni continue ancora attive.
    #[cfg_attr(windows, allow(dead_code))]
    fn stop_rapid_fire(&self) {
        if let Ok(rapid) = self.rapid.lock() {
            for flag in rapid.values() {
                flag.store(false, Ordering::SeqCst);
            }
        }
    }

    /// `true` se l'evento del tasto fisico va soppresso.
    pub(super) fn handle_button_event(self: &Arc<Self>, key: &str, down: bool, up: bool) -> bool {
        let mapping = self
            .mappings
            .read()
            .ok()
            .and_then(|map| map.get(key).cloned());
        let Some(mapping) = mapping else {
            return false;
        };
        let action = mapping
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("default");

        match action {
            "default" => false,

            "key_combo" => {
                let codes = mapping
                    .get("keys")
                    .and_then(Value::as_array)
                    .map(|arr| platform::resolve_keys(arr.iter().filter_map(Value::as_str)))
                    .unwrap_or_default();
                // Senza tasti validi il click resta normale: il tasto non
                // diventa muto e l'utente vede subito che la scorciatoia è vuota.
                if codes.is_empty() {
                    return false;
                }
                // Il tasto fisico viene sempre consumato: passarlo al mouse
                // virtuale su un solo fronte lascerebbe un pulsante premuto.
                if down && !platform::queue_keys(codes) {
                    platform::report_blocked_input();
                }
                true
            }

            "mouse_remap" => {
                let target = mapping
                    .get("target_button")
                    .and_then(Value::as_str)
                    .unwrap_or("left");
                let sent = if down {
                    platform::queue_mouse(target, "down")
                } else if up {
                    platform::queue_mouse(target, "up")
                } else {
                    true
                };
                if !sent {
                    platform::report_blocked_input();
                }
                true
            }

            "rapid_fire" => {
                let target = mapping
                    .get("target_button")
                    .and_then(Value::as_str)
                    .unwrap_or("left")
                    .to_string();
                let interval = mapping
                    .get("interval_ms")
                    .and_then(Value::as_i64)
                    .unwrap_or(40)
                    .max(10);
                let Ok(mut rapid) = self.rapid.lock() else {
                    return false;
                };
                let flag = rapid
                    .entry(key.to_string())
                    .or_insert_with(|| Arc::new(AtomicBool::new(false)))
                    .clone();
                drop(rapid);

                if down {
                    if !flag.swap(true, Ordering::SeqCst) {
                        let actions = self.clone();
                        let thread_flag = flag.clone();
                        let spawned = std::thread::Builder::new().name("rapid-fire".into()).spawn(
                            move || {
                                while thread_flag.load(Ordering::SeqCst) && actions.is_running() {
                                    if !platform::queue_mouse(&target, "click") {
                                        platform::report_blocked_input();
                                        break;
                                    }
                                    sleep(Duration::from_millis(interval as u64));
                                }
                            },
                        );
                        if spawned.is_err() {
                            flag.store(false, Ordering::SeqCst);
                            platform::report_blocked_input();
                        }
                    }
                } else if up {
                    flag.store(false, Ordering::SeqCst);
                }
                true
            }

            "dpi_cycle" => {
                if down {
                    let _ = self.tx.send(AppEvent::NextProfile);
                }
                true
            }

            "macro" => {
                if down {
                    if let Some(name) = mapping.get("macro_name").and_then(Value::as_str) {
                        if !name.is_empty() {
                            let _ = self.tx.send(AppEvent::PlayMacro(name.to_string()));
                        }
                    }
                }
                true
            }

            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_state(mapping: Value) -> Arc<Dispatcher> {
        let (tx, _rx) = std::sync::mpsc::channel();
        let actions = Dispatcher::new(Arc::new(RwLock::new(mapping)), tx);
        actions.set_running(true);
        Arc::new(actions)
    }

    #[test]
    fn default_mapping_does_not_consume() {
        let state = test_state(serde_json::json!({
            "button_x1": {"type": "default"}
        }));
        assert!(!state.handle_button_event("button_x1", true, false));
        assert!(!state.handle_button_event("button_x2", true, false));
        assert!(!state.handle_button_event("button_x1", false, true));
    }

    #[test]
    fn stop_rapid_fire_clears_running_flags() {
        let state = test_state(serde_json::json!({}));
        let flag = Arc::new(AtomicBool::new(true));
        state
            .rapid
            .lock()
            .unwrap()
            .insert("button_x1".into(), flag.clone());
        state.stop_rapid_fire();
        assert!(!flag.load(Ordering::SeqCst));
    }

    #[test]
    fn empty_key_combo_passes_through_both_edges() {
        let state = test_state(serde_json::json!({
            "button_x1": {"type": "key_combo", "keys": []}
        }));
        assert!(!state.handle_button_event("button_x1", true, false));
        assert!(!state.handle_button_event("button_x1", false, true));
    }

    #[test]
    fn dpi_cycle_consumes_and_asks_next_profile() {
        let (tx, rx) = std::sync::mpsc::channel();
        let state = Arc::new(Dispatcher::new(
            Arc::new(RwLock::new(serde_json::json!({
                "button_x2": {"type": "dpi_cycle", "action": "cycle"}
            }))),
            tx,
        ));
        assert!(state.handle_button_event("button_x2", true, false));
        assert!(matches!(rx.try_recv(), Ok(AppEvent::NextProfile)));
    }
}
