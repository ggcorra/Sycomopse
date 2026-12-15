//! Toggle 36x20: track arrotondato e pallino bianco da 16.

#![allow(dead_code)] // transitorio: le schermate arrivano al passo 4

use crate::ui::theme::Theme;
use crate::ui::tokens;
use crate::ui::widgets::foundation::focus_ring;
use eframe::egui::{self, CornerRadius, Rect, Response, Sense, Stroke, Ui, Vec2};

pub fn toggle(ui: &mut Ui, value: &mut bool) -> Response {
    toggle_enabled(ui, value, true)
}

/// `enabled = false` congela il controllo e lo mostra al 40%.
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

    let radius = CornerRadius::same(tokens::RADIUS_FULL);
    let painter = ui.painter().clone();
    let on = *value;
    let hovered = enabled && response.hovered();

    let (track, mut border, knob) = if !enabled {
        (theme.elevated, theme.border_subtle, theme.text_muted)
    } else if on {
        (theme.accent, theme.accent, theme.text_on_accent)
    } else {
        (theme.elevated, theme.border_active, theme.text_muted)
    };
    if hovered && !on {
        border = theme.accent;
    }

    painter.rect_filled(rect, radius, track);
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(tokens::BORDER_W, border),
        egui::StrokeKind::Inside,
    );

    let travel = rect.width() - tokens::TOGGLE_KNOB - tokens::SPACE_1;
    let x = if on {
        rect.left() + tokens::SPACE_1 + travel
    } else {
        rect.left() + tokens::SPACE_1
    };
    let center = egui::pos2(x + tokens::TOGGLE_KNOB * 0.5, rect.center().y);
    painter.circle_filled(center, tokens::TOGGLE_KNOB * 0.5, knob);

    if enabled && response.has_focus() {
        focus_ring(
            &painter,
            Rect::from_min_size(
                egui::pos2(rect.left(), rect.top()),
                rect.size(),
            ),
            tokens::RADIUS_FULL,
            theme.accent,
        );
    }

    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

