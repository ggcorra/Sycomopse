//! Widget custom del tema industriale.
//!
//! Fase 2: lo shell usa pulsanti, LED, righe e valori numerici. Slider,
//! segmenti e indicatori di modifica arrivano nelle viste della Fase 4: fino
//! ad allora restano qui, pronti, senza generare avvisi.
#![allow(dead_code, unused_imports)]

mod action_button;
mod inspector_row;
mod precision_slider;
mod segmented;
mod status_led;

pub use action_button::{small_pill, ActionButton, ActionKind};
pub use inspector_row::{
    caption, hairline, inspector_row, inspector_row_hint, numeric_value, section_label,
};
pub use precision_slider::{PrecisionSlider, SliderResponse};
pub use segmented::{SegmentedControl, SegmentedResponse};
pub use status_led::{connection_led, dirty_marker, paint_status_led, progress_track, status_led};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::{self, Theme};
    use eframe::egui;

    fn run_frame(ctx: &egui::Context) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(760.0, 620.0),
            )),
            ..Default::default()
        };
        let theme = Theme::resolved();
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                section_label(ui, "Sensore");
                inspector_row(ui, "DPI", true, |ui| {
                    ui.label(egui::RichText::new("1600 DPI").font(theme::font_numeric(12.5)));
                });
                inspector_row_hint(ui, "Polling", "letto dal mouse", false, |ui| {
                    let _ = SegmentedControl::new(
                        "test_polling",
                        &[(1000, "1000 Hz"), (500, "500 Hz"), (125, "125 Hz")],
                        Some(1000),
                    )
                    .show(ui, &theme);
                });

                let slider = PrecisionSlider::new("test_dpi", 1600, 100, 30000)
                    .step(50)
                    .unit("DPI")
                    .dirty(true)
                    .default_value(1600)
                    .show(ui, &theme);
                assert_eq!(slider.value, 1600);
                assert!(!slider.changed);

                let syncing = PrecisionSlider::new("test_sync", 1000, 125, 1000)
                    .unit("Hz")
                    .syncing(true)
                    .show(ui, &theme);
                assert_eq!(syncing.value, 1000);

                let disabled = PrecisionSlider::new("test_off", 500, 125, 1000)
                    .unit("Hz")
                    .enabled(false)
                    .show(ui, &theme);
                assert!(!disabled.changed);

                ui.horizontal(|ui| {
                    let _ = ui.add(ActionButton::primary("Scrivi sul dispositivo"));
                    let _ = ui.add(ActionButton::secondary("Ripristina").dirty(true));
                    let _ = ui.add(ActionButton::ghost("Annulla"));
                    let _ = ui.add(ActionButton::secondary("Bloccato").enabled(false));
                    let _ = status_led(ui, theme.synced);
                    let _ = connection_led(ui, &theme, true, false);
                    let _ = dirty_marker(ui, &theme);
                    let _ = small_pill(ui, &theme, "WRITING", theme.dirty);
                });

                progress_track(ui, &theme, 0.62, theme.synced);
                numeric_value(ui, "84", "%", 12.5);
            });
        });
    }

    #[test]
    fn widgets_render_in_every_state() {
        let ctx = egui::Context::default();
        // I font devono essere registrati prima del primo frame: il tema li
        // risolve all'avvio, non durante il disegno.
        theme::install_fonts(&ctx);
        theme::apply_industrial_theme(&ctx, &Theme::resolved());
        for _ in 0..2 {
            run_frame(&ctx);
        }
    }
}
