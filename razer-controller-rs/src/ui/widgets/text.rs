//! Primitive tipografiche: ogni testo dell'app passa da qui.

#![allow(dead_code)] // transitorio: le schermate arrivano al passo 4

use crate::ui::theme::{self, Theme};
use crate::ui::tokens;
use eframe::egui::{self, FontId, Response, RichText, Ui};

pub fn display(ui: &mut Ui, text: &str) -> Response {
    let theme = Theme::load(ui.ctx());
    ui.label(
        RichText::new(text)
            .font(FontId::new(
                tokens::font::DISPLAY_SIZE,
                theme::family_semibold(),
            ))
            .color(theme.text_primary),
    )
}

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

pub fn body(ui: &mut Ui, text: &str) -> Response {
    let theme = Theme::load(ui.ctx());
    ui.label(
        RichText::new(text)
            .font(FontId::new(tokens::font::BODY_SIZE, egui::FontFamily::Proportional))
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
        RichText::new(text)
            .font(FontId::new(
                tokens::font::OVERLINE_SIZE,
                theme::family_semibold(),
            ))
            .color(theme.text_muted),
    )
}
