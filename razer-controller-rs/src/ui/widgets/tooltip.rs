//! Tooltip: superficie elevata, bordo subtle, ritardo 400 ms.

#![allow(dead_code)] // transitorio: le schermate arrivano al passo 4

use crate::ui::theme::{self, Theme};
use crate::ui::tokens;
use eframe::egui::{self, Margin, Response, RichText, Stroke, Ui};

/// Mostra il tooltip al passaggio del mouse, dopo il ritardo del tema.
pub fn tooltip(response: Response, text: &str) -> Response {
    response.on_hover_ui(|ui| {
        let theme = Theme::load(ui.ctx());
        egui::Frame::NONE
            .fill(theme.elevated)
            .stroke(Stroke::new(tokens::BORDER_W, theme.border_subtle))
            .corner_radius(egui::CornerRadius::same(tokens::RADIUS_SM as u8))
            .inner_margin(Margin::symmetric(
                tokens::SPACE_3 as i8,
                tokens::TOOLTIP_PAD_Y as i8,
            ))
            .show(ui, |ui| {
                ui.label(
                    RichText::new(text)
                        .font(theme::font_small())
                        .color(theme.text_primary),
                );
            });
    })
}

/// Variante per un contenuto libero.
pub fn tooltip_ui(response: Response, add: impl FnOnce(&mut Ui)) -> Response {
    response.on_hover_ui(|ui| {
        let theme = Theme::load(ui.ctx());
        egui::Frame::NONE
            .fill(theme.elevated)
            .stroke(Stroke::new(tokens::BORDER_W, theme.border_subtle))
            .corner_radius(egui::CornerRadius::same(tokens::RADIUS_SM as u8))
            .inner_margin(Margin::symmetric(
                tokens::SPACE_3 as i8,
                tokens::TOOLTIP_PAD_Y as i8,
            ))
            .show(ui, add);
    })
}
