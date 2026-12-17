//! Hook d'ingresso su Linux tramite evdev.
//!
//! I mouse fisici vengono "presi" dal kernel (EVIOCGRAB): l'app legge i loro
//! eventi, sostituisce i tasti rimappati e rimanda tutto il resto a un mouse
//! virtuale uinput. Le tastiere sono lette senza bloccarle, solo per le
//! scorciatoie globali (cambio profilo, clic automatico, registra/riproduci).

use crate::events::{AppEvent, AppSender};
use crate::input::{self, DeviceClass};
use evdev::{Device, EventSummary, InputEvent, KeyCode, SynchronizationCode};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::io;
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::thread::{sleep, JoinHandle};
use std::time::{Duration, Instant};

const SCAN_INTERVAL: Duration = Duration::from_millis(250);

struct State {
    mappings: Arc<RwLock<Value>>,
    tx: AppSender,
    hotkey_codes: [Option<u16>; 4],
    rapid: Mutex<HashMap<String, Arc<AtomicBool>>>,
    running: AtomicBool,
    stop: AtomicBool,
}

pub struct HookHandle {
    state: Option<Arc<State>>,
    started: bool,
    monitor: Mutex<Option<JoinHandle<()>>>,
}

impl HookHandle {
    pub fn is_running(&self) -> bool {
        self.state
            .as_ref()
            .is_some_and(|state| state.running.load(Ordering::SeqCst))
    }

    pub fn stop(&mut self) {
        if let Some(state) = &self.state {
            state.running.store(false, Ordering::SeqCst);
            state.stop.store(true, Ordering::SeqCst);
        }
        if let Some(handle) = self.monitor.lock().ok().and_then(|mut guard| guard.take()) {
            let _ = handle.join();
        }
    }
}

impl Drop for HookHandle {
    fn drop(&mut self) {
        if self.started {
            self.stop();
        }
    }
}

pub fn start_hook(
    mappings: Arc<RwLock<Value>>,
    tx: AppSender,
    hotkey_codes: [Option<u16>; 4],
) -> HookHandle {
    if cfg!(test) {
        // I test non devono prendere il controllo dei dispositivi reali.
        let _ = (mappings, tx, hotkey_codes);
        return HookHandle {
            state: None,
            started: false,
            monitor: Mutex::new(None),
        };
    }
    *NOTIFY_TX
        .get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap_or_else(|p| p.into_inner()) = Some(tx.clone());

    let state = Arc::new(State {
        mappings,
        tx,
        hotkey_codes,
        rapid: Mutex::new(HashMap::new()),
        running: AtomicBool::new(false),
        stop: AtomicBool::new(false),
    });

    if let Err(message) = input::ensure_devices() {
        eprintln!(
            "[Hook] Rimappatura non attiva: {message}. Serve accesso a /dev/uinput (regola udev o gruppo input)."
        );
        return HookHandle {
            state: Some(state),
            started: false,
            monitor: Mutex::new(None),
        };
    }

    state.stop.store(false, Ordering::SeqCst);
    state.running.store(true, Ordering::SeqCst);
    let worker = state.clone();
    let monitor = std::thread::Builder::new()
        .name("linux-input-monitor".into())
        .spawn(move || monitor_loop(worker));
    match monitor {
        Ok(handle) => HookHandle {
            state: Some(state),
            started: true,
            monitor: Mutex::new(Some(handle)),
        },
        Err(error) => {
            eprintln!("[Hook] Thread di monitoraggio non avviato: {error}");
            state.running.store(false, Ordering::SeqCst);
            HookHandle {
                state: Some(state),
                started: false,
                monitor: Mutex::new(None),
            }
        }
    }
}

// ---------------------------------------------------------------------------
// INOLTRA INPUT
// ---------------------------------------------------------------------------

fn key_queue() -> &'static SyncSender<Vec<KeyCode>> {
    static QUEUE: OnceLock<SyncSender<Vec<KeyCode>>> = OnceLock::new();
    QUEUE.get_or_init(|| {
        let (tx, rx) = sync_channel::<Vec<KeyCode>>(64);
        std::thread::Builder::new()
            .name("key-inject".into())
            .spawn(move || {
                while let Ok(codes) = rx.recv() {
                    if !input::send_key_combo_codes(&codes) {
                        report_blocked_input();
                    }
                }
            })
            .ok();
        tx
    })
}

fn mouse_queue() -> &'static SyncSender<(String, String)> {
    static QUEUE: OnceLock<SyncSender<(String, String)>> = OnceLock::new();
    QUEUE.get_or_init(|| {
        let (tx, rx) = sync_channel::<(String, String)>(256);
        std::thread::Builder::new()
            .name("mouse-inject".into())
            .spawn(move || {
                while let Ok((button, action)) = rx.recv() {
                    if !input::send_mouse_click(&button, &action) {
                        report_blocked_input();
                    }
                }
            })
            .ok();
        tx
    })
}

fn queue_keys(codes: Vec<KeyCode>) -> bool {
    key_queue().try_send(codes).is_ok()
}

fn queue_mouse(button: &str, action: &str) -> bool {
    mouse_queue()
        .send((button.to_string(), action.to_string()))
        .is_ok()
}

static NOTIFY_TX: OnceLock<Mutex<Option<AppSender>>> = OnceLock::new();

/// Avvisa la GUI quando l'iniezione fallisce (al massimo ogni 5 secondi).
fn report_blocked_input() {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let Ok(mut last) = LAST.lock() else {
        return;
    };
    let now = Instant::now();
    if last.is_some_and(|at| now.duration_since(at) < Duration::from_secs(5)) {
        return;
    }
    *last = Some(now);
    if let Some(tx) = NOTIFY_TX
        .get()
        .and_then(|slot| slot.lock().ok().and_then(|guard| guard.clone()))
    {
        let _ = tx.send(AppEvent::InputBlocked);
    }
}

// ---------------------------------------------------------------------------
// BUS EVENTI MOUSE (per il registratore macro)
// ---------------------------------------------------------------------------

static TAPS: OnceLock<Mutex<Vec<Sender<InputEvent>>>> = OnceLock::new();

/// Il registratore si iscrive qui per ricevere i mouse fisici bloccati
/// dall'hook: un dispositivo con EVIOCGRAB non consegna eventi ad altri lettori.
pub(crate) fn subscribe_mouse_tap() -> Receiver<InputEvent> {
    let (tx, rx) = std::sync::mpsc::channel();
    let taps = TAPS.get_or_init(|| Mutex::new(Vec::new()));
    if let Ok(mut guard) = taps.lock() {
        guard.push(tx);
    }
    rx
}

fn broadcast_mouse(event: InputEvent) {
    let Some(taps) = TAPS.get() else {
        return;
    };
    if let Ok(mut guard) = taps.lock() {
        guard.retain(|tx| tx.send(event).is_ok());
    }
}

// ---------------------------------------------------------------------------
// MONITORAGGIO DISPOSITIVI
// ---------------------------------------------------------------------------

fn monitor_loop(state: Arc<State>) {
    let mut mice: Vec<(PathBuf, JoinHandle<()>)> = Vec::new();
    let mut keyboards: Vec<(PathBuf, JoinHandle<()>)> = Vec::new();
    let mut denied_logged: HashSet<PathBuf> = HashSet::new();
    let mut grab_logged: HashSet<PathBuf> = HashSet::new();
    let mut first_scan = true;

    while !state.stop.load(Ordering::SeqCst) {
        input::reap_readers(&mut mice);
        input::reap_readers(&mut keyboards);

        let mut opened_real = 0usize;
        let mut denied_real = 0usize;
        for path in input::event_paths() {
            if mice.iter().any(|(p, _)| p == &path) || keyboards.iter().any(|(p, _)| p == &path) {
                continue;
            }
            let mut device = match Device::open(&path) {
                Ok(device) => device,
                Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                    denied_real += 1;
                    if denied_logged.insert(path.clone()) {
                        eprintln!(
                            "[Hook] Permesso negato su {}: aggiungi l'utente al gruppo input o installa la regola udev.",
                            path.display()
                        );
                    }
                    continue;
                }
                Err(_) => continue,
            };
            match input::classify_device(&device) {
                DeviceClass::Mouse => {
                    opened_real += 1;
                    if device.set_nonblocking(true).is_err() {
                        continue;
                    }
                    if let Err(error) = device.grab() {
                        if grab_logged.insert(path.clone()) {
                            eprintln!("[Hook] Impossibile riservare {}: {error}", path.display());
                        }
                        continue;
                    }
                    let name = device.name().unwrap_or("sconosciuto").to_string();
                    eprintln!("[Hook] Mouse collegato: {name} ({})", path.display());
                    let worker = state.clone();
                    if let Ok(handle) = std::thread::Builder::new()
                        .name("mouse-hook".into())
                        .spawn(move || mouse_loop(device, worker))
                    {
                        mice.push((path, handle));
                    }
                }
                DeviceClass::Keyboard => {
                    opened_real += 1;
                    if device.set_nonblocking(true).is_err() {
                        continue;
                    }
                    let name = device.name().unwrap_or("sconosciuto").to_string();
                    eprintln!("[Hook] Tastiera collegata: {name} ({})", path.display());
                    let worker = state.clone();
                    if let Ok(handle) = std::thread::Builder::new()
                        .name("keyboard-hook".into())
                        .spawn(move || keyboard_loop(device, worker))
                    {
                        keyboards.push((path, handle));
                    }
                }
                DeviceClass::Other => {}
            }
        }

        if first_scan {
            first_scan = false;
            if opened_real == 0 && denied_real > 0 {
                eprintln!("[Hook] Nessun dispositivo di input leggibile: rimappatura non attiva.");
                state.running.store(false, Ordering::SeqCst);
                let _ = state.tx.send(AppEvent::InputBlocked);
                break;
            }
        }

        // Attesa breve a fette per reagire subito a stop().
        let mut waited = Duration::ZERO;
        while waited < SCAN_INTERVAL && !state.stop.load(Ordering::SeqCst) {
            sleep(Duration::from_millis(25));
            waited += Duration::from_millis(25);
        }
    }

    state.running.store(false, Ordering::SeqCst);
    for (_, handle) in mice {
        let _ = handle.join();
    }
    for (_, handle) in keyboards {
        let _ = handle.join();
    }
}

fn mouse_loop(mut device: Device, state: Arc<State>) {
    let mut frame: Vec<InputEvent> = Vec::with_capacity(16);

    while !state.stop.load(Ordering::SeqCst) {
        match input::wait_readable(device.as_raw_fd(), 30) {
            Ok(true) => {}
            Ok(false) => continue,
            Err(_) => break,
        }
        let alive = input::read_available(&mut device, |event| {
            broadcast_mouse(event);
            if !handle_mouse_event(&state, event, &mut frame) {
                // Senza mouse virtuale il mouse fisico resterebbe bloccato:
                // ferma l'hook e lascia che il kernel tolga il grab.
                report_blocked_input();
                state.running.store(false, Ordering::SeqCst);
                state.stop.store(true, Ordering::SeqCst);
            }
        });
        if !alive {
            break;
        }
    }
    // Alla disconnessione o allo stop nessun tasto rimappato deve restare
    // premuto e la ripetizione continua deve fermarsi.
    stop_rapid_fire(&state);
    release_remapped_buttons(&state);
}

fn stop_rapid_fire(state: &State) {
    if let Ok(rapid) = state.rapid.lock() {
        for flag in rapid.values() {
            flag.store(false, Ordering::SeqCst);
        }
    }
}

fn release_remapped_buttons(state: &State) {
    let targets: Vec<String> = state
        .mappings
        .read()
        .ok()
        .and_then(|map| map.as_object().cloned())
        .map(|map| {
            map.values()
                .filter(|mapping| {
                    mapping.get("type").and_then(Value::as_str) == Some("mouse_remap")
                })
                .map(|mapping| {
                    mapping
                        .get("target_button")
                        .and_then(Value::as_str)
                        .unwrap_or("left")
                        .to_string()
                })
                .collect()
        })
        .unwrap_or_default();
    for target in targets {
        let _ = queue_mouse(&target, "up");
    }
}

/// Ritorna `false` se l'invio al mouse virtuale fallisce.
fn handle_mouse_event(state: &Arc<State>, event: InputEvent, frame: &mut Vec<InputEvent>) -> bool {
    match event.destructure() {
        EventSummary::Key(_, key, value) => {
            let Some(button) = input::mouse_button_for_code(key) else {
                return true;
            };
            let down = value == 1;
            let up = value == 0;
            let consumed = if down || up {
                handle_button_event(state, button, down, up)
            } else {
                true
            };
            if !consumed && input::is_forwardable_mouse_event(&event) {
                frame.push(event);
            }
        }
        EventSummary::RelativeAxis(_, _, _) => {
            if input::is_forwardable_mouse_event(&event) {
                frame.push(event);
            }
        }
        EventSummary::Synchronization(_, code, _)
            if code == SynchronizationCode::SYN_REPORT && !frame.is_empty() =>
        {
            let sent = input::emit_mouse_raw(frame);
            frame.clear();
            return sent;
        }
        _ => {}
    }
    true
}

fn keyboard_loop(mut device: Device, state: Arc<State>) {
    while !state.stop.load(Ordering::SeqCst) {
        match input::wait_readable(device.as_raw_fd(), 30) {
            Ok(true) => {}
            Ok(false) => continue,
            Err(_) => break,
        }
        let alive = input::read_available(&mut device, |event| {
            if let EventSummary::Key(_, key, value) = event.destructure() {
                if value != 1 {
                    return;
                }
                for (index, code) in state.hotkey_codes.iter().enumerate() {
                    if *code == Some(key.0) {
                        let app_event = match index {
                            0 => AppEvent::ToggleAutoclicker,
                            1 => AppEvent::NextProfile,
                            2 => AppEvent::ToggleRecord,
                            3 => AppEvent::TogglePlay,
                            _ => continue,
                        };
                        let _ = state.tx.send(app_event);
                    }
                }
            }
        });
        if !alive {
            break;
        }
    }
}

// ---------------------------------------------------------------------------
// AZIONI DELLE MAPPE
// ---------------------------------------------------------------------------

fn handle_button_event(state: &Arc<State>, key: &str, down: bool, up: bool) -> bool {
    let mapping = state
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
            let codes: Vec<KeyCode> = mapping
                .get("keys")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .filter_map(input::key_code_for)
                        .collect()
                })
                .unwrap_or_default();
            if codes.is_empty() {
                return false;
            }
            // Il tasto fisico viene sempre consumato: passarlo al mouse
            // virtuale su un solo fronte lascerebbe un pulsante premuto.
            if down && !queue_keys(codes) {
                report_blocked_input();
            }
            true
        }

        "mouse_remap" => {
            let target = mapping
                .get("target_button")
                .and_then(Value::as_str)
                .unwrap_or("left");
            let sent = if down {
                queue_mouse(target, "down")
            } else if up {
                queue_mouse(target, "up")
            } else {
                true
            };
            if !sent {
                report_blocked_input();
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
            let Ok(mut rapid) = state.rapid.lock() else {
                return false;
            };
            let flag = rapid
                .entry(key.to_string())
                .or_insert_with(|| Arc::new(AtomicBool::new(false)))
                .clone();
            drop(rapid);

            if down {
                if !flag.swap(true, Ordering::SeqCst) {
                    let state_clone = state.clone();
                    let thread_flag = flag.clone();
                    let spawned =
                        std::thread::Builder::new()
                            .name("rapid-fire".into())
                            .spawn(move || {
                                while thread_flag.load(Ordering::SeqCst)
                                    && state_clone.running.load(Ordering::SeqCst)
                                    && !state_clone.stop.load(Ordering::SeqCst)
                                {
                                    if !queue_mouse(&target, "click") {
                                        report_blocked_input();
                                        break;
                                    }
                                    sleep(Duration::from_millis(interval as u64));
                                }
                            });
                    if spawned.is_err() {
                        flag.store(false, Ordering::SeqCst);
                        report_blocked_input();
                    }
                }
            } else if up {
                flag.store(false, Ordering::SeqCst);
            }
            true
        }

        "dpi_cycle" => {
            if down {
                let _ = state.tx.send(AppEvent::NextProfile);
            }
            true
        }

        "macro" => {
            if down {
                if let Some(name) = mapping.get("macro_name").and_then(Value::as_str) {
                    if !name.is_empty() {
                        let _ = state.tx.send(AppEvent::PlayMacro(name.to_string()));
                    }
                }
            }
            true
        }

        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_state(mapping: Value) -> Arc<State> {
        let (tx, _rx) = std::sync::mpsc::channel();
        Arc::new(State {
            mappings: Arc::new(RwLock::new(mapping)),
            tx,
            hotkey_codes: [None; 4],
            rapid: Mutex::new(HashMap::new()),
            running: AtomicBool::new(true),
            stop: AtomicBool::new(false),
        })
    }

    #[test]
    fn default_mapping_does_not_consume() {
        let state = test_state(serde_json::json!({
            "button_x1": {"type": "default"}
        }));
        assert!(!handle_button_event(&state, "button_x1", true, false));
        assert!(!handle_button_event(&state, "button_x2", true, false));
        assert!(!handle_button_event(&state, "button_x1", false, true));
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
        stop_rapid_fire(&state);
        assert!(!flag.load(Ordering::SeqCst));
    }

    #[test]
    fn empty_key_combo_passes_through_both_edges() {
        let state = test_state(serde_json::json!({
            "button_x1": {"type": "key_combo", "keys": []}
        }));
        assert!(!handle_button_event(&state, "button_x1", true, false));
        assert!(!handle_button_event(&state, "button_x1", false, true));
    }

    #[test]
    fn dpi_cycle_consumes_and_asks_next_profile() {
        let (tx, rx) = std::sync::mpsc::channel();
        let state = Arc::new(State {
            mappings: Arc::new(RwLock::new(serde_json::json!({
                "button_x2": {"type": "dpi_cycle", "action": "cycle"}
            }))),
            tx,
            hotkey_codes: [None; 4],
            rapid: Mutex::new(HashMap::new()),
            running: AtomicBool::new(true),
            stop: AtomicBool::new(false),
        });
        assert!(handle_button_event(&state, "button_x2", true, false));
        assert!(matches!(rx.try_recv(), Ok(AppEvent::NextProfile)));
    }
}
