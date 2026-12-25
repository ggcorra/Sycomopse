//! Registratore macro globale su Linux (mouse + tastiera) con evdev.
//!
//! I mouse fisici sono bloccati dall'hook: il registratore riceve i loro
//! eventi dal bus interno dell'hook e legge direttamente gli altri dispositivi
//! (tastiere e mouse non bloccati). Le posizioni del mouse sono registrate
//! come spostamenti relativi, così la macro funziona su X11 e su Wayland.

use super::push_step;
#[cfg(test)]
use crate::events::AppEvent;
use crate::events::AppSender;
use crate::hook::subscribe_mouse_tap;
use crate::input::{self, DeviceClass};
use evdev::{Device, EventSummary, InputEvent, KeyCode, RelativeAxisCode, SynchronizationCode};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const SCAN_INTERVAL: Duration = Duration::from_millis(300);
const MOVE_INTERVAL: Duration = Duration::from_millis(20);

struct State {
    events: Arc<Mutex<Vec<Value>>>,
    last: Mutex<Instant>,
    last_move: Mutex<Instant>,
    record_moves: Arc<AtomicBool>,
    tx: AppSender,
}

pub struct RecorderHandle {
    stop: Arc<AtomicBool>,
    events: Arc<Mutex<Vec<Value>>>,
    record_moves: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl RecorderHandle {
    fn finish(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }

    pub fn stop(mut self) -> Vec<Value> {
        self.finish();
        let mut steps = self
            .events
            .lock()
            .map(|events| events.clone())
            .unwrap_or_default();
        close_open_actions(&mut steps);
        steps
    }

    /// Applica subito la scelta "Registra spostamenti" anche a registrazione
    /// già avviata.
    pub fn set_record_moves(&self, enabled: bool) {
        self.record_moves.store(enabled, Ordering::SeqCst);
    }
}

impl Drop for RecorderHandle {
    fn drop(&mut self) {
        self.finish();
    }
}

pub fn start_recorder(tx: AppSender, record_moves: bool) -> RecorderHandle {
    let events = Arc::new(Mutex::new(Vec::new()));
    let stop = Arc::new(AtomicBool::new(false));
    let record_moves = Arc::new(AtomicBool::new(record_moves));
    let tap = subscribe_mouse_tap();
    let state = Arc::new(State {
        events: events.clone(),
        last: Mutex::new(Instant::now()),
        last_move: Mutex::new(Instant::now()),
        record_moves: record_moves.clone(),
        tx,
    });
    let worker_stop = stop.clone();
    let thread = std::thread::Builder::new()
        .name("macro-recorder".into())
        .spawn(move || recorder_main(state, tap, worker_stop))
        .ok();
    RecorderHandle {
        stop,
        events,
        record_moves,
        thread,
    }
}

fn record_action(state: &State, action: Value) {
    push_step(&state.events, &state.last, &state.tx, action);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ReaderKind {
    Mouse,
    Keyboard,
}

#[derive(Default)]
struct MouseFrame {
    dx: i32,
    dy: i32,
}

fn recorder_main(state: Arc<State>, tap: Receiver<InputEvent>, stop: Arc<AtomicBool>) {
    let mut readers: Vec<(PathBuf, JoinHandle<()>)> = Vec::new();
    let mut tap_frame = MouseFrame::default();
    let mut last_scan = Instant::now()
        .checked_sub(SCAN_INTERVAL)
        .unwrap_or_else(Instant::now);

    while !stop.load(Ordering::SeqCst) {
        match tap.recv_timeout(Duration::from_millis(20)) {
            Ok(event) => process_mouse_event(&state, event, &mut tap_frame),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {}
        }
        while let Ok(event) = tap.try_recv() {
            process_mouse_event(&state, event, &mut tap_frame);
        }
        flush_move(&state, &mut tap_frame, false);

        if last_scan.elapsed() >= SCAN_INTERVAL {
            last_scan = Instant::now();
            input::reap_readers(&mut readers);
            scan_devices(&state, &stop, &mut readers);
        }
    }

    flush_move(&state, &mut tap_frame, true);
    stop.store(true, Ordering::SeqCst);
    for (_, handle) in readers {
        let _ = handle.join();
    }
}

fn scan_devices(
    state: &Arc<State>,
    stop: &Arc<AtomicBool>,
    readers: &mut Vec<(PathBuf, JoinHandle<()>)>,
) {
    for path in input::event_paths() {
        if readers.iter().any(|(known, _)| known == &path) {
            continue;
        }
        let Ok(device) = Device::open(&path) else {
            continue;
        };
        let kind = match input::classify_device(&device) {
            DeviceClass::Mouse => ReaderKind::Mouse,
            DeviceClass::Keyboard => ReaderKind::Keyboard,
            DeviceClass::Other => continue,
        };
        if device.set_nonblocking(true).is_err() {
            continue;
        }
        let worker_state = state.clone();
        let worker_stop = stop.clone();
        if let Ok(handle) = std::thread::Builder::new()
            .name("recorder-reader".into())
            .spawn(move || reader_loop(device, kind, worker_state, worker_stop))
        {
            readers.push((path, handle));
        }
    }
}

fn reader_loop(mut device: Device, kind: ReaderKind, state: Arc<State>, stop: Arc<AtomicBool>) {
    let mut frame = MouseFrame::default();
    let mut pressed: HashSet<KeyCode> = HashSet::new();

    while !stop.load(Ordering::SeqCst) {
        match input::wait_readable(device.as_raw_fd(), 30) {
            Ok(true) => {}
            Ok(false) => {
                flush_move(&state, &mut frame, false);
                continue;
            }
            Err(_) => break,
        }
        let alive = input::read_available(&mut device, |event| match kind {
            ReaderKind::Mouse => process_mouse_event(&state, event, &mut frame),
            ReaderKind::Keyboard => process_key_event(&state, event, &mut pressed),
        });
        if !alive {
            break;
        }
        flush_move(&state, &mut frame, false);
    }
    flush_move(&state, &mut frame, true);
}

fn process_mouse_event(state: &State, event: InputEvent, frame: &mut MouseFrame) {
    match event.destructure() {
        EventSummary::Key(_, key, value) => {
            let Some(button) = input::mouse_button_for_code(key) else {
                return;
            };
            if value == 1 {
                record_action(state, json!({"type": "mouse_down", "button": button}));
            } else if value == 0 {
                record_action(state, json!({"type": "mouse_up", "button": button}));
            }
        }
        EventSummary::RelativeAxis(_, axis, value) => match axis {
            RelativeAxisCode::REL_X => frame.dx = frame.dx.saturating_add(value),
            RelativeAxisCode::REL_Y => frame.dy = frame.dy.saturating_add(value),
            RelativeAxisCode::REL_WHEEL if value != 0 => {
                record_action(
                    state,
                    json!({
                        "type": "mouse_wheel",
                        "delta": value.saturating_mul(120)
                    }),
                );
            }
            _ => {}
        },
        EventSummary::Synchronization(_, code, _) if code == SynchronizationCode::SYN_REPORT => {
            flush_move(state, frame, false);
        }
        _ => {}
    }
}

/// Registra lo spostamento accumulato. Senza `force` rispetta `MOVE_INTERVAL`,
/// lasciando il delta in `frame` per il controllo successivo: così l'ultimo
/// piccolo movimento non va perso.
fn flush_move(state: &State, frame: &mut MouseFrame, force: bool) {
    if frame.dx == 0 && frame.dy == 0 {
        return;
    }
    if !state.record_moves.load(Ordering::SeqCst) {
        frame.dx = 0;
        frame.dy = 0;
        return;
    }
    let now = Instant::now();
    if let Ok(mut last_move) = state.last_move.lock() {
        if !force && now.duration_since(*last_move) < MOVE_INTERVAL {
            return;
        }
        *last_move = now;
    }
    let dx = std::mem::take(&mut frame.dx);
    let dy = std::mem::take(&mut frame.dy);
    record_action(
        state,
        json!({"type": "mouse_move", "x": dx, "y": dy, "relative": true}),
    );
}

fn process_key_event(state: &State, event: InputEvent, pressed: &mut HashSet<KeyCode>) {
    let EventSummary::Key(_, key, value) = event.destructure() else {
        return;
    };
    if value == 1 {
        if pressed.insert(key) {
            record_action(
                state,
                json!({"type": "key_down", "key": input::key_name_from_code(key)}),
            );
        }
    } else if value == 0 && pressed.remove(&key) {
        record_action(
            state,
            json!({"type": "key_up", "key": input::key_name_from_code(key)}),
        );
    }
}

/// Chiude pulsanti e tasti rimasti premuti alla fine della registrazione,
/// così la macro non lascia input bloccati durante la riproduzione.
fn close_open_actions(steps: &mut Vec<Value>) {
    let mut buttons: Vec<String> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    for step in steps.iter() {
        let kind = step.get("type").and_then(Value::as_str).unwrap_or("");
        let is_mouse = match kind {
            "mouse_down" | "mouse_up" => true,
            "key_down" | "key_up" => false,
            _ => continue,
        };
        let value = if is_mouse {
            step.get("button")
                .and_then(Value::as_str)
                .unwrap_or("left")
                .to_string()
        } else {
            step.get("key")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string()
        };
        let list = if is_mouse { &mut buttons } else { &mut keys };
        if kind.ends_with("_down") {
            if !list.contains(&value) {
                list.push(value);
            }
        } else {
            list.retain(|held| held != &value);
        }
    }
    for button in buttons {
        steps.push(json!({"type": "mouse_up", "button": button, "delay": 0.01}));
    }
    for key in keys {
        if !key.is_empty() {
            steps.push(json!({"type": "key_up", "key": key, "delay": 0.01}));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_state(record_moves: bool, last_move: Instant) -> (State, Receiver<AppEvent>) {
        let (tx, rx) = std::sync::mpsc::channel();
        (
            State {
                events: Arc::new(Mutex::new(Vec::new())),
                last: Mutex::new(Instant::now()),
                last_move: Mutex::new(last_move),
                record_moves: Arc::new(AtomicBool::new(record_moves)),
                tx,
            },
            rx,
        )
    }

    #[test]
    fn recording_end_closes_open_actions() {
        let mut steps = vec![
            json!({"type": "mouse_down", "button": "left"}),
            json!({"type": "key_down", "key": "ctrl"}),
            json!({"type": "key_up", "key": "ctrl"}),
        ];
        close_open_actions(&mut steps);
        assert_eq!(steps.len(), 4);
        let last = steps.last().unwrap();
        assert_eq!(last["type"], "mouse_up");
        assert_eq!(last["button"], "left");
        assert_eq!(
            steps.iter().filter(|step| step["type"] == "key_up").count(),
            1
        );
    }

    #[test]
    fn recorded_step_uses_relative_movement_flag() {
        let (state, rx) = test_state(true, Instant::now() - MOVE_INTERVAL);
        let mut frame = MouseFrame::default();
        process_mouse_event(
            &state,
            evdev::RelativeAxisEvent::new(RelativeAxisCode::REL_X, 4).into(),
            &mut frame,
        );
        process_mouse_event(
            &state,
            evdev::SynchronizationEvent::new(SynchronizationCode::SYN_REPORT, 0).into(),
            &mut frame,
        );
        let events = state.events.lock().unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["type"], "mouse_move");
        assert_eq!(events[0]["x"], 4);
        assert_eq!(events[0]["relative"], true);
        assert!(matches!(rx.try_recv(), Ok(AppEvent::RecordedStep(_))));
    }

    #[test]
    fn pending_move_is_recorded_without_losing_final_delta() {
        let (state, _rx) = test_state(true, Instant::now());
        let mut frame = MouseFrame { dx: 3, dy: -2 };
        flush_move(&state, &mut frame, false);
        assert!(state.events.lock().unwrap().is_empty());
        assert_eq!((frame.dx, frame.dy), (3, -2));

        flush_move(&state, &mut frame, true);
        let events = state.events.lock().unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["x"], 3);
        assert_eq!(events[0]["y"], -2);
        assert_eq!(frame.dx, 0);
        assert_eq!(frame.dy, 0);
    }

    #[test]
    fn disabled_capture_discards_pending_move() {
        let (state, _rx) = test_state(false, Instant::now() - MOVE_INTERVAL);
        let mut frame = MouseFrame { dx: 10, dy: 0 };
        flush_move(&state, &mut frame, false);
        assert!(state.events.lock().unwrap().is_empty());
        assert_eq!(frame.dx, 0);
    }
}
