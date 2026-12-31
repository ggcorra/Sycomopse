//! Hook globale del mouse (WH_MOUSE_LL) e hotkey (RegisterHotKey) su Windows.

use super::Dispatcher;
use crate::events::{AppEvent, AppSender};
use crate::input;
use serde_json::Value;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, MOD_NOREPEAT};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, PostThreadMessageW, SetWindowsHookExW,
    TranslateMessage, UnhookWindowsHookEx, HHOOK, MSG, MSLLHOOKSTRUCT, WH_MOUSE_LL, WM_HOTKEY,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_RBUTTONDOWN, WM_RBUTTONUP,
    WM_XBUTTONDOWN, WM_XBUTTONUP,
};

const XBUTTON1: u32 = 0x0001;
const LLMHF_INJECTED: u32 = 0x00000001;
const WM_QUIT_CODE: u32 = 0x0012;

struct State {
    actions: Arc<Dispatcher>,
    hotkey_vks: [Option<u16>; 4],
    thread_id: AtomicU32,
    hook: AtomicIsize,
}

static STATE: OnceLock<State> = OnceLock::new();

// ---------------------------------------------------------------------
// INIEZIONE INPUT
// ---------------------------------------------------------------------
//
// SendInput non parte dal callback del hook: una chiamata lenta dentro un
// hook a basso livello blocca la coda di input e fa rimuovere il hook da
// Windows, che smette di rimappare senza avvisi. Due thread dedicati
// mettono in fila gli eventi: cosi' due click veloci non si sovrappongono e
// non perdono tasti.
fn key_queue() -> &'static SyncSender<Vec<u16>> {
    static QUEUE: OnceLock<SyncSender<Vec<u16>>> = OnceLock::new();
    QUEUE.get_or_init(|| {
        let (tx, rx) = sync_channel::<Vec<u16>>(64);
        std::thread::spawn(move || {
            while let Ok(vks) = rx.recv() {
                if !input::send_key_combo_vks(&vks) {
                    report_blocked_input();
                }
            }
        });
        tx
    })
}

fn mouse_queue() -> &'static SyncSender<(String, String)> {
    static QUEUE: OnceLock<SyncSender<(String, String)>> = OnceLock::new();
    QUEUE.get_or_init(|| {
        let (tx, rx) = sync_channel::<(String, String)>(256);
        std::thread::spawn(move || {
            while let Ok((button, action)) = rx.recv() {
                if !input::send_mouse_click(&button, &action) {
                    report_blocked_input();
                }
            }
        });
        tx
    })
}

pub(super) fn resolve_keys<'a>(names: impl Iterator<Item = &'a str>) -> Vec<u16> {
    names.filter_map(input::vk_for).collect()
}

pub(super) fn queue_keys(vks: Vec<u16>) -> bool {
    key_queue().try_send(vks).is_ok()
}

pub(super) fn queue_mouse(button: &str, action: &str) -> bool {
    mouse_queue()
        .try_send((button.to_string(), action.to_string()))
        .is_ok()
}

/// Avvisa la GUI quando Windows blocca l'iniezione, al massimo ogni 5 secondi.
pub(super) fn report_blocked_input() {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let Ok(mut last) = LAST.lock() else {
        return;
    };
    let now = Instant::now();
    if last.is_some_and(|at| now.duration_since(at) < Duration::from_secs(5)) {
        return;
    }
    *last = Some(now);
    if let Some(state) = STATE.get() {
        let _ = state.actions.tx.send(AppEvent::InputBlocked);
    }
}

pub struct HookHandle {
    started: bool,
}

impl HookHandle {
    pub fn is_running(&self) -> bool {
        STATE.get().map(|s| s.actions.is_running()).unwrap_or(false)
    }

    pub fn stop(&mut self) {
        if let Some(state) = STATE.get() {
            state.actions.set_running(false);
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
            actions: Arc::new(Dispatcher::new(mappings, tx)),
            hotkey_vks,
            thread_id: AtomicU32::new(0),
            hook: AtomicIsize::new(0),
        })
        .is_err()
    {
        if let Some(state) = STATE.get() {
            state.actions.set_running(true);
        }
        return HookHandle { started: true };
    }
    if let Some(state) = STATE.get() {
        state.actions.set_running(true);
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
                state.actions.set_running(false);
                return;
            }
        }

        for (index, vk) in state.hotkey_vks.iter().enumerate() {
            if let Some(vk) = vk {
                let _ = RegisterHotKey(None, (index + 1) as i32, MOD_NOREPEAT, *vk as u32);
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

    state.actions.set_running(false);
}

fn handle_hotkey(state: &State, id: u32) {
    if let Some(index) = id.checked_sub(1) {
        state.actions.hotkey(index as usize);
    }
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
        if state.actions.handle_button_event(key, down, up) {
            return LRESULT(1);
        }
    }

    CallNextHookEx(None, code, wparam, lparam)
}
