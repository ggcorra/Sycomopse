//! Icona nell'area di notifica su Linux tramite StatusNotifierItem (DBus).
//!
//! Il menu offre due voci: "Apri" mostra la finestra, "Chiudi" termina il
//! processo. Su X11 la X nasconde la finestra nell'area di notifica; su
//! Wayland nativo la finestra non può essere nascosta e ripristinata, quindi
//! la X chiude l'app (si può forzare il backend X11 con
//! `MOUSE_CONTROL_CENTER_BACKEND=x11`).

use crate::events::{AppEvent, AppSender};
use eframe::egui;
use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::{MenuItem, StandardItem};
use ksni::{Category, Icon, Status, ToolTip, Tray};
use std::time::Duration;

const BACKEND_ENV: &str = "MOUSE_CONTROL_CENTER_BACKEND";

/// Vero se l'utente chiede il backend X11 (con DISPLAY disponibile).
pub fn force_x11_requested() -> bool {
    let requested = std::env::var(BACKEND_ENV)
        .map(|value| value.eq_ignore_ascii_case("x11"))
        .unwrap_or(false);
    let has_display = std::env::var_os("DISPLAY").is_some_and(|value| !value.is_empty());
    requested && has_display
}

/// Vero se la finestra usa il backend Wayland di winit.
pub fn uses_wayland_backend() -> bool {
    if force_x11_requested() {
        return false;
    }
    ["WAYLAND_DISPLAY", "WAYLAND_SOCKET"]
        .iter()
        .any(|name| std::env::var_os(name).is_some_and(|value| !value.is_empty()))
}

/// Su Wayland nativo winit non sa nascondere e ripristinare la finestra.
pub fn can_hide_window() -> bool {
    !uses_wayland_backend()
}

pub struct TrayHandle {
    _handle: Handle<AppTray>,
}

impl TrayHandle {
    pub fn hide_window(&self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
    }
}

/// Mostra la finestra e la porta in primo piano (su Wayland il focus dipende
/// dal compositor).
pub fn show_window(ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    ctx.request_repaint();
}

struct AppTray {
    ctx: egui::Context,
    tx: AppSender,
    icons: Vec<Icon>,
}

impl AppTray {
    fn quit(&self) {
        let _ = self.tx.send(AppEvent::TrayQuit);
        self.ctx.request_repaint();
        // Rete di sicurezza: se la GUI non risponde, il processo esce lo stesso.
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(900));
            std::process::exit(0);
        });
    }
}

impl Tray for AppTray {
    fn id(&self) -> String {
        "mouse-control-center".into()
    }

    fn title(&self) -> String {
        "Controllo mouse".into()
    }

    fn category(&self) -> Category {
        Category::ApplicationStatus
    }

    fn status(&self) -> Status {
        Status::Active
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        self.icons.clone()
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: "Controllo mouse".into(),
            description: "Rimappatura tasti e macro".into(),
            ..Default::default()
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        show_window(&self.ctx);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            StandardItem {
                label: "Apri".into(),
                activate: Box::new(|this: &mut Self| show_window(&this.ctx)),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Chiudi".into(),
                icon_name: "application-exit".into(),
                activate: Box::new(|this: &mut Self| this.quit()),
                ..Default::default()
            }
            .into(),
        ]
    }
}

/// Avvia l'icona di notifica. Ritorna `None` se il desktop non supporta
/// StatusNotifierItem (per esempio GNOME senza estensione AppIndicator).
pub fn start(ctx: egui::Context, tx: AppSender, icon: egui::IconData) -> Option<TrayHandle> {
    let tray = AppTray {
        ctx,
        tx,
        icons: tray_icons(&icon),
    };
    match tray.spawn() {
        Ok(handle) => Some(TrayHandle { _handle: handle }),
        Err(error) => {
            eprintln!(
                "[Tray] Icona di notifica non disponibile: {error}. \
                 Serve un desktop con StatusNotifierItem (KDE, XFCE, Cinnamon, MATE, LXQt, \
                 oppure GNOME con estensione AppIndicator). La X chiuderà l'app."
            );
            None
        }
    }
}

/// Converte l'icona RGBA dell'app in più misure ARGB32 (ordine di rete).
fn tray_icons(icon: &egui::IconData) -> Vec<Icon> {
    let width = icon.width;
    let height = icon.height;
    let expected = (width as usize)
        .saturating_mul(height as usize)
        .saturating_mul(4);
    if width == 0 || height == 0 || icon.rgba.len() < expected {
        return Vec::new();
    }
    let Some(base) = image::RgbaImage::from_raw(width, height, icon.rgba[..expected].to_vec())
    else {
        return Vec::new();
    };
    let max = width.min(height);
    let mut sizes: Vec<u32> = [16, 22, 24, 32, 48, 64]
        .into_iter()
        .filter(|size| *size <= max)
        .collect();
    if sizes.is_empty() {
        sizes.push(max);
    }
    sizes.sort_unstable();
    sizes.dedup();
    sizes
        .into_iter()
        .map(|size| {
            let resized = if size == width && size == height {
                base.clone()
            } else {
                image::imageops::resize(&base, size, size, image::imageops::FilterType::Lanczos3)
            };
            let mut data = resized.into_raw();
            for pixel in data.chunks_mut(4) {
                pixel.rotate_right(1); // RGBA -> ARGB
            }
            Icon {
                width: size as i32,
                height: size as i32,
                data,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_icon_is_argb_network_order() {
        let icon = egui::IconData {
            rgba: vec![10, 20, 30, 40],
            width: 1,
            height: 1,
        };
        let icons = tray_icons(&icon);
        assert_eq!(icons.len(), 1);
        assert_eq!(icons[0].width, 1);
        assert_eq!(icons[0].height, 1);
        assert_eq!(icons[0].data, vec![40, 10, 20, 30]);
    }

    #[test]
    fn invalid_icon_produces_no_pixmaps() {
        let icon = egui::IconData {
            rgba: vec![0; 4],
            width: 4,
            height: 4,
        };
        assert!(tray_icons(&icon).is_empty());
    }
}
