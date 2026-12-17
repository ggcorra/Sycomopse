//! Aiutanti comuni alle pagine del pannello.

use crate::ui::theme::{self, Theme};
use crate::ui::tokens;
use crate::ui::widgets::{foundation::hairline, text};
use eframe::egui::{self, Color32, CornerRadius, Response, RichText, Sense, Ui, Vec2};

/// Intestazione di sezione: overline, hairline a tutta larghezza, spazio.
pub fn section(ui: &mut Ui, title: &str) {
    let _ = text::overline(ui, title);
    ui.add_space(tokens::SPACE_2);
    hairline(ui);
    ui.add_space(tokens::SPACE_2);
}

pub fn gap(ui: &mut Ui) {
    ui.add_space(tokens::SECTION_GAP);
}

/// Riga di stato tecnica in JetBrains Mono.
pub fn status(ui: &mut Ui, text: &str, ok: bool) {
    let theme = Theme::load(ui.ctx());
    ui.label(
        RichText::new(text)
            .font(theme::font_mono(tokens::font::CAPTION_SIZE))
            .color(if ok { theme.text_secondary } else { theme.error }),
    );
}

/// Barra sottile con riempimento piatto.
pub fn bar(ui: &mut Ui, theme: &Theme, fraction: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), tokens::SLIDER_TRACK_H),
        Sense::hover(),
    );
    ui.painter().rect_filled(rect, CornerRadius::ZERO, theme.border_subtle);
    if fraction > 0.0 {
        let mut fill = rect;
        fill.set_width(rect.width() * fraction.clamp(0.0, 1.0));
        ui.painter().rect_filled(fill, CornerRadius::ZERO, color);
    }
}

/// Lettura strumentale: valore grande mono + unità mono allineate al basso.
pub fn readout(ui: &mut Ui, value: &str, unit: &str, color: Color32) -> Response {
    let theme = Theme::load(ui.ctx());
    let value_font = theme::font_numeric(tokens::font::DISPLAY_SIZE);
    let unit_font = theme::font_mono(tokens::font::CAPTION_SIZE);
    let value_galley = ui
        .painter()
        .layout_no_wrap(value.to_owned(), value_font, color);
    let unit_galley = if unit.is_empty() {
        None
    } else {
        Some(
            ui.painter()
                .layout_no_wrap(unit.to_owned(), unit_font, theme.text_muted),
        )
    };
    let value_w = value_galley.size().x;
    let value_h = value_galley.size().y;
    let unit_gap = if unit_galley.is_some() { tokens::SPACE_2 } else { 0.0 };
    let unit_w = unit_galley.as_ref().map(|g| g.size().x).unwrap_or(0.0);

    let pad = tokens::SPACE_1;
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(value_w + unit_gap + unit_w, value_h + pad * 2.0),
        Sense::hover(),
    );
    let bottom = rect.bottom() - pad;
    ui.painter().galley(
        egui::pos2(rect.left(), bottom - value_h),
        value_galley,
        color,
    );
    if let Some(unit_galley) = unit_galley {
        let unit_h = unit_galley.size().y;
        ui.painter().galley(
            egui::pos2(rect.left() + value_w + unit_gap, bottom - unit_h),
            unit_galley,
            theme.text_muted,
        );
    }
    response
}
