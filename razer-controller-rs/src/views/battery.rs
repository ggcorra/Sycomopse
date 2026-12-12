//! Pagina batteria e informazioni, in stile impostazioni macOS.

use crate::views::ui::{
    group, number_field, page_header, pill, progress_bar, secondary_button, setting_row,
    switch_row,
};
use crate::app::App;
use eframe::egui::{self, Align, Color32, Layout, RichText};

fn info_row(ui: &mut egui::Ui, c: &crate::theme::Colors, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(12.0).color(c.text_secondary));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(value).size(12.0).color(c.text));
        });
    });
}

impl App {
    pub(crate) fn page_battery(&mut self, ui: &mut egui::Ui) {
        let c = self.colors;

        let (level, raw, charging, has_data) = match self.battery {
            Some((level, raw, charging)) => (level, raw, charging, true),
            None => (0, 0, false, false),
        };
        let color = if level <= 20 {
            c.red
        } else if level <= 50 {
            c.orange
        } else {
            c.green
        };

        let mut refresh = false;
        let mut notify_enabled = self.notify_enabled;
        let mut notify_threshold = self.notify_threshold;

        page_header(
            ui,
            &c,
            "🔋 Batteria & Info",
            "Stato del Razer Viper V3 HyperSpeed",
        );

        group(ui, &c, Some("Stato"), |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(if has_data {
                        format!("{level}%")
                    } else {
                        "--".to_string()
                    })
                    .size(44.0)
                    .strong()
                    .color(color),
                );
                ui.add_space(12.0);

                if charging {
                    pill(
                        ui,
                        &c,
                        "In ricarica",
                        c.green,
                        Color32::from_rgba_unmultiplied(
                            c.green.r(),
                            c.green.g(),
                            c.green.b(),
                            44,
                        ),
                    );
                } else {
                    pill(ui, &c, "A batteria", c.text_secondary, c.control_bg);
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if secondary_button(ui, &c, "Aggiorna").clicked() {
                        refresh = true;
                    }
                });
            });

            ui.add_space(12.0);
            progress_bar(ui, &c, level as f32 / 100.0, color);

            if !has_data {
                ui.add_space(8.0);
                ui.label(
                    RichText::new("In attesa di lettura dal dispositivo.")
                        .size(11.0)
                        .color(c.text_secondary),
                );
            }
        });

        ui.add_space(16.0);

        group(ui, &c, Some("Notifica di batteria scarica"), |ui| {
            switch_row(
                ui,
                &c,
                "Avvisa quando la carica scende sotto",
                &mut notify_enabled,
            );
            if notify_enabled {
                ui.add_space(8.0);
                setting_row(ui, &c, "Soglia", |ui| {
                    number_field(ui, &c, &mut notify_threshold, 5..=50, " %", 44.0);
                });
            }
        });

        ui.add_space(16.0);

        let product = self.device_product.clone();
        group(ui, &c, Some("Informazioni"), |ui| {
            info_row(ui, &c, "Modello", &product);
            ui.add_space(7.0);
            info_row(ui, &c, "Identificativi", "VID 0x1532, PID 0x00B8");
            ui.add_space(7.0);
            info_row(ui, &c, "Protocollo", "Feature report Razer da 90 byte");
            ui.add_space(7.0);
            info_row(
                ui,
                &c,
                "Valore hardware",
                &if has_data {
                    format!("{raw} / 255 ({level}%)")
                } else {
                    "In attesa".to_string()
                },
            );
            ui.add_space(7.0);
            info_row(
                ui,
                &c,
                "Connessione",
                if self.device_connected {
                    "Wireless 2.4 GHz"
                } else {
                    "Non connesso"
                },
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
