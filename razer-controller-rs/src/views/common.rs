//! Aiutanti comuni alle pagine del pannello.

use crate::ui::theme::{self, Theme};
use crate::ui::tokens;
use crate::ui::widgets::text;
use eframe::egui::{self, CornerRadius, RichText, Sense, Ui, Vec2};

/// Intestazione di sezione in stile overline, con spazio sotto.
pub fn section(ui: &mut Ui, title: &str) {
    text::overline(ui, title);
    ui.add_space(tokens::SPACE_2);
}

pub fn gap(ui: &mut Ui) {
    ui.add_space(tokens::SECTION_GAP);
}

/// Riga di stato sotto un controllo.
pub fn status(ui: &mut Ui, text: &str, ok: bool) {
    let theme = Theme::load(ui.ctx());
    ui.add_space(tokens::SPACE_1);
    ui.label(
        RichText::new(text)
            .font(theme::font_small())
            .color(if ok { theme.text_secondary } else { theme.error }),
    );
}

/// Barra sottile con riempimento colorato.
pub fn bar(ui: &mut Ui, theme: &Theme, fraction: f32, color: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), tokens::SLIDER_TRACK_H),
        Sense::hover(),
    );
    let radius = CornerRadius::same(tokens::RADIUS_FULL);
    ui.painter().rect_filled(rect, radius, theme.control);
    if fraction > 0.0 {
        let mut fill = rect;
        fill.set_width(rect.width() * fraction.clamp(0.0, 1.0));
        ui.painter().rect_filled(fill, radius, color);
    }
}
