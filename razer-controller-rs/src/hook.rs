//! Hook globale del mouse (WH_MOUSE_LL), hotkey globali (RegisterHotKey)
//! e rimappatura dei tasti con soppressione dell'evento originale.

#[cfg(windows)]
mod imp {
    use crate::events::{AppEvent, AppSender};
    use crate::input;
    use serde_json::Value;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
    use std::sync::{Arc, Mutex, OnceLock, RwLock};
    use std::thread::sleep;
    use std::time::Duration;
    use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        RegisterHotKey, UnregisterHotKey, MOD_NOREPEAT,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetMessageW, PostThreadMessageW, SetWindowsHookExW,
        TranslateMessage, UnhookWindowsHookEx, HHOOK, MSG, MSLLHOOKSTRUCT, WH_MOUSE_LL, WM_HOTKEY,
        WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_RBUTTONDOWN,
        WM_RBUTTONUP, WM_XBUTTONDOWN, WM_XBUTTONUP,
    };

    const XBUTTON1: u32 = 0x0001;
    const LLMHF_INJECTED: u32 = 0x00000001;
    const WM_QUIT_CODE: u32 = 0x0012;

    struct State {
        mappings: Arc<RwLock<Value>>,
        tx: AppSender,
        hotkey_vks: [Option<u16>; 4],
        rapid: Mutex<HashMap<String, Arc<AtomicBool>>>,
        thread_id: AtomicU32,
        hook: AtomicIsize,
        running: AtomicBool,
    }

    static STATE: OnceLock<State> = OnceLock::new();

    pub struct HookHandle {
        started: bool,
    }

    impl HookHandle {
        pub fn is_running(&self) -> bool {
            STATE
                .get()
                .map(|s| s.running.load(Ordering::SeqCst))
                .unwrap_or(false)
        }

        pub fn stop(&mut self) {
            if let Some(state) = STATE.get() {
                state.running.store(false, Ordering::SeqCst);
                let tid = state.thread_id.load(Ordering::SeqCst);
                if tid != 0 {
                    unsafe {
                        let _ = PostThreadMessageW(tid, WM_QUIT_CODE, WPARAM(0), LPARAM(0));
                    }
                }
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
        hotkey_vks: [Option<u16>; 4],
    ) -> HookHandle {
        if STATE
            .set(State {
                mappings,
                tx,
                hotkey_vks,
                rapid: Mutex::new(HashMap::new()),
                thread_id: AtomicU32::new(0),
                hook: AtomicIsize::new(0),
                running: AtomicBool::new(true),
            })
            .is_err()
        {
            if let Some(state) = STATE.get() {
                state.running.store(true, Ordering::SeqCst);
            }
            return HookHandle { started: true };
        }

        std::thread::spawn(hook_thread);
        HookHandle { started: true }
    }

    fn hook_thread() {
        let Some(state) = STATE.get() else {
            return;
        };
        state
            .thread_id
            .store(unsafe { GetCurrentThreadId() }, Ordering::SeqCst);

        unsafe {
            match SetWindowsHookExW(WH_MOUSE_LL, Some(low_level_mouse_proc), None, 0) {
                Ok(hook) => {
                    state.hook.store(hook.0 as isize, Ordering::SeqCst);
                }
                Err(e) => {
                    eprintln!("[Hook] Impossibile installare il hook mouse: {e}");
                    state.running.store(false, Ordering::SeqCst);
                    return;
                }
            }

            for (index, vk) in state.hotkey_vks.iter().enumerate() {
                if let Some(vk) = vk {
                    let _ = RegisterHotKey(
                        None,
                        (index + 1) as i32,
                        MOD_NOREPEAT,
                        *vk as u32,
                    );
                }
            }

            let mut msg = MSG::default();
            loop {
                let result = GetMessageW(&mut msg, None, 0, 0);
                if result.0 <= 0 {
                    break;
                }
                if msg.message == WM_HOTKEY {
                    handle_hotkey(state, (msg.lParam.0 & 0xFFFF) as u32);
                    continue;
                }
                let _ = TranslateMessage(&msg);
                let _ = DispatchMessageW(&msg);
            }

            let raw = state.hook.swap(0, Ordering::SeqCst);
            if raw != 0 {
                let _ = UnhookWindowsHookEx(HHOOK(raw as *mut _));
            }
            for id in 1..=4 {
                let _ = UnregisterHotKey(None, id);
            }
        }

        state.running.store(false, Ordering::SeqCst);
    }

    fn handle_hotkey(state: &State, id: u32) {
        let event = match id {
            1 => AppEvent::ToggleAutoclicker,
            2 => AppEvent::NextProfile,
            3 => AppEvent::ToggleRecord,
            4 => AppEvent::TogglePlay,
            _ => return,
        };
        let _ = state.tx.send(event);
    }

    unsafe extern "system" fn low_level_mouse_proc(
        code: i32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let Some(state) = STATE.get() else {
            return CallNextHookEx(None, code, wparam, lparam);
        };
        if code < 0 {
            return CallNextHookEx(None, code, wparam, lparam);
        }

        let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);
        if info.flags & LLMHF_INJECTED != 0 {
            return CallNextHookEx(None, code, wparam, lparam);
        }

        let message = wparam.0 as u32;
        let mut key: Option<&str> = None;
        let mut down = false;
        let mut up = false;

        match message {
            WM_LBUTTONDOWN => {
                key = Some("button_left");
                down = true;
            }
            WM_LBUTTONUP => {
                key = Some("button_left");
                up = true;
            }
            WM_RBUTTONDOWN => {
                key = Some("button_right");
                down = true;
            }
            WM_RBUTTONUP => {
                key = Some("button_right");
                up = true;
            }
            WM_MBUTTONDOWN => {
                key = Some("button_middle");
                down = true;
            }
            WM_MBUTTONUP => {
                key = Some("button_middle");
                up = true;
            }
            WM_XBUTTONDOWN | WM_XBUTTONUP => {
                let high = (info.mouseData >> 16) & 0xFFFF;
                key = Some(if high == XBUTTON1 {
                    "button_x1"
                } else {
                    "button_x2"
                });
                down = message == WM_XBUTTONDOWN;
                up = message == WM_XBUTTONUP;
            }
            _ => {}
        }

        if let Some(key) = key {
            if handle_button_event(state, key, down, up) {
                return LRESULT(1);
            }
        }

        CallNextHookEx(None, code, wparam, lparam)
    }

    fn handle_button_event(state: &State, key: &str, down: bool, up: bool) -> bool {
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
                if down {
                    let keys: Vec<String> = mapping
                        .get("keys")
                        .and_then(Value::as_array)
                        .map(|arr| {
                            arr.iter()
                                .filter_map(Value::as_str)
                                .map(str::to_string)
                                .collect()
                        })
                        .unwrap_or_default();
                    std::thread::spawn(move || input::send_key_combination(&keys));
                }
                true
            }

            "mouse_remap" => {
                let target = mapping
                    .get("target_button")
                    .and_then(Value::as_str)
                    .unwrap_or("left")
                    .to_string();
                if down {
                    input::send_mouse_click(&target, "down");
                } else if up {
                    input::send_mouse_click(&target, "up");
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

                let flag = {
                    let mut rapid = state.rapid.lock().unwrap();
                    rapid
                        .entry(key.to_string())
                        .or_insert_with(|| Arc::new(AtomicBool::new(false)))
                        .clone()
                };

                if down {
                    if !flag.swap(true, Ordering::SeqCst) {
                        std::thread::spawn(move || {
                            while flag.load(Ordering::SeqCst) && hook_is_running() {
                                input::send_mouse_click(&target, "click");
                                sleep(Duration::from_millis(interval as u64));
                            }
                        });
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

    fn hook_is_running() -> bool {
        STATE
            .get()
            .map(|s| s.running.load(Ordering::SeqCst))
            .unwrap_or(false)
    }
}

#[cfg(not(windows))]
mod imp {
    use crate::events::AppSender;
    use serde_json::Value;
    use std::sync::{Arc, RwLock};

    pub struct HookHandle;

    impl HookHandle {
        pub fn is_running(&self) -> bool {
            false
        }

        pub fn stop(&mut self) {}
    }

    pub fn start_hook(
        _mappings: Arc<RwLock<Value>>,
        _tx: AppSender,
        _hotkey_vks: [Option<u16>; 4],
    ) -> HookHandle {
        HookHandle
    }
}

pub use imp::{start_hook, HookHandle};
