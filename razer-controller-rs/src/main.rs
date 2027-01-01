#![cfg_attr(all(not(debug_assertions), windows), windows_subsystem = "windows")]

mod app;
mod device;
mod engine;
mod events;
mod foto;
mod foto_cuffie;
mod hook;
mod impostazioni;
mod input;
mod keyboard;
mod openmouse;
#[cfg(test)]
mod protocol;
mod recorder;
mod settings;
#[cfg(test)]
mod shots;
mod tray;
mod ui;
mod updater;
mod views;

use eframe::egui;

fn main() -> eframe::Result<()> {
    set_app_identity();
    let settings = settings::Settings::load(settings::default_config_path());

    #[cfg_attr(windows, allow(unused_mut))]
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("mouse-control-center")
            .with_inner_size([
                ui::tokens::INITIAL_WINDOW_W,
                ui::tokens::INITIAL_WINDOW_H,
            ])
            .with_min_inner_size([ui::tokens::MIN_WINDOW_W, ui::tokens::MIN_WINDOW_H])
            .with_icon(build_icon()),
        ..Default::default()
    };
    #[cfg(target_os = "linux")]
    if tray::force_x11_requested() {
        options.event_loop_builder = Some(Box::new(
            |builder: &mut winit::event_loop::EventLoopBuilder<eframe::UserEvent>| {
                use winit::platform::x11::EventLoopBuilderExtX11;
                builder.with_x11();
            },
        ));
    }

    eframe::run_native(
        "Controllo mouse",
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, settings)))),
    )
}

/// Identità Windows: taskbar, ricerca e collegamenti riconoscono l'app.
fn set_app_identity() {
    #[cfg(windows)]
    unsafe {
        use windows::core::PCWSTR;
        use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;

        let app_id: Vec<u16> = "Mouse.ControlCenter\0".encode_utf16().collect();
        let _ = SetCurrentProcessExplicitAppUserModelID(PCWSTR(app_id.as_ptr()));
    }
}

fn set_pixel(buf: &mut [u8], width: usize, x: usize, y: usize, color: [u8; 4]) {
    let index = (y * width + x) * 4;
    if index + 3 < buf.len() {
        buf[index..index + 4].copy_from_slice(&color);
    }
}

/// Icona generata: cerchio scuro, anello verde Razer e sagoma mouse stilizzata.
pub(crate) fn build_icon() -> egui::IconData {
    let size = 64usize;
    let mut rgba = vec![0u8; size * size * 4];
    let accent = [0x00u8, 0xB8, 0xFC, 0xFF];
    let dark = [0x18u8, 0x18, 0x18, 0xFF];

    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - 31.5;
            let dy = y as f32 - 31.5;
            let distance = (dx * dx + dy * dy).sqrt();
            if distance <= 28.0 {
                set_pixel(&mut rgba, size, x, y, dark);
            }
            if (27.0..=29.0).contains(&distance) {
                set_pixel(&mut rgba, size, x, y, accent);
            }
        }
    }

    // Corpo del mouse (capsula) e rotellina.
    for y in 16..48 {
        for x in 23..41 {
            let corner = if y < 26 {
                (x as f32 - 32.0).powi(2) + (y as f32 - 26.0).powi(2) <= 81.0
            } else if y > 37 {
                (x as f32 - 32.0).powi(2) + (y as f32 - 37.0).powi(2) <= 81.0
            } else {
                true
            };
            if corner {
                set_pixel(&mut rgba, size, x, y, accent);
            }
        }
    }
    for y in 22..32 {
        for x in 30..34 {
            set_pixel(&mut rgba, size, x, y, dark);
        }
    }

    egui::IconData {
        rgba,
        width: size as u32,
        height: size as u32,
    }
}
