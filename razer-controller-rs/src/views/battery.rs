//! Pagina batteria e informazioni sul dispositivo.

use crate::app::App;
use crate::ui::controls::{number_field, switch_row};
use crate::ui::theme::{self as ui_theme, tokens, Theme};
use crate::ui::widgets::{
    caption, inspector_row, numeric_value, progress_track, section_label, small_pill, ActionButton,
};
use eframe::egui::{self, Align, Layout, RichText};

impl App {
    pub(crate) fn page_battery(&mut self, ui: &mut egui::Ui) {
        let theme = Theme::load(ui.ctx());

        let (level, raw, charging, has_data) = match self.battery {
            Some((level, raw, charging)) => (level, raw, charging, true),
            None => (0, 0, false, false),
        };
        let color = if !has_data {
            theme.text_muted
        } else if charging {
            theme.synced
        } else if level <= 20 {
            theme.error
        } else if level <= 50 {
            theme.dirty
        } else {
            theme.synced
        };

        let mut refresh = false;
        let mut notify_enabled = self.notify_enabled;
        let mut notify_threshold = self.notify_threshold;

        section_label(ui, "Stato");
        ui.add_space(tokens::GAP_ROW);
        ui.horizontal(|ui| {
            if has_data {
                numeric_value(ui, &level.to_string(), "%", 34.0);
            } else {
                ui.label(
                    RichText::new("--")
                        .font(ui_theme::font_numeric(34.0))
                        .color(theme.text_muted),
                );
            }
            ui.add_space(tokens::GAP_ROW);
            let (text, pill_color) = if charging {
                ("IN CARICA", theme.synced)
            } else if has_data {
                ("A BATTERIA", theme.text_secondary)
            } else {
                ("IN ATTESA", theme.text_muted)
            };
            small_pill(ui, &theme, text, pill_color);

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(ActionButton::secondary("Aggiorna")).clicked() {
                    refresh = true;
                }
            });
        });

        ui.add_space(tokens::GAP_ROW);
        progress_track(ui, &theme, level as f32 / 100.0, color);
        if has_data {
            caption(ui, &format!("Valore hardware {raw} su 255."));
        } else {
            caption(ui, "In attesa di lettura dal dispositivo.");
        }

        ui.add_space(tokens::GAP_ROW * 2.0);
        section_label(ui, "Avviso di batteria scarica");
        ui.add_space(tokens::GAP_ROW);
        if switch_row(
            ui,
            &theme,
            "Avvisa sotto la soglia",
            &mut notify_enabled,
        ) {
            // Il salvataggio avviene in fondo alla pagina.
        }
        if notify_enabled {
            inspector_row(ui, "Soglia", false, |ui| {
                number_field(ui, &mut notify_threshold, 5..=50, "%", 48.0);
            });
        }

        ui.add_space(tokens::GAP_ROW * 2.0);
        section_label(ui, "Informazioni");
        ui.add_space(tokens::GAP_ROW);
        let product = self.device_product.clone();
        inspector_row(ui, "Modello", false, |ui| {
            ui.label(
                RichText::new(&product)
                    .font(ui_theme::font_label())
                    .color(theme.text_primary),
            );
        });
        inspector_row(ui, "Identificativi", false, |ui| {
            caption(ui, "VID 0x1532 · PID 0x00B8");
        });
        inspector_row(ui, "Protocollo", false, |ui| {
            caption(ui, "Feature report Razer da 90 byte");
        });
        inspector_row(ui, "Valore hardware", false, |ui| {
            let text = if has_data {
                format!("{raw} / 255")
            } else {
                "--".to_string()
            };
            ui.label(
                RichText::new(text)
                    .font(ui_theme::font_numeric(tokens::SIZE_NUMERIC))
                    .color(theme.text_primary),
            );
        });
        inspector_row(ui, "Connessione", false, |ui| {
            let text = if self.device_connected {
                "Wireless 2.4 GHz"
            } else {
                "Non connesso"
            };
            ui.label(
                RichText::new(text)
                    .font(ui_theme::font_label())
                    .color(theme.text_primary),
            );
        });

        if refresh {
            self.poll_battery_hardware();
        }
        if notify_enabled != self.notify_enabled || notify_threshold != self.notify_threshold {
            self.notify_enabled = notify_enabled;
            self.notify_threshold = notify_threshold;
            self.settings.set_notifications(notify_enabled, notify_threshold);
        }
    }
}
