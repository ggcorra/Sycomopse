//! Widget e componenti dell'app.

pub mod badge;
pub mod button;
pub mod card;
pub mod foundation;
pub mod input;
pub mod modal;
pub mod segmented;
pub mod select;
pub mod setting_row;
pub mod slider;
pub mod text;
pub mod toast;
pub mod toggle;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::icons::Icon;
    use crate::ui::theme::{self, Theme};
    use eframe::egui;

    fn run_frame(ctx: &egui::Context) -> (i32, bool) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(760.0, 620.0),
            )),
            ..Default::default()
        };
        let theme = Theme::resolved();
        let mut value = 0;
        let mut changed = true;
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                card::readout_frame(ui, |ui| {
                    ui.set_width(320.0);
                    text::h2(ui, "Sensore");
                    let mut enabled = true;
                    let _ = toggle::toggle(ui, &mut enabled);
                    setting_row::setting_row(ui, "DPI", |ui| {
                        let _ = ui.add(button::Button::secondary("Modifica"));
                    });
                    let _ = segmented::SegmentedControl::new(
                        "test_polling",
                        &[(1000, "1000 Hz"), (500, "500 Hz"), (125, "125 Hz")],
                        Some(1000),
                    )
                    .mono(true)
                    .show(ui, &theme);
                    let slider = slider::Slider::new("test_dpi", 1600, 100, 30000)
                        .step(50)
                        .fine_step(10)
                        .unit("DPI")
                        .default_value(1600)
                        .show(ui, &theme);
                    value = slider.value;
                    changed = slider.changed;
                });
                let _ = ui.add(button::Button::primary("Salva").icon(Icon::Check));
                let _ = badge::status(ui, "Attivo", badge::Tone::Success);
                let _ = badge::keycap(ui, "F7");
                let mut on = false;
                let _ = toggle::toggle_enabled(ui, &mut on, false);
            });
        });
        (value, changed)
    }

    #[test]
    fn widgets_render_in_every_state() {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        theme::apply_industrial_theme(&ctx, &Theme::resolved());
        for _ in 0..2 {
            let (value, changed) = run_frame(&ctx);
            assert_eq!(value, 1600);
            assert!(!changed);
        }
    }
}
