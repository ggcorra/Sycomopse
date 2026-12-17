//! Pagina Tasti magnetici: punto di attuazione, rapid trigger e aptica.
//!
//! I valori arrivano dal driver OpenMouse del mouse collegato:
//! - Logitech HITS (PRO X2 / PRO X3 SUPERSTRIKE): livelli per pulsante;
//! - Finalmouse Starlight X (TMR): mm e µm per pulsante.

use crate::app::App;
use crate::device::{AnalogButton, AnalogTuning, FinalmouseTmr};
use crate::ui::theme::{tokens, Theme};
use crate::ui::widgets::{
    card::readout_frame,
    input::{decimal_input, number_input},
    segmented::SegmentedControl,
    setting_row::{setting_row, setting_row_last},
    text,
};
use crate::views::common::{gap, section, status};
use eframe::egui::Ui;

const BUTTON_NAMES: [&str; 2] = ["Pulsante sinistro", "Pulsante destro"];
const TMR_MODES: [(i32, &str); 2] = [(0, "Meccanico"), (1, "TMR analogico")];

pub(crate) fn panel(app: &mut App, ui: &mut Ui) {
    let theme = Theme::load(ui.ctx());
    if let Some(tuning) = app.analog.clone() {
        hits_panel(app, ui, &theme, &tuning);
    } else if let Some(tmr) = app.finalmouse.clone() {
        tmr_panel(app, ui, &theme, &tmr);
    } else {
        let _ = text::hint(
            ui,
            "Collega un mouse con tasti magnetici: Logitech PRO X2 o PRO X3 SUPERSTRIKE oppure Finalmouse Starlight X.",
        );
        return;
    }
    gap(ui);
    status(ui, &app.magnetic_status, app.magnetic_status_ok);
}

/// Logitech HITS: punto di attuazione, rapid trigger e durezza del click.
fn hits_panel(app: &mut App, ui: &mut Ui, _theme: &Theme, tuning: &AnalogTuning) {
    let _ = text::hint(
        ui,
        "Tasti a effetto Hall (HITS). Ogni modifica viene inviata al mouse e salvata nel suo profilo.",
    );
    gap(ui);

    for (index, button) in tuning.buttons.iter().enumerate() {
        section(
            ui,
            BUTTON_NAMES.get(index).copied().unwrap_or("Pulsante"),
        );
        let mut state = *button;
        let mut changed = false;
        readout_frame(ui, |ui| {
            setting_row(
                ui,
                &format!("Punto di attuazione (1–{})", tuning.max_actuation),
                |ui| {
                    let mut value = state.actuation as i64;
                    if number_input(
                        ui,
                        &mut value,
                        1..=tuning.max_actuation as i64,
                        "",
                        tokens::FIELD_W_SM,
                    ) {
                        state.actuation = value as i32;
                        changed = true;
                    }
                },
            );
            let rapid_trigger_row = |ui: &mut Ui, state: &mut AnalogButton, changed: &mut bool| {
                let mut value = if state.rapid_trigger_enabled {
                    state.rapid_trigger as i64
                } else {
                    0
                };
                if number_input(
                    ui,
                    &mut value,
                    0..=tuning.max_rapid_trigger as i64,
                    "",
                    tokens::FIELD_W_SM,
                ) {
                    state.rapid_trigger_enabled = value > 0;
                    if value > 0 {
                        state.rapid_trigger = value as i32;
                    }
                    *changed = true;
                }
            };
            if tuning.max_haptics > 0 {
                setting_row(ui, "Rapid trigger (0 = spento)", |ui| {
                    rapid_trigger_row(ui, &mut state, &mut changed);
                });
                setting_row_last(ui, "Durezza click (aptica)", |ui| {
                    let mut value = state.haptics as i64;
                    if number_input(
                        ui,
                        &mut value,
                        0..=tuning.max_haptics as i64,
                        "",
                        tokens::FIELD_W_SM,
                    ) {
                        state.haptics = value as i32;
                        changed = true;
                    }
                });
            } else {
                setting_row_last(ui, "Rapid trigger (0 = spento)", |ui| {
                    rapid_trigger_row(ui, &mut state, &mut changed);
                });
            }
        });
        let _ = text::hint(
            ui,
            &format!(
                "Livelli: attuazione 1–{} · rapid trigger 0–{} · aptica 0–{}.",
                tuning.max_actuation, tuning.max_rapid_trigger, tuning.max_haptics
            ),
        );
        if changed {
            app.set_analog_button(index, state);
        }
        gap(ui);
    }
}

/// Finalmouse Starlight X: modalità interruttore, punto di attuazione e rapid trigger.
fn tmr_panel(app: &mut App, ui: &mut Ui, theme: &Theme, tmr: &FinalmouseTmr) {
    let _ = text::hint(
        ui,
        "Tasti TMR del Finalmouse Starlight X. In modalità TMR analogico puoi regolare il punto di attuazione e il rapid trigger.",
    );
    gap(ui);

    let sides = [
        (tmr.click_mode_l, tmr.thr_l, tmr.hyst_l),
        (tmr.click_mode_r, tmr.thr_r, tmr.hyst_r),
    ];
    for (index, (mode, threshold, hysteresis)) in sides.into_iter().enumerate() {
        section(ui, BUTTON_NAMES[index]);
        let mut mode = mode;
        let mut mode_changed = false;
        let mut threshold_mm = threshold as f64 / 100.0;
        let mut hysteresis_um = hysteresis as i64;
        let mut tmr_changed = false;

        let _ = text::label(ui, "Interruttore");
        ui.add_space(tokens::SPACE_2);
        let segmented = SegmentedControl::new(
            if index == 0 { "tmr_mode_l" } else { "tmr_mode_r" },
            &TMR_MODES,
            Some(mode),
        )
        .show(ui, theme);
        if segmented.changed {
            if let Some(value) = segmented.selected {
                mode = value;
                mode_changed = true;
            }
        }
        ui.add_space(tokens::SPACE_3);

        if mode == 1 {
            readout_frame(ui, |ui| {
                setting_row(ui, "Punto di attuazione", |ui| {
                    if decimal_input(
                        ui,
                        &mut threshold_mm,
                        0.01..=0.40,
                        2,
                        0.01,
                        "mm",
                        tokens::FIELD_W_MD,
                    ) {
                        tmr_changed = true;
                    }
                });
                setting_row_last(ui, "Rapid trigger (150–250 µm)", |ui| {
                    if number_input(
                        ui,
                        &mut hysteresis_um,
                        150..=250,
                        "µm",
                        tokens::FIELD_W_MD,
                    ) {
                        tmr_changed = true;
                    }
                });
            });
        } else {
            let _ = text::hint(
                ui,
                "Passa a TMR analogico per regolare punto di attuazione e rapid trigger.",
            );
        }

        if mode_changed {
            let (left, right) = if index == 0 {
                (mode, tmr.click_mode_r)
            } else {
                (tmr.click_mode_l, mode)
            };
            app.set_finalmouse_click_mode(left, right);
        } else if tmr_changed {
            let threshold_step = (threshold_mm * 100.0).round().clamp(1.0, 40.0) as i32;
            let hysteresis_step = (((hysteresis_um + 5) / 10) * 10).clamp(150, 250) as i32;
            let (left, right) = if index == 0 {
                (threshold_step, tmr.thr_r)
            } else {
                (tmr.thr_l, threshold_step)
            };
            let (hyst_l, hyst_r) = if index == 0 {
                (hysteresis_step, tmr.hyst_r)
            } else {
                (tmr.hyst_l, hysteresis_step)
            };
            app.set_finalmouse_tmr(left, right, hyst_l, hyst_r);
        }
        gap(ui);
    }
}
