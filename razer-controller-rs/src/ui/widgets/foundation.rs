//! Aiutanti di disegno condivisi da tutti i componenti.

#![allow(dead_code)] // transitorio: le schermate arrivano al passo 4

use crate::ui::tokens;
use eframe::egui::{self, Color32, Painter, Rect, Stroke, StrokeKind, Ui};

/// Anello di focus da tastiera: 2px, offset 2px, sempre visibile.
pub fn focus_ring(painter: &Painter, rect: Rect, radius: u8, color: Color32) {
    painter.rect_stroke(
        rect.expand(2.0),
        egui::CornerRadius::same(radius),
        Stroke::new(tokens::FOCUS_W, color),
        StrokeKind::Outside,
    );
}

/// Divisore orizzontale da 1px con rientro laterale.
pub fn divider(ui: &mut Ui, inset: f32) {
    let theme = crate::ui::theme::Theme::load(ui.ctx());
    let y = ui.cursor().top() + tokens::BORDER_W * 0.5;
    let left = ui.max_rect().left() + inset;
    let right = ui.max_rect().right() - inset;
    ui.painter().hline(
        left..=right,
        y,
        Stroke::new(tokens::BORDER_W, theme.border_subtle),
    );
    ui.add_space(tokens::SPACE_4);
}

/// Quadrato con icona, fondo `bg-elevated`, raggio medio.
pub fn icon_square(ui: &mut Ui, icon: crate::ui::icons::Icon, size: f32) {
    let theme = crate::ui::theme::Theme::load(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(size), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(tokens::RADIUS_MD as u8), theme.elevated);
    crate::ui::icons::paint(
        ui.painter(),
        Rect::from_center_size(rect.center(), egui::Vec2::splat(tokens::ICON_BUTTON)),
        icon,
        theme.text_secondary,
    );
}
