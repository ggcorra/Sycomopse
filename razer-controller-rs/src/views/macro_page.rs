//! Pagina Macro: clic automatico e sequenze registrate.

use crate::app::{App, Modal};
use crate::ui::icons::Icon;
use crate::ui::theme::{self, tokens, Theme};
use crate::ui::widgets::{
    badge::{self, Tone},
    button::{icon_button, Button, Size},
    foundation::hairline,
    input::number_input,
    segmented::SegmentedControl,
    select::Select,
    setting_row::{setting_row, setting_row_last},
    text,
    toggle::toggle,
};
use crate::views::common::{gap, section};
use crate::views::format::{step_detail_text, step_type_text};
use eframe::egui::{
    self, Align, Align2, Label, Layout, Rect, RichText, Sense, Ui, UiBuilder, Vec2,
};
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

    section(ui, "Clic automatico");
    ui.horizontal(|ui| {
        let (label, tone) = if ac_running {
            ("Attivo", Tone::Success)
        } else {
            ("Inattivo", Tone::Neutral)
        };
        let _ = badge::status(ui, label, tone);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let label = if ac_running { "Ferma" } else { "Avvia" };
            if ui.add(Button::primary(label)).clicked() {
                toggle_ac = true;
            }
        });
    });
    ui.add_space(tokens::SPACE_2);
    setting_row(ui, "Intervallo (5–5000 ms)", |ui| {
        if number_input(ui, &mut ac_interval, 5..=5000, "ms", tokens::FIELD_W_MD) {
            config_changed = true;
        }
    });
    setting_row(ui, "Variazione casuale", |ui| {
        if toggle(ui, &mut ac_randomize).changed() {
            config_changed = true;
        }
    });
    if ac_randomize {
        setting_row(ui, "Variazione (0–1000 ms)", |ui| {
            if number_input(ui, &mut ac_jitter, 0..=1000, "ms", tokens::FIELD_W_MD) {
                config_changed = true;
            }
        });
    }
    ui.add_space(tokens::SPACE_3);
    let _ = text::label(ui, "Pulsante");
    ui.add_space(tokens::SPACE_2);
    let segmented = SegmentedControl::new("ac_button", &AC_BUTTONS, Some(ac_button)).show(ui, &theme);
    if segmented.changed {
        if let Some(value) = segmented.selected {
            ac_button = value;
            config_changed = true;
        }
    }

    gap(ui);
    section(ui, "Macro");
    if macro_names.is_empty() {
        let _ = text::hint(ui, "Nessuna macro registrata.");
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
    setting_row(ui, "Registrazione", |ui| {
        let label = if recording { "Ferma" } else { "Registra" };
        if ui
            .add(Button::secondary(label).size(Size::Small))
            .clicked()
        {
            record_clicked = true;
        }
    });
    setting_row(ui, "Registra spostamenti", |ui| {
        let _ = toggle(ui, &mut capture_moves);
    });
    setting_row(ui, "Riproduzione", |ui| {
        let label = if playing { "Ferma" } else { "Riproduci" };
        if ui.add(Button::primary(label).size(Size::Small)).clicked() {
            play_clicked = true;
        }
    });
    setting_row(ui, "Ripetizione infinita", |ui| {
        let _ = toggle(ui, &mut infinite);
    });
    setting_row_last(ui, "Ripetizioni", |ui| {
        let _ = number_input(ui, &mut loops, 1..=1000, "", tokens::FIELD_W_SM);
    });

    gap(ui);
    section(ui, "Sequenza");
    if steps.is_empty() {
        let _ = text::hint(ui, "Nessuna azione nella sequenza.");
        ui.add_space(tokens::SPACE_2);
    } else {
        egui::ScrollArea::vertical()
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .max_height(tokens::STEP_LIST_H)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for (index, step) in steps.iter().enumerate() {
                    let step_type = step_type_text(step);
                    let detail = step_detail_text(step);
                    let mut delay_ms = (step
                        .get("delay")
                        .and_then(Value::as_f64)
                        .unwrap_or(0.05)
                        * 1000.0)
                        .round() as i64;
                    let (removed, changed) = step_row(
                        ui,
                        &theme,
                        index,
                        &step_type,
                        &detail,
                        &mut delay_ms,
                    );
                    if removed {
                        remove = Some(index);
                    }
                    if changed {
                        delay_change = Some((index, delay_ms as f64 / 1000.0));
                    }
                    if index + 1 < steps.len() {
                        hairline(ui);
                    }
                }
            });
    }

    ui.add_space(tokens::SPACE_2);
    ui.horizontal(|ui| {
        let _ = text::code(ui, &format!("{} azioni", steps.len()));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(
                    Button::danger("Svuota sequenza")
                        .size(Size::Small)
                        .enabled(!steps.is_empty()),
                )
                .clicked()
            {
                clear = true;
            }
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
            app.toast = Some(("Sequenza vuota.".into(), std::time::Instant::now()));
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

/// Riga di sequenza: indice mono, azione, dettaglio mono, ritardo e rimozione.
fn step_row(
    ui: &mut Ui,
    theme: &Theme,
    index: usize,
    step_type: &str,
    detail: &str,
    delay_ms: &mut i64,
) -> (bool, bool) {
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), tokens::REMAP_ROW_H),
        Sense::hover(),
    );
    ui.painter().text(
        egui::pos2(rect.left(), rect.center().y),
        Align2::LEFT_CENTER,
        format!("{:02}", index + 1),
        theme::font_numeric(tokens::font::CAPTION_SIZE),
        theme.text_muted,
    );

    let controls_w = tokens::ICON_BTN + tokens::FIELD_W_STEP + tokens::SPACE_2;
    let text_left = rect.left() + tokens::SPACE_6 + tokens::SPACE_2;
    let text_right = rect.right() - controls_w - tokens::SPACE_2;
    let text_rect = Rect::from_min_max(
        egui::pos2(text_left, rect.top()),
        egui::pos2(text_right.max(text_left), rect.bottom()),
    );
    let mut text_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(text_rect)
            .layout(Layout::top_down(Align::Min)),
    );
    text_ui.set_clip_rect(text_rect);
    text_ui.add_space(tokens::SPACE_2);
    text_ui.add(
        Label::new(
            RichText::new(step_type)
                .font(theme::font_label())
                .color(theme.text_primary),
        )
        .truncate(),
    );
    text_ui.add(
        Label::new(
            RichText::new(detail)
                .font(theme::font_mono(tokens::font::CAPTION_SIZE))
                .color(theme.text_muted),
        )
        .truncate(),
    );

    let controls_rect = Rect::from_min_max(
        egui::pos2(rect.right() - controls_w - tokens::SPACE_2, rect.top()),
        egui::pos2(rect.right(), rect.bottom()),
    );
    let mut controls_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(controls_rect)
            .layout(Layout::right_to_left(Align::Center)),
    );
    controls_ui.set_clip_rect(controls_rect);
    let remove = icon_button(&mut controls_ui, Icon::X, "Rimuovi azione", false).clicked();
    let changed = number_input(
        &mut controls_ui,
        delay_ms,
        1..=60000,
        "ms",
        tokens::FIELD_W_STEP,
    );
    (remove, changed)
}
