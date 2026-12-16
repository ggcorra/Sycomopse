//! Primitive tipografiche: ogni testo dell'app passa da qui.

use crate::ui::theme::{self, Theme};
use crate::ui::tokens;
use eframe::egui::{self, FontId, Response, RichText, Ui};

pub fn h1(ui: &mut Ui, text: &str) -> Response {
    let theme = Theme::load(ui.ctx());
    ui.label(
        RichText::new(text)
            .font(FontId::new(tokens::font::H1_SIZE, theme::family_semibold()))
            .color(theme.text_primary),
    )
}

pub fn h2(ui: &mut Ui, text: &str) -> Response {
    let theme = Theme::load(ui.ctx());
    ui.label(
        RichText::new(text)
            .font(FontId::new(tokens::font::H2_SIZE, theme::family_semibold()))
            .color(theme.text_primary),
    )
}

pub fn label(ui: &mut Ui, text: &str) -> Response {
    let theme = Theme::load(ui.ctx());
    ui.label(
        RichText::new(text)
            .font(FontId::new(tokens::font::LABEL_SIZE, theme::family_medium()))
            .color(theme.text_primary),
    )
}

/// Valore numerico o tecnico in JetBrains Mono.
pub fn data(ui: &mut Ui, text: &str) -> Response {
    let theme = Theme::load(ui.ctx());
    ui.label(
        RichText::new(text)
            .font(theme::font_numeric(tokens::font::LABEL_SIZE))
            .color(theme.text_primary),
    )
}

/// Dato secondario o stato tecnico in JetBrains Mono.
pub fn code(ui: &mut Ui, text: &str) -> Response {
    let theme = Theme::load(ui.ctx());
    ui.label(
        RichText::new(text)
            .font(theme::font_mono(tokens::font::CAPTION_SIZE))
            .color(theme.text_secondary),
    )
}

pub fn caption(ui: &mut Ui, text: &str) -> Response {
    let theme = Theme::load(ui.ctx());
    ui.label(
        RichText::new(text)
            .font(FontId::new(
                tokens::font::CAPTION_SIZE,
                egui::FontFamily::Proportional,
            ))
            .color(theme.text_secondary),
    )
}

pub fn hint(ui: &mut Ui, text: &str) -> Response {
    let theme = Theme::load(ui.ctx());
    ui.label(
        RichText::new(text)
            .font(FontId::new(
                tokens::font::CAPTION_SIZE,
                egui::FontFamily::Proportional,
            ))
            .color(theme.text_muted),
    )
}

pub fn overline(ui: &mut Ui, text: &str) -> Response {
    let theme = Theme::load(ui.ctx());
    ui.label(
        RichText::new(text.to_uppercase())
            .font(FontId::new(
                tokens::font::OVERLINE_SIZE,
                theme::family_semibold(),
            ))
            .color(theme.text_muted),
    )
}
