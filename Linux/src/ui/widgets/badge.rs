//! Indicatori di stato e tasti: niente pill decorativi.
//!
//! `status` è un indicatore tipografico asciutto: quadratino + testo in
//! JetBrains Mono. `keycap` è un tasto con bordo netto per le scorciatoie.

use crate::ui::theme::{self, Theme};
use crate::ui::tokens;
use eframe::egui::{self, CornerRadius, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// Stato neutro o inattivo: quadratino vuoto grigio, testo secondario.
    Neutral,
    /// Stato attivo o confermato: quadratino bianco pieno, testo bianco.
    Success,
    /// Stato in transito o da controllare: quadratino bianco vuoto, testo bianco.
    Warning,
    /// Errore o allarme: quadratino e testo rossi.
    Danger,
}

/// Indicatore tipografico: quadratino + testo mono, nessun bordo né pill.
pub fn status(ui: &mut Ui, text: &str, tone: Tone) -> Response {
    let theme = Theme::load(ui.ctx());
    let (marker_color, filled, text_color) = match tone {
        Tone::Neutral => (theme.text_muted, false, theme.text_secondary),
        Tone::Success => (theme.accent, true, theme.text_primary),
        Tone::Warning => (theme.accent, false, theme.text_primary),
        Tone::Danger => (theme.error, true, theme.error),
    };
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        theme::font_numeric(tokens::font::CAPTION_SIZE),
        text_color,
    );
    let width = tokens::DOT_D + tokens::SPACE_2 + galley.size().x;
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width, tokens::SPACE_5), Sense::hover());

    let marker = Rect::from_center_size(
        egui::pos2(rect.left() + tokens::DOT_D * 0.5, rect.center().y),
        Vec2::splat(tokens::DOT_D),
    );
    if filled {
        ui.painter()
            .rect_filled(marker, CornerRadius::ZERO, marker_color);
    } else {
        ui.painter().rect_stroke(
            marker,
            CornerRadius::ZERO,
            Stroke::new(tokens::BORDER_W, marker_color),
            StrokeKind::Inside,
        );
    }
    ui.painter().galley(
        egui::pos2(
            marker.right() + tokens::SPACE_2,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        text_color,
    );
    response
}

/// Tasto in stile keycap netto: bordo 1px, spigolo 2px, testo mono.
pub fn keycap(ui: &mut Ui, text: &str) -> Response {
    let theme = Theme::load(ui.ctx());
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        theme::font_numeric(tokens::font::CAPTION_SIZE),
        theme.text_primary,
    );
    let width = (galley.size().x + tokens::SPACE_3 * 2.0).max(tokens::BUTTON_SM_H);
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width, tokens::BADGE_H), Sense::hover());

    ui.painter().rect(
        rect,
        CornerRadius::same(tokens::RADIUS_CONTROL as u8),
        theme.control,
        Stroke::new(tokens::BORDER_W, theme.border_active),
        StrokeKind::Inside,
    );
    ui.painter().galley(
        egui::pos2(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        theme.text_primary,
    );
    response
}
