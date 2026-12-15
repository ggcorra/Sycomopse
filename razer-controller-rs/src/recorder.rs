//! Registratore macro globale (mouse + tastiera) con timestamp relativi.

#[cfg(windows)]
mod imp {
    use crate::events::{AppEvent, AppSender};
    use crate::input::key_name_from_vk;
    use serde_json::{json, Value};
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetMessageW, KBDLLHOOKSTRUCT, MSLLHOOKSTRUCT,
        PostThreadMessageW, SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, MSG,
        WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP,
        WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONDOWN, WM_RBUTTONUP,
        WM_SYSKEYDOWN, WM_SYSKEYUP, WM_XBUTTONDOWN, WM_XBUTTONUP,
    };

    const LLMHF_INJECTED: u32 = 0x00000001;
    const WM_QUIT_CODE: u32 = 0x0012;

    struct State {
        events: Mutex<Vec<Value>>,
        last: Mutex<Instant>,
        last_move: Mutex<Instant>,
        recording: AtomicBool,
        record_moves: AtomicBool,
        thread_id: AtomicU32,
        tx: AppSender,
    }

    static REC: OnceLock<State> = OnceLock::new();

    pub struct RecorderHandle {
        thread: Option<std::thread::JoinHandle<()>>,
    }

    impl RecorderHandle {
        pub fn stop(mut self) -> Vec<Value> {
            self.stop_inner();
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
            REC.get()
                .and_then(|state| state.events.lock().ok().map(|e| e.clone()))
                .unwrap_or_default()
        }

        fn stop_inner(&self) {
            if let Some(state) = REC.get() {
                state.recording.store(false, Ordering::SeqCst);
                let tid = state.thread_id.swap(0, Ordering::SeqCst);
                if tid != 0 {
                    unsafe {
                        let _ = PostThreadMessageW(tid, WM_QUIT_CODE, WPARAM(0), LPARAM(0));
                    }
                }
            }
        }
    }

    impl Drop for RecorderHandle {
        fn drop(&mut self) {
            self.stop_inner();
        }
    }

    pub fn start_recorder(tx: AppSender, record_moves: bool) -> RecorderHandle {
        let state = REC.get_or_init(|| State {
            events: Mutex::new(Vec::new()),
            last: Mutex::new(Instant::now()),
            last_move: Mutex::new(Instant::now()),
            recording: AtomicBool::new(false),
            record_moves: AtomicBool::new(false),
            thread_id: AtomicU32::new(0),
            tx,
        });

        if let Ok(mut events) = state.events.lock() {
            events.clear();
        }
        if let Ok(mut last) = state.last.lock() {
            *last = Instant::now();
        }
        if let Ok(mut last_move) = state.last_move.lock() {
            *last_move = Instant::now();
        }
        state.record_moves.store(record_moves, Ordering::SeqCst);
        state.recording.store(true, Ordering::SeqCst);

        let thread = std::thread::spawn(recorder_thread);

        // Attende che il thread abbia il proprio ID, così stop() può chiuderlo.
        for _ in 0..200 {
            if state.thread_id.load(Ordering::SeqCst) != 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }

        RecorderHandle {
            thread: Some(thread),
        }
    }

    fn recorder_thread() {
        let Some(state) = REC.get() else {
            return;
        };
        state
            .thread_id
            .store(unsafe { GetCurrentThreadId() }, Ordering::SeqCst);

        unsafe {
            let mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), None, 0);
            let keyboard = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), None, 0);

            let mut msg = MSG::default();
            loop {
                let result = GetMessageW(&mut msg, None, 0, 0);
                if result.0 <= 0 {
                    break;
                }
                let _ = TranslateMessage(&msg);
                let _ = DispatchMessageW(&msg);
            }

            if let Ok(hook) = mouse {
                let _ = UnhookWindowsHookEx(hook);
            }
            if let Ok(hook) = keyboard {
                let _ = UnhookWindowsHookEx(hook);
            }
        }

        state.recording.store(false, Ordering::SeqCst);
        state.thread_id.store(0, Ordering::SeqCst);
    }

    fn record_action(state: &State, mut action: Value) {
        let now = Instant::now();
        let Ok(mut last) = state.last.lock() else {
            return;
        };
        let delta = now.duration_since(*last).as_secs_f64();
        *last = now;
        drop(last);
        let delay = ((delta * 10000.0).round() / 10000.0).max(0.001);
        action["delay"] = json!(delay);

        if let Ok(mut events) = state.events.lock() {
            events.push(action.clone());
        }
        let _ = state.tx.send(AppEvent::RecordedStep(action));
    }

    unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        let Some(state) = REC.get() else {
            return CallNextHookEx(None, code, wparam, lparam);
        };
        if code < 0 || !state.recording.load(Ordering::SeqCst) {
            return CallNextHookEx(None, code, wparam, lparam);
        }

        let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);
        if info.flags & LLMHF_INJECTED != 0 {
            return CallNextHookEx(None, code, wparam, lparam);
        }

        let message = wparam.0 as u32;
        let x = info.pt.x;
        let y = info.pt.y;

        match message {
            WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONDOWN | WM_RBUTTONUP | WM_MBUTTONDOWN
            | WM_MBUTTONUP | WM_XBUTTONDOWN | WM_XBUTTONUP => {
                let button = match message {
                    WM_LBUTTONDOWN | WM_LBUTTONUP => "left",
                    WM_RBUTTONDOWN | WM_RBUTTONUP => "right",
                    WM_MBUTTONDOWN | WM_MBUTTONUP => "middle",
                    _ => {
                        let high = (info.mouseData >> 16) & 0xFFFF;
                        if high == 1 {
                            "x1"
                        } else {
                            "x2"
                        }
                    }
                };
                let pressed = matches!(message, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN);
                record_action(
                    state,
                    json!({
                        "type": if pressed { "mouse_down" } else { "mouse_up" },
                        "button": button,
                        "x": x,
                        "y": y
                    }),
                );
            }
            WM_MOUSEMOVE => {
                record_mouse_move(state, x, y);
            }
            WM_MOUSEWHEEL => {
                let delta_wheel = ((info.mouseData >> 16) as i16) as i32;
                record_action(
                    state,
                    json!({
                        "type": "mouse_wheel",
                        "delta": if delta_wheel > 0 { 120 } else { -120 },
                        "x": x,
                        "y": y
                    }),
                );
            }
            _ => {}
        }

        CallNextHookEx(None, code, wparam, lparam)
    }

    unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        let Some(state) = REC.get() else {
            return CallNextHookEx(None, code, wparam, lparam);
        };
        if code < 0 || !state.recording.load(Ordering::SeqCst) {
            return CallNextHookEx(None, code, wparam, lparam);
        }

        let message = wparam.0 as u32;
        if !matches!(
            message,
            WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP
        ) {
            return CallNextHookEx(None, code, wparam, lparam);
        }

        let info = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        let name = key_name_from_vk(info.vkCode);
        let pressed = matches!(message, WM_KEYDOWN | WM_SYSKEYDOWN);
        record_action(
            state,
            json!({
                "type": if pressed { "key_down" } else { "key_up" },
                "key": name
            }),
        );

        CallNextHookEx(None, code, wparam, lparam)
    }

    fn record_mouse_move(state: &State, x: i32, y: i32) {
        if !state.record_moves.load(Ordering::SeqCst) {
            return;
        }
        let now = Instant::now();
        if let Ok(mut last) = state.last_move.lock() {
            if now.duration_since(*last) < Duration::from_millis(20) {
                return;
            }
            *last = now;
        }
        record_action(state, json!({"type": "mouse_move", "x": x, "y": y}));
    }
}

#[cfg(not(windows))]
mod imp {
    use crate::events::AppSender;
    use serde_json::Value;

    pub struct RecorderHandle;

    impl RecorderHandle {
        pub fn stop(self) -> Vec<Value> {
            Vec::new()
        }
    }

    pub fn start_recorder(_tx: AppSender, _record_moves: bool) -> RecorderHandle {
        RecorderHandle
    }
}

pub use imp::{start_recorder, RecorderHandle};
