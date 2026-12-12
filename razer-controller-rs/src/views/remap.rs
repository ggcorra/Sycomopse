//! Pagina di rimappatura: disegno del mouse, pin numerati ed elenco sincronizzato.

use crate::app::{App, ButtonEdit, Modal};
use crate::ui::canvas;
use crate::ui::theme::{self as ui_theme, tokens, Theme};
use crate::ui::widgets::{caption, section_label, ActionButton};
use crate::views::format::format_config_text;
use eframe::egui::{self, Align, Layout, RichText, UiBuilder};
use serde_json::{json, Value};

const ROW_H: f32 = 48.0;

struct RowOutcome {
    hovered: bool,
    edit: bool,
    reset: bool,
}

impl App {
    pub(crate) fn page_remap(&mut self, ui: &mut egui::Ui) {
        let theme = Theme::load(ui.ctx());
        let remap = self.remap.clone();
        let macro_names: Vec<String> = self.macros.keys().cloned().collect();

        let entries: Vec<(&str, &str, Value, String, bool)> = canvas::BUTTONS
            .iter()
            .map(|(button_id, name)| {
                let config = remap
                    .get(*button_id)
                    .cloned()
                    .unwrap_or_else(|| json!({ "type": "default" }));
                let configured = config
                    .get("type")
                    .and_then(Value::as_str)
                    .unwrap_or("default")
                    != "default";
                (
                    *button_id,
                    *name,
                    config.clone(),
                    format_config_text(&config),
                    configured,
                )
            })
            .collect();

        let mut edit: Option<(String, Value)> = None;
        let mut reset: Option<String> = None;
        let mut clicked_pin: Option<usize> = None;

        section_label(ui, "Tasti");
        ui.add_space(tokens::GAP_ROW * 0.5);
        caption(
            ui,
            "Scegli un tasto sul disegno o nell'elenco. La scorciatoia si scrive con +, per esempio ctrl+c. Se il tasto ha un'azione, l'hook Win32 sopprime il click originale.",
        );
        if !self.hook_running() {
            ui.add_space(tokens::GAP_ROW * 0.5);
            ui.label(
                RichText::new("Hook non attivo: la rimappatura è ferma. Riavvia l'app.")
                    .font(ui_theme::font_small())
                    .color(theme.error),
            );
        }
        ui.add_space(tokens::GAP_ROW * 2.0);

        ui.horizontal_top(|ui| {
            let canvas_width = (ui.available_width() * 0.5).clamp(260.0, 420.0);
            ui.vertical(|ui| {
                ui.set_width(canvas_width);
                clicked_pin = canvas::mouse_canvas(ui, &theme).clicked;
                ui.add_space(tokens::GAP_ROW * 0.5);
                caption(ui, "VISTA SUPERIORE · NON IN SCALA");
            });
            ui.add_space(tokens::PAD_PANEL);
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - tokens::PAD_PANEL).max(0.0));
                for (index, (button_id, name, config, action, configured)) in entries.iter().enumerate()
                {
                    let hot = canvas::hot(ui) == Some(index);
                    let outcome =
                        remap_row(ui, &theme, index, name, action, hot, *configured);
                    if outcome.hovered {
                        canvas::set_hot(ui, Some(index));
                    }
                    if outcome.reset {
                        reset = Some((*button_id).to_string());
                    } else if outcome.edit {
                        edit = Some(((*button_id).to_string(), config.clone()));
                    }
                }
                ui.add_space(tokens::GAP_ROW);
                caption(ui, "I tasti senza azione funzionano come prima.");
            });
        });

        if let Some(index) = clicked_pin {
            if let Some((button_id, _name, config, _action, _configured)) = entries.get(index) {
                edit = Some(((*button_id).to_string(), config.clone()));
            }
        }

        if let Some(button_id) = reset {
            self.set_mapping(&button_id, json!({ "type": "default" }));
        }
        if let Some((button_id, config)) = edit {
            self.modal = Some(Modal::EditButton(ButtonEdit::from_config(
                &button_id,
                &config,
                &macro_names,
            )));
        }
    }
}

fn remap_row(
    ui: &mut egui::Ui,
    theme: &Theme,
    index: usize,
    name: &str,
    action: &str,
    hot: bool,
    configured: bool,
) -> RowOutcome {
    let width = ui.available_width();
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, ROW_H), egui::Sense::click());

    if hot || response.hovered() {
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::ZERO, theme.accent_tint);
    }
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - tokens::BORDER_WIDTH * 0.5,
        egui::Stroke::new(tokens::BORDER_WIDTH, theme.border_subtle),
    );

    let inner = rect.shrink2(egui::vec2(tokens::PAD_PANEL, 6.0));
    let mut edit = false;
    let mut reset = false;
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::left_to_right(Align::Center)),
    );
    child.horizontal(|ui| {
        ui.label(
            RichText::new(format!("{:02}", index + 1))
                .font(ui_theme::font_numeric(tokens::SIZE_SMALL))
                .color(if hot { theme.accent } else { theme.text_muted }),
        );
        ui.add_space(tokens::GAP_ROW * 0.5);
        ui.vertical(|ui| {
            ui.label(
                RichText::new(name)
                    .font(ui_theme::font_label())
                    .color(theme.text_primary),
            );
            ui.label(
                RichText::new(action)
                    .font(ui_theme::font_small())
                    .color(theme.text_secondary),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.add(ActionButton::secondary("Modifica")).clicked() {
                edit = true;
            }
            ui.add_space(tokens::GAP_ROW * 0.5);
            if ui
                .add(ActionButton::ghost("Ripristina").enabled(configured))
                .clicked()
            {
                reset = true;
            }
        });
    });

    RowOutcome {
        hovered: response.hovered(),
        edit: edit || (response.clicked() && !reset),
        reset,
    }
}
