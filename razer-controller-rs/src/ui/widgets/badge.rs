//! Badge e chip: altezza 22, raggio piccolo, testo 12/500, pallino opzionale.

#![allow(dead_code)] // transitorio: le schermate arrivano al passo 4

use crate::ui::theme::{self, Theme};
use crate::ui::tokens;
use eframe::egui::{self, Color32, CornerRadius, Response, Sense, Stroke, Ui, Vec2};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Accent,
    Success,
    Warning,
    Danger,
}

pub fn badge(ui: &mut Ui, text: &str, tone: Tone) -> Response {
    draw(ui, text, tone, false)
}

pub fn badge_dot(ui: &mut Ui, text: &str, tone: Tone) -> Response {
    draw(ui, text, tone, true)
}

fn draw(ui: &mut Ui, text: &str, tone: Tone, dot: bool) -> Response {
    let theme = Theme::load(ui.ctx());
    let (fill, fg, border) = match tone {
        Tone::Neutral => (theme.elevated, theme.text_secondary, theme.border_subtle),
        Tone::Accent => (theme.accent, theme.text_on_accent, theme.accent),
        Tone::Success => (theme.elevated, theme.text_primary, theme.border_subtle),
        Tone::Warning => (theme.elevated, theme.text_primary, theme.border_subtle),
        Tone::Danger => (theme.elevated, theme.error, theme.border_subtle),
    };

    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        egui::FontId::new(tokens::font::CAPTION_SIZE, theme::family_medium()),
        fg,
    );
    let dot_space = if dot {
        tokens::BADGE_DOT + tokens::SPACE_1
    } else {
        0.0
    };
    let width = galley.size().x + tokens::SPACE_2 * 2.0 + dot_space;
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(width, tokens::BADGE_H),
        Sense::hover(),
    );

    ui.painter().rect(
        rect,
        CornerRadius::same(tokens::RADIUS_SM as u8),
        fill,
        Stroke::new(tokens::BORDER_W, border),
        egui::StrokeKind::Inside,
    );

    let mut x = rect.left() + tokens::SPACE_2;
    if dot {
        ui.painter().circle_filled(
            egui::pos2(x + tokens::BADGE_DOT * 0.5, rect.center().y),
            tokens::BADGE_DOT * 0.5,
            fg,
        );
        x += dot_space;
    }
    ui.painter().galley(
        egui::pos2(x, rect.center().y - galley.size().y * 0.5),
        galley,
        fg,
    );

    response
}

/// Cursore a forma di mano sui badge cliccabili.
pub fn pointer(response: Response) -> Response {
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Punto di stato pieno.
pub fn status_dot(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(tokens::LED_D), Sense::hover());
    ui.painter().circle_filled(rect.center(), tokens::LED_D * 0.5, color);
}
