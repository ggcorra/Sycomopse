//! Pagina Tasti: elenco dei pulsanti e modale di configurazione.

use crate::app::{App, ButtonEdit, Modal};
use crate::ui::canvas;
use crate::ui::icons::Icon;
use crate::ui::layouts::MouseLayout;
use crate::ui::theme::{self, tokens, Theme};
use crate::ui::widgets::{
    badge::{self, Tone},
    button::icon_button_sm,
    foundation::hairline,
    text,
};
use crate::views::common::section;
use crate::views::format::format_config_text;
use eframe::egui::{
    self, Align, Align2, Layout, Rect, RichText, Sense, Ui, UiBuilder, Vec2,
};
use serde_json::{json, Value};

pub(crate) fn panel(app: &mut App, ui: &mut Ui) {
    let theme = Theme::load(ui.ctx());
    let layout = app.mouse_layout();
    let mut edit: Option<String> = None;
    let mut reset: Option<String> = None;

    section(ui, "Mappatura");
    // Nei test l'hook è spento apposta: l'avviso finirebbe negli screenshot.
    if !app.hook_running() && !cfg!(test) {
        let _ = badge::status(ui, "Rimappatura non attiva", Tone::Warning);
        ui.add_space(tokens::SPACE_2);
        if cfg!(target_os = "linux") {
            let _ = text::hint(
                ui,
                "Serve accesso a /dev/uinput e /dev/input: esegui lo script di installazione o aggiungi l'utente al gruppo input.",
            );
            ui.add_space(tokens::SPACE_2);
        }
    }

    let count = layout.buttons.len();
    for (index, button) in layout.buttons.iter().enumerate() {
        let config = app
            .remap
            .get(button.id)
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
            button.name,
            &action,
            hovered,
            configured,
        );
        if outcome.hovered {
            canvas::set_hovered_pin(ui, Some(index));
        }
        if outcome.reset {
            reset = Some(button.id.to_string());
        } else if outcome.edit {
            edit = Some(button.id.to_string());
        }
        if index + 1 < count {
            hairline(ui);
        }
    }

    if !layout.fixed.is_empty() {
        fixed_buttons(ui, &theme, layout);
    }

    if let Some(button_id) = reset {
        app.set_mapping(&button_id, json!({ "type": "default" }));
    }
    if let Some(button_id) = edit {
        open_editor_for(app, &button_id);
    }
}

/// Apre la modale del tasto indicato dall'hotspot del layout corrente.
pub(crate) fn open_editor(app: &mut App, index: usize) {
    let layout = app.mouse_layout();
    if let Some(button) = layout.buttons.get(index) {
        open_editor_for(app, button.id);
    }
}

/// Tasti fisici del modello che l'app non rimappa.
fn fixed_buttons(ui: &mut Ui, theme: &Theme, layout: &MouseLayout) {
    ui.add_space(tokens::SPACE_6);
    section(ui, "Tasti non rimappabili dall'app");
    for button in layout.fixed {
        let (rect, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), tokens::FIXED_ROW_H),
            Sense::hover(),
        );
        let square = Rect::from_min_size(
            egui::pos2(
                rect.left(),
                rect.center().y - tokens::FIXED_HOTSPOT_SIZE * 0.5,
            ),
            Vec2::splat(tokens::FIXED_HOTSPOT_SIZE),
        );
        ui.painter().rect(
            square,
            egui::CornerRadius::same(tokens::RADIUS_CONTROL as u8),
            theme.canvas,
            egui::Stroke::new(tokens::BORDER_W, theme.text_muted),
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            egui::pos2(square.right() + tokens::SPACE_3, rect.center().y),
            Align2::LEFT_CENTER,
            button.name,
            theme::font_small(),
            theme.text_secondary,
        );
    }
    ui.add_space(tokens::SPACE_1);
    let _ = text::hint(
        ui,
        "L'app non li gestisce: si cambiano solo col software del produttore, se previsto.",
    );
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
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::ZERO, theme.elevated);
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
    let text_left = rect.left() + tokens::SPACE_6 + tokens::SPACE_2;
    let text_right = rect.right() - tokens::SPACE_2 - actions_width - tokens::SPACE_2;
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
                .font(theme::font_mono(tokens::font::CAPTION_SIZE))
                .color(theme.text_muted),
        )
        .truncate(),
    );

    let actions_rect = Rect::from_min_max(
        egui::pos2(rect.right() - tokens::SPACE_2 - actions_width, rect.top()),
        egui::pos2(rect.right() - tokens::SPACE_2, rect.bottom()),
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
