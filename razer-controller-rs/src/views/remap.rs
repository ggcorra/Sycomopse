//! Pagina Tasti: elenco dei pulsanti e modale di configurazione.

use crate::app::{App, ButtonEdit, Modal};
use crate::ui::canvas;
use crate::ui::icons::Icon;
use crate::ui::theme::{self, tokens, Theme};
use crate::ui::widgets::{
    badge::{badge, Tone},
    button::icon_button_sm,
    card::card,
    text,
};
use crate::views::common::{gap, section};
use crate::views::format::format_config_text;
use eframe::egui::{
    self, Align, Align2, Layout, Rect, RichText, Sense, Stroke, Ui, UiBuilder, Vec2,
};
use serde_json::{json, Value};

pub(crate) fn panel(app: &mut App, ui: &mut Ui) {
    let theme = Theme::load(ui.ctx());
    let mut edit: Option<String> = None;
    let mut reset: Option<String> = None;

    section(ui, "Mappatura");
    if !app.hook_running() {
        text::hint(ui, "Hook non attivo: la rimappatura è ferma.");
        ui.add_space(tokens::SPACE_2);
    }

    card(ui, |ui| {
        let count = canvas::BUTTONS.len();
        for (index, (button_id, name)) in canvas::BUTTONS.iter().enumerate() {
            let config = app
                .remap
                .get(*button_id)
                .cloned()
                .unwrap_or_else(|| json!({ "type": "default" }));
            let configured = config
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("default")
                != "default";
            let action = format_config_text(&config);
            let hovered = canvas::hovered_pin(ui) == Some(index);
            let outcome = row(
                ui,
                &theme,
                index,
                name,
                &action,
                hovered,
                configured,
            );
            if outcome.hovered {
                canvas::set_hovered_pin(ui, Some(index));
            }
            if outcome.reset {
                reset = Some((*button_id).to_string());
            } else if outcome.edit {
                edit = Some((*button_id).to_string());
            }
            if index + 1 < count {
                let y = ui.cursor().top();
                let inset = tokens::ROW_INSET;
                ui.painter().hline(
                    ui.max_rect().left() + inset..=ui.max_rect().right() - inset,
                    y,
                    Stroke::new(tokens::BORDER_W, theme.border_subtle),
                );
                ui.add_space(tokens::BORDER_W);
            }
        }
    });

    gap(ui);
    section(ui, "Suggerimento");
    card(ui, |ui| {
        text::caption(
            ui,
            "Scegli un tasto sul mouse o nell'elenco. La scorciatoia si scrive con +, per esempio ctrl+c.",
        );
        ui.add_space(tokens::SPACE_2);
        badge(ui, "Hook Win32", Tone::Neutral);
    });

    if let Some(button_id) = reset {
        app.set_mapping(&button_id, json!({ "type": "default" }));
    }
    if let Some(button_id) = edit {
        open_editor_for(app, &button_id);
    }
}

/// Apre la modale del tasto indicato dall'hotspot 0-4.
pub(crate) fn open_editor(app: &mut App, index: usize) {
    if let Some((button_id, _)) = canvas::BUTTONS.get(index) {
        open_editor_for(app, button_id);
    }
}

fn open_editor_for(app: &mut App, button_id: &str) {
    let config = app
        .remap
        .get(button_id)
        .cloned()
        .unwrap_or_else(|| json!({ "type": "default" }));
    let macros: Vec<String> = app.macros.keys().cloned().collect();
    app.modal = Some(Modal::EditButton(ButtonEdit::from_config(
        button_id, &config, &macros,
    )));
}

struct RowOutcome {
    hovered: bool,
    edit: bool,
    reset: bool,
}

fn row(
    ui: &mut Ui,
    theme: &Theme,
    index: usize,
    name: &str,
    action: &str,
    hot: bool,
    configured: bool,
) -> RowOutcome {
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), tokens::REMAP_ROW_H),
        Sense::click(),
    );
    let hovered = response.hovered();
    if hot || hovered {
        ui.painter().rect_filled(
            rect,
            egui::CornerRadius::ZERO,
            theme.elevated,
        );
        ui.painter().rect_filled(
            Rect::from_min_size(
                rect.min,
                Vec2::new(tokens::FOCUS_W, rect.height()),
            ),
            egui::CornerRadius::ZERO,
            theme.accent,
        );
    }

    ui.painter().text(
        egui::pos2(rect.left(), rect.center().y),
        Align2::LEFT_CENTER,
        format!("{:02}", index + 1),
        theme::font_numeric(tokens::font::CAPTION_SIZE),
        theme.text_muted,
    );

    let actions_width = if configured {
        tokens::ICON_BTN_SM * 2.0 + tokens::SPACE_1
    } else {
        tokens::ICON_BTN_SM
    };
    let text_left = rect.left() + tokens::SPACE_6 + tokens::SPACE_3;
    let text_right =
        rect.right() - tokens::SPACE_3 - actions_width - tokens::SPACE_3;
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
        egui::Label::new(
            RichText::new(name)
                .font(theme::font_label())
                .color(theme.text_primary),
        )
        .truncate(),
    );
    text_ui.add(
        egui::Label::new(
            RichText::new(action)
                .font(theme::font_small())
                .color(theme.text_muted),
        )
        .truncate(),
    );

    let actions_rect = Rect::from_min_max(
        egui::pos2(
            rect.right() - tokens::SPACE_3 - actions_width,
            rect.top(),
        ),
        egui::pos2(rect.right() - tokens::SPACE_3, rect.bottom()),
    );
    let mut actions_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(actions_rect)
            .layout(Layout::right_to_left(Align::Center)),
    );
    actions_ui.set_clip_rect(actions_rect);
    let mut edit = false;
    let mut reset = false;
    if icon_button_sm(&mut actions_ui, Icon::Pencil, "Modifica", false).clicked() {
        edit = true;
    }
    if configured
        && icon_button_sm(&mut actions_ui, Icon::RotateCcw, "Ripristina", false).clicked()
    {
        reset = true;
    }

    RowOutcome {
        hovered,
        edit: edit || (response.clicked() && !reset),
        reset,
    }
}
