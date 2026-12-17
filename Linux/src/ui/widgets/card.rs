//! Contenitore tecnico per le letture primarie: bordo hairline, spigoli netti.
//! Le sezioni normali non usano card: sono piatte, separate da hairline.

use crate::ui::theme::Theme;
use crate::ui::tokens;
use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke, Ui};

/// Raggruppa una lettura primaria (valore grande + controlli) in un riquadro
/// sottile. Nessun riempimento, nessun raggio, nessuna ombra.
pub fn readout_frame<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let theme = Theme::load(ui.ctx());
    egui::Frame::NONE
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::new(tokens::BORDER_W, theme.border_subtle))
        .corner_radius(CornerRadius::ZERO)
        .inner_margin(Margin::same(tokens::CARD_PAD as i8))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add(ui)
        })
        .inner
}
