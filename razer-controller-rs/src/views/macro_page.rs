//! Pagina Autoclicker e macro.

use crate::app::{App, Modal};
use crate::ui::controls::{decimal_field, number_field, option_row, switch, switch_row};
use crate::ui::theme::{self as ui_theme, tokens, Theme};
use crate::ui::widgets::{
    caption, inspector_row, section_label, small_pill, ActionButton, SegmentedControl,
};
use crate::views::format::{step_detail_text, step_type_text};
use eframe::egui::{self, Align, Layout, RichText};
use serde_json::Value;

const AC_BUTTONS: [(i32, &str); 3] = [(0, "Sinistro"), (1, "Destro"), (2, "Centrale")];

impl App {
    pub(crate) fn page_macro(&mut self, ui: &mut egui::Ui) {
        let theme = Theme::load(ui.ctx());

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

        // ---------------------------------------------------------------
        // Autoclicker
        // ---------------------------------------------------------------
        section_label(ui, "Autoclicker");
        ui.add_space(tokens::GAP_ROW);
        ui.horizontal(|ui| {
            let (text, color) = if ac_running {
                ("ATTIVO", theme.synced)
            } else {
                ("INATTIVO", theme.text_muted)
            };
            small_pill(ui, &theme, text, color);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let label = if ac_running { "Ferma" } else { "Avvia" };
                if ui.add(ActionButton::primary(label)).clicked() {
                    toggle_ac = true;
                }
            });
        });

        ui.add_space(tokens::GAP_ROW);
        if inspector_row_number(ui, "Intervallo", &mut ac_interval, 5..=5000, "ms", 56.0) {
            config_changed = true;
        }

        if switch_row(
            ui,
            &theme,
            "Variazione casuale",
            &mut ac_randomize,
        ) {
            config_changed = true;
        }
        if ac_randomize
            && inspector_row_number(ui, "Variazione", &mut ac_jitter, 0..=1000, "ms", 56.0)
        {
            config_changed = true;
        }

        ui.add_space(tokens::GAP_ROW * 0.5);
        caption(ui, "Pulsante premuto dall'autoclicker");
        ui.add_space(tokens::GAP_ROW * 0.5);
        let segmented =
            SegmentedControl::new("ac_button", &AC_BUTTONS, Some(ac_button as i32)).show(ui, &theme);
        if segmented.changed {
            if let Some(value) = segmented.selected {
                ac_button = value.max(0) as usize;
                config_changed = true;
            }
        }

        // ---------------------------------------------------------------
        // Macro
        // ---------------------------------------------------------------
        ui.add_space(tokens::GAP_ROW * 2.0);
        section_label(ui, "Macro");
        ui.add_space(tokens::GAP_ROW);
        ui.horizontal(|ui| {
            if ui.add(ActionButton::secondary("Salva")).clicked() {
                save_clicked = true;
            }
            if ui
                .add(ActionButton::ghost("Elimina").enabled(!selected_macro.is_empty()))
                .clicked()
            {
                delete_clicked = true;
            }
        });

        ui.add_space(tokens::GAP_ROW * 0.5);
        if macro_names.is_empty() {
            caption(ui, "Nessuna macro registrata.");
        } else {
            for name in &macro_names {
                let selected = *name == selected_macro;
                if option_row(ui, &theme, name, selected).clicked() && !selected {
                    selected_macro = name.clone();
                    load_selected = Some(name.clone());
                }
            }
        }

        ui.add_space(tokens::GAP_ROW);
        ui.horizontal(|ui| {
            let label = if recording {
                "Ferma registrazione"
            } else {
                "Registra"
            };
            if ui.add(ActionButton::secondary(label)).clicked() {
                record_clicked = true;
            }
            ui.add_space(tokens::GAP_ROW);
            let _ = switch(ui, &theme, &mut capture_moves);
            caption(ui, "Cattura movimenti");
        });

        ui.add_space(tokens::GAP_ROW);
        ui.horizontal(|ui| {
            let label = if playing {
                "Ferma riproduzione"
            } else {
                "Riproduci"
            };
            if ui.add(ActionButton::primary(label)).clicked() {
                play_clicked = true;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let _ = switch(ui, &theme, &mut infinite);
                caption(ui, "Loop infinito");
                ui.add_space(tokens::PAD_PANEL);
                let _ = number_field(ui, &mut loops, 1..=1000, "", 52.0);
                caption(ui, "Ripeti");
            });
        });

        ui.add_space(tokens::GAP_ROW);
        if steps.is_empty() {
            caption(ui, "Nessuna azione nella sequenza.");
        } else {
            egui::ScrollArea::vertical()
                .max_height(180.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    egui::Grid::new("macro_steps")
                        .num_columns(4)
                        .spacing([tokens::GAP_ROW, 6.0])
                        .show(ui, |ui| {
                            for header in ["Azione", "Dettaglio", "Ritardo", ""] {
                                ui.label(
                                    RichText::new(header)
                                        .font(ui_theme::font_small())
                                        .color(theme.text_secondary),
                                );
                            }
                            ui.end_row();

                            for (index, step) in steps.iter().enumerate() {
                                ui.label(
                                    RichText::new(step_type_text(step))
                                        .font(ui_theme::font_small())
                                        .color(theme.text_primary),
                                );
                                ui.label(
                                    RichText::new(step_detail_text(step))
                                        .font(ui_theme::font_small())
                                        .color(theme.text_secondary),
                                );

                                let mut delay = step
                                    .get("delay")
                                    .and_then(Value::as_f64)
                                    .unwrap_or(0.05);
                                if decimal_field(ui, &mut delay, 0.001..=60.0, 52.0) {
                                    delay_change = Some((index, delay));
                                }

                                if ui.add(ActionButton::ghost("Rimuovi")).clicked() {
                                    remove = Some(index);
                                }
                                ui.end_row();
                            }
                        });
                });
        }

        ui.add_space(tokens::GAP_ROW);
        ui.horizontal(|ui| {
            caption(ui, &format!("{} azioni", steps.len()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(ActionButton::ghost("Svuota sequenza")).clicked() {
                    clear = true;
                }
            });
        });

        // ---------------------------------------------------------------
        // Effetti
        // ---------------------------------------------------------------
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

/// Riga con etichetta e campo numerico a destra. Ritorna `true` al cambio.
fn inspector_row_number(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut i64,
    range: std::ops::RangeInclusive<i64>,
    unit: &str,
    width: f32,
) -> bool {
    let mut changed = false;
    inspector_row(ui, label, false, |ui| {
        changed = number_field(ui, value, range, unit, width);
    });
    changed
}
