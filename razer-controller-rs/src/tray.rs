//! Icona nell'area di notifica di Windows (la "freccetta" della barra).
//!
//! L'icona ha un suo thread con un ciclo di messaggi: resta cliccabile anche
//! quando la finestra principale e' nascosta. Il menu offre due voci:
//! "Apri" mostra la finestra, "Chiudi" termina il processo.

use crate::events::AppSender;
use eframe::egui;

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::events::AppEvent;
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::sync::OnceLock;
    use std::time::Duration;
    use windows::core::{w, BOOL, PCWSTR};
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::GetCurrentProcessId;
    use windows::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreateIcon, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
        DestroyWindow, DispatchMessageW, EnumWindows, GetCursorPos, GetMessageW,
        GetWindowTextLengthW, GetWindowThreadProcessId, LoadIconW, PostMessageW, PostQuitMessage,
        RegisterClassW, SetForegroundWindow, ShowWindow, TrackPopupMenu, TranslateMessage, HICON,
        IDI_APPLICATION, MF_STRING, MSG, SW_HIDE, SW_RESTORE, TPM_RETURNCMD, TPM_RIGHTBUTTON,
        WM_APP, WM_COMMAND, WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP,
        WNDCLASSW,
    };

    const CALLBACK: u32 = WM_APP + 1;
    const CMD_OPEN: usize = 1;
    const CMD_QUIT: usize = 2;
    const CLASS: PCWSTR = w!("RazerViperTrayWindow");
    const TITLE: PCWSTR = w!("Razer Viper V3 Control Center");
    const TIP: &str = "Razer Viper V3 HyperSpeed Control Center";

    static STATE: OnceLock<(AppSender, egui::Context)> = OnceLock::new();
    static MY_HWND: AtomicIsize = AtomicIsize::new(0);

    struct Find {
        pid: u32,
        skip: HWND,
        found: HWND,
    }

    /// Crea l'icona e avvia il thread. `false` se Windows rifiuta l'icona:
    /// in quel caso l'app chiude la finestra in modo normale.
    pub fn start(ctx: egui::Context, tx: AppSender, icon: egui::IconData) -> bool {
        if STATE.set((tx, ctx)).is_err() {
            return false;
        }
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("tray-icon".into())
            .spawn(move || {
                let ready = unsafe { install(&icon) };
                let _ = ready_tx.send(ready);
                if !ready {
                    return;
                }
                loop {
                    let mut msg = MSG::default();
                    let result = unsafe { GetMessageW(&mut msg, None, 0, 0) };
                    if result.0 <= 0 {
                        break;
                    }
                    unsafe {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
            });
        if spawned.is_err() {
            return false;
        }
        ready_rx
            .recv_timeout(Duration::from_millis(2000))
            .unwrap_or(false)
    }

    unsafe fn install(icon: &egui::IconData) -> bool {
        let Ok(module) = GetModuleHandleW(None) else {
            return false;
        };
        let instance = HINSTANCE(module.0);
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            hIcon: Default::default(),
            hCursor: Default::default(),
            hbrBackground: Default::default(),
            lpszMenuName: PCWSTR::null(),
            lpszClassName: CLASS,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return false;
        }

        let Ok(hwnd) = CreateWindowExW(
            Default::default(),
            CLASS,
            TITLE,
            Default::default(),
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        ) else {
            return false;
        };
        MY_HWND.store(hwnd.0 as isize, Ordering::SeqCst);

        let mut data = notify_data(hwnd);
        data.hIcon = make_icon(icon)
            .or_else(|| LoadIconW(None, IDI_APPLICATION).ok())
            .unwrap_or_default();
        Shell_NotifyIconW(NIM_ADD, &data).as_bool()
    }

    fn notify_data(hwnd: HWND) -> NOTIFYICONDATAW {
        let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = hwnd;
        data.uID = 1;
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.uCallbackMessage = CALLBACK;
        let tip: Vec<u16> = TIP.encode_utf16().take(127).collect();
        data.szTip[..tip.len()].copy_from_slice(&tip);
        data
    }

    /// Icona 32 bit dal disegno dell'app: BGRA dal basso verso l'alto.
    fn make_icon(icon: &egui::IconData) -> Option<HICON> {
        let width = icon.width as i32;
        let height = icon.height as i32;
        if width <= 0 || height <= 0 {
            return None;
        }
        let expected = (width as usize) * (height as usize) * 4;
        if icon.rgba.len() < expected {
            return None;
        }

        let mut xor = vec![0u8; expected];
        for y in 0..height as usize {
            for x in 0..width as usize {
                let src = (y * width as usize + x) * 4;
                let dst = ((height as usize - 1 - y) * width as usize + x) * 4;
                let alpha = icon.rgba[src + 3] as u32;
                xor[dst] = ((icon.rgba[src + 2] as u32 * alpha) / 255) as u8;
                xor[dst + 1] = ((icon.rgba[src + 1] as u32 * alpha) / 255) as u8;
                xor[dst + 2] = ((icon.rgba[src] as u32 * alpha) / 255) as u8;
                xor[dst + 3] = alpha as u8;
            }
        }

        let mask_row = (width as usize).div_ceil(32) * 4;
        let and = vec![0u8; mask_row * height as usize];
        unsafe { CreateIcon(None, width, height, 1, 32, and.as_ptr(), xor.as_ptr()).ok() }
    }

    unsafe extern "system" fn window_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            CALLBACK => {
                match (lparam.0 as u32) & 0xFFFF {
                    WM_LBUTTONUP | WM_LBUTTONDBLCLK => show_window(),
                    WM_RBUTTONUP => popup_menu(hwnd),
                    _ => {}
                }
                LRESULT(0)
            }
            WM_COMMAND => {
                match wparam.0 & 0xFFFF {
                    CMD_OPEN => show_window(),
                    CMD_QUIT => quit(hwnd),
                    _ => {}
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    unsafe fn popup_menu(hwnd: HWND) {
        let Ok(menu) = CreatePopupMenu() else {
            return;
        };
        let _ = AppendMenuW(menu, MF_STRING, CMD_OPEN, w!("Apri"));
        let _ = AppendMenuW(menu, MF_STRING, CMD_QUIT, w!("Chiudi"));

        let mut point = POINT::default();
        let _ = GetCursorPos(&mut point);
        let _ = SetForegroundWindow(hwnd);
        let chosen = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_RETURNCMD,
            point.x,
            point.y,
            None,
            hwnd,
            None,
        );
        let _ = DestroyMenu(menu);
        // Senza questo, il menu resta aperto se si clicca fuori.
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));

        match chosen.0 as usize {
            CMD_OPEN => show_window(),
            CMD_QUIT => quit(hwnd),
            _ => {}
        }
    }

    fn show_window() {
        if let Some(hwnd) = find_main_window() {
            unsafe {
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(hwnd);
            }
        }
        if let Some((tx, ctx)) = STATE.get() {
            let _ = tx.send(AppEvent::TrayOpen);
            ctx.request_repaint();
        }
    }

    unsafe fn quit(hwnd: HWND) {
        let mut data: NOTIFYICONDATAW = std::mem::zeroed();
        data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = hwnd;
        data.uID = 1;
        let _ = Shell_NotifyIconW(NIM_DELETE, &data);
        let _ = DestroyWindow(hwnd);

        if let Some((tx, ctx)) = STATE.get() {
            let _ = tx.send(AppEvent::TrayQuit);
            ctx.request_repaint();
        }
        // Rete di sicurezza: se la GUI non risponde, il processo esce lo stesso.
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(900));
            std::process::exit(0);
        });
    }

    fn find_main_window() -> Option<HWND> {
        let mut search = Find {
            pid: unsafe { GetCurrentProcessId() },
            skip: HWND(MY_HWND.load(Ordering::SeqCst) as *mut _),
            found: HWND::default(),
        };
        unsafe {
            let _ = EnumWindows(Some(find_window), LPARAM(&mut search as *mut Find as isize));
        }
        if search.found.0.is_null() {
            None
        } else {
            Some(search.found)
        }
    }

    unsafe extern "system" fn find_window(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let search = &mut *(lparam.0 as *mut Find);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == search.pid && hwnd != search.skip && GetWindowTextLengthW(hwnd) > 0 {
            search.found = hwnd;
            return BOOL(0);
        }
        BOOL(1)
    }

    /// Nasconde la finestra principale senza chiuderla: l'app resta attiva.
    pub fn hide_window() {
        if let Some(hwnd) = find_main_window() {
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
    }

    /// Termina il processo: nessun thread resta attivo.
    pub fn exit_now() -> ! {
        std::process::exit(0)
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    pub fn start(_ctx: egui::Context, _tx: AppSender, _icon: egui::IconData) -> bool {
        false
    }

    pub fn hide_window() {}

    pub fn exit_now() -> ! {
        std::process::exit(0)
    }
}

pub use imp::{exit_now, hide_window, start};
