//! Interruttore 36x20: binario a pillola come gli slider e cursore tondo, snap immediato.

use crate::ui::theme::Theme;
use crate::ui::tokens;
use crate::ui::widgets::foundation::focus_ring;
use eframe::egui::{self, CornerRadius, Rect, Response, Sense, Stroke, Ui, Vec2};

pub fn toggle(ui: &mut Ui, value: &mut bool) -> Response {
    toggle_enabled(ui, value, true)
}

/// `enabled = false` congela il controllo e lo mostra in grigio spento.
pub fn toggle_enabled(ui: &mut Ui, value: &mut bool, enabled: bool) -> Response {
    let theme = Theme::load(ui.ctx());
    let (rect, mut response) = ui.allocate_exact_size(
        Vec2::new(tokens::TOGGLE_W, tokens::TOGGLE_H),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );

    if enabled && response.clicked() {
        *value = !*value;
        response.mark_changed();
    }

    let radius = CornerRadius::same((tokens::TOGGLE_H * 0.5).round() as u8);
    let painter = ui.painter().clone();
    let on = *value;
    let hovered = enabled && response.hovered();

    let (fill, mut border, knob) = if !enabled {
        (theme.control, theme.border_subtle, theme.text_muted)
    } else if on {
        (theme.accent, theme.accent, theme.text_on_accent)
    } else {
        (theme.control, theme.border_active, theme.text_muted)
    };
    if hovered && !on {
        border = theme.accent;
    }

    painter.rect_filled(rect, radius, fill);
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(tokens::BORDER_W, border),
        egui::StrokeKind::Inside,
    );

    let travel = rect.width() - tokens::TOGGLE_KNOB - tokens::TOGGLE_INSET * 2.0;
    let x = if on {
        rect.left() + tokens::TOGGLE_INSET + travel
    } else {
        rect.left() + tokens::TOGGLE_INSET
    };
    let knob_rect = Rect::from_min_size(
        egui::pos2(x, rect.center().y - tokens::TOGGLE_KNOB * 0.5),
        Vec2::splat(tokens::TOGGLE_KNOB),
    );
    let knob_radius = CornerRadius::same((tokens::TOGGLE_KNOB * 0.5).round() as u8);
    painter.rect_filled(knob_rect, knob_radius, knob);

    if enabled && response.has_focus() {
        focus_ring(&painter, rect, (tokens::TOGGLE_H * 0.5).round() as u8, theme.accent);
    }

    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}
