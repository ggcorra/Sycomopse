//! Pagina DPI e profili, con i controlli in stile macOS.

use crate::app::{App, Modal};
use crate::views::ui::{
    danger_button, group, number_field, page_header, pill, secondary_button, segmented, slider_i32,
};
use eframe::egui::{self, Align, Layout, RichText};

const PRESETS: [i32; 6] = [400, 800, 1200, 1600, 3200, 6400];

impl App {
    pub(crate) fn page_dpi(&mut self, ui: &mut egui::Ui) {
        let c = self.colors;
        let profiles = self.profiles.clone();
        let active = self.active_profile.clone();
        let mut chosen: Option<String> = None;
        let mut do_new = false;
        let mut do_delete = false;

        page_header(
            ui,
            &c,
            "🎯 DPI & Profili",
            "Regola la sensibilità ottica del sensore Focus Pro 30K del Viper V3",
        );

        group(ui, &c, Some("Profilo"), |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Profilo attivo").size(13.0));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if danger_button(ui, &c, "Elimina").clicked() {
                        do_delete = true;
                    }
                    if secondary_button(ui, &c, "Nuovo").clicked() {
                        do_new = true;
                    }
                    egui::ComboBox::from_id_salt("profile_combo")
                        .selected_text(active.clone())
                        .width(170.0)
                        .show_ui(ui, |ui| {
                            for name in &profiles {
                                if ui.selectable_label(&active == name, name).clicked() {
                                    chosen = Some(name.clone());
                                }
                            }
                        });
                    ui.add_space(6.0);
                });
            });
        });

        if do_delete {
            self.modal = Some(Modal::DeleteProfile(self.active_profile.clone()));
        }
        if do_new {
            self.modal = Some(Modal::NewProfile(String::new()));
        }
        if let Some(name) = chosen {
            if name != self.active_profile {
                self.apply_profile(&name);
            }
        }

        ui.add_space(16.0);

        let mut dpi_value = self.dpi;
        let mut slider_value = self.dpi_slider;
        let preset_index = PRESETS.iter().position(|preset| *preset == self.dpi);

        group(ui, &c, Some("Sensibilità"), |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(dpi_value.to_string())
                            .size(40.0)
                            .strong()
                            .color(c.text),
                    );
                    ui.label(RichText::new("DPI").size(11.0).color(c.text_secondary));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let mut exact = dpi_value as i64;
                    if number_field(ui, &c, &mut exact, 100..=30000, " DPI", 56.0) {
                        dpi_value = exact as i32;
                    }
                    ui.label(RichText::new("Valore esatto").size(12.0).color(c.text_secondary));
                });
            });

            ui.add_space(12.0);
            if slider_i32(ui, &c, &mut slider_value, 100..=10000, 50) {
                dpi_value = slider_value;
            }

            ui.add_space(14.0);
            let labels = PRESETS.map(|preset| preset.to_string());
            let label_refs: Vec<&str> = labels.iter().map(String::as_str).collect();
            if let Some(index) = segmented(ui, &c, &label_refs, preset_index) {
                dpi_value = PRESETS[index];
            }
        });

        if dpi_value != self.dpi {
            self.request_dpi(dpi_value);
        }

        ui.add_space(16.0);

        let hotkey = self.settings.hotkey("switch_profile", "F7");
        let status_text = self.dpi_status.clone();
        let status = if status_text.chars().count() > 80 {
            format!(
                "{}...",
                status_text.chars().take(80).collect::<String>()
            )
        } else {
            status_text
        };
        let status_ok = self.dpi_status_ok;

        group(ui, &c, Some("Stato"), |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Tasto rapido cambio profilo").size(13.0));
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new("Funziona anche in gioco e in background.")
                            .size(11.0)
                            .color(c.text_secondary),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    pill(ui, &c, &hotkey, c.accent, c.nav_active_bg);
                });
            });
            ui.add_space(10.0);
            ui.label(
                RichText::new(&status)
                    .size(11.0)
                    .color(if status_ok { c.green } else { c.red }),
            );
        });
    }
}
