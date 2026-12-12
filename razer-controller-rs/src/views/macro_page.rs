//! Pagina Autoclicker e macro in stile impostazioni macOS.

use crate::app::{App, Modal};
use crate::views::ui::{
    danger_button, decimal_field, destructive_button, divider, group, number_field, page_header,
    pill, primary_button, secondary_button, setting_row, step_detail_text, step_type_text, switch,
    switch_row,
};
use eframe::egui::{self, Align, Color32, CornerRadius, Layout, RichText, Stroke};

const AC_BUTTONS: [&str; 3] = ["Sinistro", "Destro", "Centrale"];

impl App {
    pub(crate) fn page_macro(&mut self, ui: &mut egui::Ui) {
        let c = self.colors;

        let ac_running = self.ac_running;
        let recording = self.recording;
        let playing = self.playing;
        let macro_names: Vec<String> = self.macros.keys().cloned().collect();
        let steps = self.steps.clone();

        let mut ac_interval = self.ac_interval;
        let mut ac_randomize = self.ac_randomize;
        let mut ac_jitter = self.ac_jitter;
        let mut ac_button = self.ac_button;

        let mut capture_moves = self.capture_moves;
        let mut infinite = self.infinite;
        let mut loops = self.loops;
        let mut selected_macro = self.selected_macro.clone();

        let mut config_changed = false;
        let mut toggle_ac = false;
        let mut record_clicked = false;
        let mut play_clicked = false;
        let mut save_clicked = false;
        let mut delete_clicked = false;
        let mut load_selected: Option<String> = None;
        let mut remove: Option<usize> = None;
        let mut delay_change: Option<(usize, f64)> = None;
        let mut clear = false;

        page_header(
            ui,
            &c,
            "🎬 Macro & Autoclicker",
            "Autoclicker, registrazione e riproduzione delle sequenze",
        );

        group(ui, &c, Some("Autoclicker"), |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Stato").size(13.0));
                let (text, fg, bg) = if ac_running {
                    (
                        "Attivo",
                        c.green,
                        Color32::from_rgba_unmultiplied(
                            c.green.r(),
                            c.green.g(),
                            c.green.b(),
                            44,
                        ),
                    )
                } else {
                    ("Inattivo", c.text_secondary, c.control_bg)
                };
                pill(ui, &c, text, fg, bg);

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let label = if ac_running { "Ferma" } else { "Avvia" };
                    let clicked = if ac_running {
                        danger_button(ui, &c, label).clicked()
                    } else {
                        primary_button(ui, &c, label).clicked()
                    };
                    if clicked {
                        toggle_ac = true;
                    }
                });
            });

            divider(ui);

            setting_row(ui, &c, "Intervallo", |ui| {
                if number_field(ui, &c, &mut ac_interval, 5..=5000, " ms", 64.0) {
                    config_changed = true;
                }
            });

            ui.add_space(8.0);
            if switch_row(ui, &c, "Variazione casuale", &mut ac_randomize) {
                config_changed = true;
            }

            if ac_randomize {
                ui.add_space(8.0);
                setting_row(ui, &c, "Variazione", |ui| {
                    if number_field(ui, &c, &mut ac_jitter, 0..=1000, " ms", 56.0) {
                        config_changed = true;
                    }
                });
            }

            ui.add_space(8.0);
            setting_row(ui, &c, "Pulsante", |ui| {
                egui::ComboBox::from_id_salt("ac_button")
                    .selected_text(AC_BUTTONS[ac_button.min(2)])
                    .width(150.0)
                    .show_ui(ui, |ui| {
                        for (index, name) in AC_BUTTONS.iter().enumerate() {
                            if ui.selectable_label(ac_button == index, *name).clicked() {
                                ac_button = index;
                                config_changed = true;
                            }
                        }
                    });
            });
        });

        ui.add_space(16.0);

        group(ui, &c, Some("Macro"), |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Libreria").size(13.0));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if danger_button(ui, &c, "Elimina").clicked() {
                        delete_clicked = true;
                    }
                    if secondary_button(ui, &c, "Salva").clicked() {
                        save_clicked = true;
                    }
                    egui::ComboBox::from_id_salt("macro_list")
                        .selected_text(if selected_macro.is_empty() {
                            "Nessuna"
                        } else {
                            &selected_macro
                        })
                        .width(170.0)
                        .show_ui(ui, |ui| {
                            for name in &macro_names {
                                if ui.selectable_label(&selected_macro == name, name).clicked() {
                                    load_selected = Some(name.clone());
                                    selected_macro = name.clone();
                                }
                            }
                        });
                    ui.add_space(6.0);
                });
            });

            divider(ui);

            ui.horizontal(|ui| {
                let label = if recording {
                    "Ferma registrazione"
                } else {
                    "Registra"
                };
                let clicked = if recording {
                    destructive_button(ui, &c, label).clicked()
                } else {
                    secondary_button(ui, &c, label).clicked()
                };
                if clicked {
                    record_clicked = true;
                }
                ui.add_space(12.0);
                switch(ui, &c, &mut capture_moves);
                ui.label(
                    RichText::new("Cattura movimenti")
                        .size(12.0)
                        .color(c.text_secondary),
                );
            });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let label = if playing {
                    "Ferma riproduzione"
                } else {
                    "Riproduci"
                };
                let clicked = if playing {
                    danger_button(ui, &c, label).clicked()
                } else {
                    primary_button(ui, &c, label).clicked()
                };
                if clicked {
                    play_clicked = true;
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    switch(ui, &c, &mut infinite);
                    ui.label(RichText::new("Loop infinito").size(12.0).color(c.text_secondary));
                    ui.add_space(10.0);
                    number_field(ui, &c, &mut loops, 1..=1000, "", 52.0);
                    ui.label(RichText::new("Ripeti").size(12.0).color(c.text_secondary));
                });
            });

            ui.add_space(12.0);

            egui::Frame::NONE
                .fill(c.inset_bg)
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    if steps.is_empty() {
                        ui.label(
                            RichText::new("Nessuna azione nella sequenza.")
                                .size(11.0)
                                .color(c.text_secondary),
                        );
                    } else {
                        egui::ScrollArea::vertical()
                            .max_height(180.0)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                egui::Grid::new("macro_steps")
                                    .num_columns(4)
                                    .spacing([12.0, 7.0])
                                    .show(ui, |ui| {
                                        for header in ["Azione", "Dettaglio", "Ritardo", ""] {
                                            ui.label(
                                                RichText::new(header)
                                                    .size(10.5)
                                                    .color(c.text_secondary),
                                            );
                                        }
                                        ui.end_row();

                                        for (index, step) in steps.iter().enumerate() {
                                            ui.label(
                                                RichText::new(step_type_text(step)).size(12.0),
                                            );
                                            ui.label(
                                                RichText::new(step_detail_text(step))
                                                    .size(11.0)
                                                    .color(c.text_secondary),
                                            );

                                            let mut delay = step
                                                .get("delay")
                                                .and_then(serde_json::Value::as_f64)
                                                .unwrap_or(0.05);
                                            if decimal_field(
                                                ui,
                                                &c,
                                                &mut delay,
                                                0.001..=60.0,
                                                52.0,
                                            ) {
                                                delay_change = Some((index, delay));
                                            }

                                            let remove_button = egui::Button::new(
                                                RichText::new("Rimuovi").size(11.0).color(c.red),
                                            )
                                            .fill(Color32::TRANSPARENT)
                                            .stroke(Stroke::NONE);
                                            if ui.add(remove_button).clicked() {
                                                remove = Some(index);
                                            }
                                            ui.end_row();
                                        }
                                    });
                            });
                    }
                });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{} azioni", steps.len()))
                        .size(11.0)
                        .color(c.text_secondary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if secondary_button(ui, &c, "Svuota sequenza").clicked() {
                        clear = true;
                    }
                });
            });
        });

        if ac_interval != self.ac_interval
            || ac_randomize != self.ac_randomize
            || ac_jitter != self.ac_jitter
            || ac_button != self.ac_button
            || config_changed
        {
            self.ac_interval = ac_interval.max(5);
            self.ac_randomize = ac_randomize;
            self.ac_jitter = ac_jitter.max(0);
            self.ac_button = ac_button;
            self.save_autoclicker_config();
        }

        if toggle_ac {
            self.save_autoclicker_config();
            self.toggle_autoclicker();
        }

        self.capture_moves = capture_moves;
        self.infinite = infinite;
        self.loops = loops.max(1);

        if record_clicked {
            if self.recording {
                self.stop_recording();
            } else {
                self.start_recording();
            }
        }
        if play_clicked {
            self.toggle_play();
        }
        if save_clicked {
            if self.steps.is_empty() {
                self.toast = Some((
                    "Registra o inserisci almeno un'azione prima di salvare.".into(),
                    std::time::Instant::now(),
                ));
            } else {
                self.modal = Some(Modal::SaveMacro(String::new()));
            }
        }
        if delete_clicked && !selected_macro.is_empty() {
            self.modal = Some(Modal::DeleteMacro(selected_macro.clone()));
        }
        if let Some(name) = load_selected {
            self.load_macro(&name);
        }
        if let Some((index, value)) = delay_change {
            if let Some(step) = self.steps.get_mut(index) {
                step["delay"] = serde_json::json!(value);
            }
        }
        if let Some(index) = remove {
            if index < self.steps.len() {
                self.steps.remove(index);
            }
        }
        if clear {
            self.steps.clear();
        }
    }
}
