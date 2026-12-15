//! Pagina Macro: autoclicker e sequenze registrate.

use crate::app::{App, Modal};
use crate::ui::icons::Icon;
use crate::ui::theme::{tokens, Theme};
use crate::ui::widgets::{
    badge::{badge, Tone},
    button::{icon_button, Button, Size},
    card::card,
    input::number_input,
    segmented::SegmentedControl,
    select::Select,
    setting_row::setting_row,
    text,
    toggle::toggle,
};
use crate::views::common::{gap, section};
use crate::views::format::{step_detail_text, step_type_text};
use eframe::egui::{self, Ui};
use serde_json::Value;

const AC_BUTTONS: [(usize, &str); 3] = [(0, "Sinistro"), (1, "Destro"), (2, "Centrale")];

pub(crate) fn panel(app: &mut App, ui: &mut Ui) {
    let theme = Theme::load(ui.ctx());

    let ac_running = app.ac_running;
    let recording = app.recording;
    let playing = app.playing;
    let macro_names: Vec<String> = app.macros.keys().cloned().collect();
    let steps = app.steps.clone();

    let mut ac_interval = app.ac_interval;
    let mut ac_randomize = app.ac_randomize;
    let mut ac_jitter = app.ac_jitter;
    let mut ac_button = app.ac_button;

    let mut capture_moves = app.capture_moves;
    let mut infinite = app.infinite;
    let mut loops = app.loops;
    let mut selected_macro = app.selected_macro.clone();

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

    section(ui, "Autoclicker");
    card(ui, |ui| {
        ui.horizontal(|ui| {
            let (label, tone) = if ac_running {
                ("ATTIVO", Tone::Success)
            } else {
                ("INATTIVO", Tone::Neutral)
            };
            badge(ui, label, tone);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = if ac_running { "Ferma" } else { "Avvia" };
                if ui.add(Button::primary(label)).clicked() {
                    toggle_ac = true;
                }
            });
        });
        ui.add_space(tokens::SPACE_2);
        setting_row(ui, "Intervallo", Some("Da 5 a 5000 ms"), |ui| {
            if number_input(ui, &mut ac_interval, 5..=5000, "ms", tokens::FIELD_W_MD) {
                config_changed = true;
            }
        });
        setting_row(ui, "Variazione casuale", None, |ui| {
            if toggle(ui, &mut ac_randomize).changed() {
                config_changed = true;
            }
        });
        if ac_randomize {
            setting_row(ui, "Variazione", Some("Da 0 a 1000 ms"), |ui| {
                if number_input(ui, &mut ac_jitter, 0..=1000, "ms", tokens::FIELD_W_MD) {
                    config_changed = true;
                }
            });
        }
        ui.add_space(tokens::SPACE_2);
        text::hint(ui, "Pulsante premuto dall'autoclicker");
        ui.add_space(tokens::SPACE_2);
        let segmented = SegmentedControl::new(
            "ac_button",
            &AC_BUTTONS,
            Some(ac_button),
        )
        .show(ui, &theme);
        if segmented.changed {
            if let Some(value) = segmented.selected {
                ac_button = value;
                config_changed = true;
            }
        }
    });

    gap(ui);
    section(ui, "Macro");
    card(ui, |ui| {
        if macro_names.is_empty() {
            text::hint(ui, "Nessuna macro registrata.");
        } else {
            let options: Vec<(usize, &str)> = macro_names
                .iter()
                .enumerate()
                .map(|(index, name)| (index, name.as_str()))
                .collect();
            let active = macro_names
                .iter()
                .position(|name| name == &selected_macro)
                .unwrap_or(0);
            let select = Select::new("macro_select", &options, Some(active))
                .width(ui.available_width())
                .show(ui, &theme);
            if select.changed {
                if let Some(index) = select.selected {
                    selected_macro = macro_names[index].clone();
                    load_selected = Some(selected_macro.clone());
                }
            }
        }

        ui.add_space(tokens::SPACE_2);
        ui.horizontal(|ui| {
            if ui.add(Button::secondary("Salva")).clicked() {
                save_clicked = true;
            }
            if ui
                .add(Button::danger("Elimina").enabled(!selected_macro.is_empty()))
                .clicked()
            {
                delete_clicked = true;
            }
        });

        ui.add_space(tokens::SPACE_2);
        setting_row(ui, "Registrazione", Some("Salva i tuoi click"), |ui| {
            ui.horizontal(|ui| {
                let label = if recording { "Ferma" } else { "Registra" };
                if ui
                    .add(Button::secondary(label).size(Size::Small))
                    .clicked()
                {
                    record_clicked = true;
                }
                ui.add_space(tokens::SPACE_2);
                toggle(ui, &mut capture_moves);
            });
        });
        setting_row(ui, "Riproduzione", None, |ui| {
            let label = if playing { "Ferma" } else { "Riproduci" };
            if ui.add(Button::primary(label).size(Size::Small)).clicked() {
                play_clicked = true;
            }
        });
        setting_row(ui, "Loop infinito", None, |ui| {
            toggle(ui, &mut infinite);
        });
        setting_row(ui, "Ripetizioni", None, |ui| {
            number_input(ui, &mut loops, 1..=1000, "", tokens::FIELD_W_SM);
        });
    });

    gap(ui);
    section(ui, "Sequenza");
    card(ui, |ui| {
        if steps.is_empty() {
            text::hint(ui, "Nessuna azione nella sequenza.");
        } else {
            egui::ScrollArea::vertical()
                .max_height(tokens::STEP_LIST_H)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for (index, step) in steps.iter().enumerate() {
                        let step_type = step_type_text(step);
                        let detail = step_detail_text(step);
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                text::label(ui, &step_type);
                                text::hint(ui, &detail);
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if icon_button(ui, Icon::X, "Rimuovi azione", false).clicked()
                                    {
                                        remove = Some(index);
                                    }
                                    let mut delay_ms = (step
                                        .get("delay")
                                        .and_then(Value::as_f64)
                                        .unwrap_or(0.05)
                                        * 1000.0)
                                        .round() as i64;
                                    if number_input(
                                        ui,
                                        &mut delay_ms,
                                        1..=60000,
                                        "ms",
                                        tokens::FIELD_W_STEP,
                                    ) {
                                        delay_change =
                                            Some((index, delay_ms as f64 / 1000.0));
                                    }
                                },
                            );
                        });
                        ui.add_space(tokens::SPACE_1);
                    }
                });
        }

        ui.add_space(tokens::SPACE_2);
        ui.horizontal(|ui| {
            text::hint(ui, &format!("{} azioni", steps.len()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(Button::ghost("Svuota sequenza").size(Size::Small))
                    .clicked()
                {
                    clear = true;
                }
            });
        });
    });

    if ac_interval != app.ac_interval
        || ac_randomize != app.ac_randomize
        || ac_jitter != app.ac_jitter
        || ac_button != app.ac_button
        || config_changed
    {
        app.ac_interval = ac_interval.max(5);
        app.ac_randomize = ac_randomize;
        app.ac_jitter = ac_jitter.max(0);
        app.ac_button = ac_button;
        app.save_autoclicker_config();
    }
    if toggle_ac {
        app.save_autoclicker_config();
        app.toggle_autoclicker();
    }

    app.capture_moves = capture_moves;
    app.infinite = infinite;
    app.loops = loops.max(1);

    if record_clicked {
        if app.recording {
            app.stop_recording();
        } else {
            app.start_recording();
        }
    }
    if play_clicked {
        app.toggle_play();
    }
    if save_clicked {
        if app.steps.is_empty() {
            app.toast = Some((
                "Registra o inserisci almeno un'azione prima di salvare.".into(),
                std::time::Instant::now(),
            ));
        } else {
            app.modal = Some(Modal::SaveMacro(String::new()));
        }
    }
    if delete_clicked && !selected_macro.is_empty() {
        app.modal = Some(Modal::DeleteMacro(selected_macro.clone()));
    }
    if let Some(name) = load_selected {
        app.load_macro(&name);
    }
    if let Some((index, value)) = delay_change {
        if let Some(step) = app.steps.get_mut(index) {
            step["delay"] = serde_json::json!(value);
        }
    }
    if let Some(index) = remove {
        if index < app.steps.len() {
            app.steps.remove(index);
        }
    }
    if clear {
        app.steps.clear();
    }
}
