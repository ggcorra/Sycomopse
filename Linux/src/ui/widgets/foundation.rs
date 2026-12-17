//! Aiutanti di disegno condivisi da tutti i componenti.

use crate::ui::tokens;
use eframe::egui::{self, Color32, Painter, Rect, Stroke};

/// Anello di focus da tastiera: 2px, offset 2px, sempre visibile.
pub fn focus_ring(painter: &Painter, rect: Rect, radius: u8, color: Color32) {
    painter.rect_stroke(
        rect.expand(2.0),
        egui::CornerRadius::same(radius),
        Stroke::new(tokens::FOCUS_W, color),
        egui::StrokeKind::Outside,
    );
}

/// Divisore orizzontale da 1px, a tutta larghezza.
pub fn hairline(ui: &mut egui::Ui) {
    let theme = crate::ui::theme::Theme::load(ui.ctx());
    let y = ui.cursor().top() + tokens::BORDER_W * 0.5;
    ui.painter().hline(
        ui.max_rect().x_range(),
        y,
        Stroke::new(tokens::BORDER_W, theme.border_subtle),
    );
    ui.add_space(tokens::BORDER_W);
}
