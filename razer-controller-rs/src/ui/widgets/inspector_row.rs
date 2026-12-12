//! Riga di ispezione: etichetta a sinistra, controllo a destra, filo da 1 px.

use crate::ui::theme::{self, tokens, Theme};
use eframe::egui::{self, Align, Layout, Stroke, Ui};

/// Riga standard dell'inspector. Nessun contenitore annidato.
pub fn inspector_row<R>(
    ui: &mut Ui,
    label: &str,
    dirty: bool,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let theme = Theme::load(ui.ctx());
    let inner = ui
        .horizontal(|ui| {
            ui.label(
                egui::RichText::new(label)
                    .font(theme::font_label())
                    .color(theme.text_primary),
            );
            if dirty {
                let (rect, _) = ui.allocate_exact_size(
                    egui::Vec2::splat(tokens::DIRTY_DOT),
                    egui::Sense::hover(),
                );
                ui.painter().circle_filled(
                    rect.center(),
                    tokens::DIRTY_DOT * 0.5,
                    theme.dirty,
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), add).inner
        })
        .inner;

    hairline(ui);
    inner
}

/// Riga con didascalia secondaria sotto l'etichetta.
pub fn inspector_row_hint<R>(
    ui: &mut Ui,
    label: &str,
    hint: &str,
    dirty: bool,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let theme = Theme::load(ui.ctx());
    let inner = ui
        .horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new(label)
                        .font(theme::font_label())
                        .color(theme.text_primary),
                );
                ui.label(
                    egui::RichText::new(hint)
                        .font(theme::font_small())
                        .color(theme.text_secondary),
                );
            });
            if dirty {
                let (rect, _) = ui.allocate_exact_size(
                    egui::Vec2::splat(tokens::DIRTY_DOT),
                    egui::Sense::hover(),
                );
                ui.painter().circle_filled(
                    rect.center(),
                    tokens::DIRTY_DOT * 0.5,
                    theme.dirty,
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), add).inner
        })
        .inner;

    hairline(ui);
    inner
}

/// Filo orizzontale da 1.0 px: unico separatore tra le righe.
pub fn hairline(ui: &mut Ui) {
    let theme = Theme::load(ui.ctx());
    let y = ui.cursor().top() + tokens::GAP_ROW * 0.5;
    ui.painter().hline(
        ui.max_rect().x_range(),
        y,
        Stroke::new(tokens::BORDER_WIDTH, theme.border_subtle),
    );
    ui.add_space(tokens::GAP_ROW);
}

/// Etichetta di sezione in maiuscolo, 11.0 px, colore secondario.
pub fn section_label(ui: &mut Ui, text: &str) {
    let theme = Theme::load(ui.ctx());
    let label = text.to_uppercase();
    ui.label(
        egui::RichText::new(label)
            .font(theme::font_section())
            .color(theme.text_secondary),
    );
    ui.add_space(tokens::GAP_ROW * 0.5);
}

/// Didascalia tecnica secondaria.
pub fn caption(ui: &mut Ui, text: &str) {
    let theme = Theme::load(ui.ctx());
    ui.label(
        egui::RichText::new(text)
            .font(theme::font_small())
            .color(theme.text_secondary),
    );
}

/// Valore hardware monospaziato con unità fisica.
pub fn numeric_value(ui: &mut Ui, value: &str, unit: &str, size: f32) {
    let theme = Theme::load(ui.ctx());
    ui.label(
        egui::RichText::new(value)
            .font(theme::font_numeric(size))
            .color(theme.text_primary),
    );
    if !unit.is_empty() {
        ui.label(
            egui::RichText::new(unit)
                .font(theme::font_numeric(size * 0.8))
                .color(theme.text_secondary),
        );
    }
}
