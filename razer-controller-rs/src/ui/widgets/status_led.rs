//! Indicatore hardware: cerchio pieno, nessun alone.

use crate::ui::theme::{tokens, Theme};
use eframe::egui::{self, Color32, Pos2, Response, Sense, Ui, Vec2};

/// Dipinge un LED da 6.0 px senza blur e riserva il suo spazio.
pub fn status_led(ui: &mut Ui, color: Color32) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::splat(tokens::LED_DIAMETER), Sense::hover());
    ui.painter()
        .circle_filled(rect.center(), tokens::LED_DIAMETER * 0.5, color);
    response
}

/// Dipinge un LED su un centro già calcolato (per canvas e righe custom).
pub fn paint_status_led(ui: &Ui, center: Pos2, color: Color32) {
    ui.painter()
        .circle_filled(center, tokens::LED_DIAMETER * 0.5, color);
}

/// Quadratino da 4.0 px per le modifiche non ancora scritte al dispositivo.
pub fn dirty_marker(ui: &mut Ui, theme: &Theme) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::splat(tokens::DIRTY_DOT), Sense::hover());
    ui.painter()
        .circle_filled(rect.center(), tokens::DIRTY_DOT * 0.5, theme.dirty);
    response
}

/// LED di stato del collegamento: verde se sincronizzato, giallo se in attesa,
/// rosso se il dispositivo non risponde.
pub fn connection_led(ui: &mut Ui, theme: &Theme, connected: bool, connecting: bool) -> Response {
    let color = if connected {
        theme.synced
    } else if connecting {
        theme.dirty
    } else {
        theme.error
    };
    status_led(ui, color)
}

/// Barra di avanzamento a spigoli vivi, senza raggio.
pub fn progress_track(ui: &mut Ui, theme: &Theme, fraction: f32, color: Color32) -> Response {
    let width = ui.available_width();
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width, tokens::TRACK_H), Sense::hover());
    let radius = egui::CornerRadius::same(tokens::RADIUS_SM as u8);
    ui.painter().rect_filled(rect, radius, theme.control);
    let fraction = fraction.clamp(0.0, 1.0);
    if fraction > 0.0 {
        let mut fill = rect;
        fill.set_width(rect.width() * fraction);
        ui.painter().rect_filled(fill, radius, color);
    }
    response
}
