//! Pagina della frequenza di polling, con lettura reale dal mouse.

use crate::app::App;
use crate::ui::theme::{self as ui_theme, tokens, Theme};
use crate::ui::widgets::{
    caption, numeric_value, progress_track, section_label, ActionButton, SegmentedControl,
};
use eframe::egui::{self, Align, Layout, RichText};

const RATES: [(i32, &str); 3] = [(1000, "1000 Hz"), (500, "500 Hz"), (125, "125 Hz")];

impl App {
    pub(crate) fn page_polling(&mut self, ui: &mut egui::Ui) {
        let theme = Theme::load(ui.ctx());
        let current = self.polling;
        let mut reread = false;
        let mut retry = false;

        section_label(ui, "Frequenza");
        ui.add_space(tokens::GAP_ROW * 0.5);
        caption(
            ui,
            "Numero di volte al secondo in cui il mouse invia la posizione del sensore.",
        );
        ui.add_space(tokens::GAP_ROW);

        let segmented =
            SegmentedControl::new("polling_rate", &RATES, Some(current)).show(ui, &theme);
        if segmented.changed {
            if let Some(rate) = segmented.selected {
                self.change_polling(rate);
            }
        }

        ui.add_space(tokens::GAP_ROW);
        caption(
            ui,
            "Solo 125, 500 e 1000 Hz: il Viper V3 HyperSpeed non supporta 250 Hz.",
        );

        ui.add_space(tokens::GAP_ROW * 2.0);
        section_label(ui, "Lettura dal mouse");
        ui.add_space(tokens::GAP_ROW);

        let rate = self.polling;
        let connected = self.device_connected;
        ui.horizontal(|ui| {
            numeric_value(ui, &rate.to_string(), "Hz", 34.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(ActionButton::secondary("Rileggi dal mouse")).clicked() {
                    reread = true;
                }
            });
        });

        ui.add_space(tokens::GAP_ROW);
        let latency = match rate {
            500 => "2 ms",
            125 => "8 ms",
            _ => "1 ms",
        };
        caption(ui, &format!("Latenza nominale {latency}."));
        ui.add_space(tokens::GAP_ROW * 0.5);
        let fraction = if rate > 0 { rate as f32 / 1000.0 } else { 0.0 };
        let bar_color = if connected {
            theme.synced
        } else {
            theme.text_muted
        };
        progress_track(ui, &theme, fraction, bar_color);

        ui.add_space(tokens::GAP_ROW);
        let status = self.polling_status.clone();
        ui.label(
            RichText::new(status)
                .font(ui_theme::font_small())
                .color(if self.polling_status_ok {
                    theme.text_secondary
                } else {
                    theme.error
                }),
        );
        ui.add_space(tokens::GAP_ROW * 0.5);
        caption(ui, "Il valore arriva dal mouse via USB e non è una stima.");

        if !connected {
            let scan = self.device_scan.clone();
            let message = self.device_message.clone();

            ui.add_space(tokens::GAP_ROW * 2.0);
            section_label(ui, "Diagnostica USB");
            ui.add_space(tokens::GAP_ROW);
            ui.label(
                RichText::new(message)
                    .font(ui_theme::font_small())
                    .color(theme.error),
            );
            for line in &scan {
                caption(ui, line);
            }
            ui.add_space(tokens::GAP_ROW);
            if ui.add(ActionButton::secondary("Riprova connessione")).clicked() {
                retry = true;
            }
        }

        if reread {
            self.read_polling();
        }
        if retry {
            self.retry_connection();
        }
    }
}
