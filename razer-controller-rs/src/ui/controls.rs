//! Controlli custom: campi, interruttori e selettori a lista.
//!
//! Nessun `ComboBox` e nessuno slider stock: i parametri hardware usano
//! [`PrecisionSlider`](crate::ui::widgets::PrecisionSlider) e
//! [`SegmentedControl`](crate::ui::widgets::SegmentedControl).

use crate::ui::theme::{self, tokens, Theme};
use eframe::egui::{
    self, Align, CornerRadius, Layout, Response, RichText, Sense, Stroke, StrokeKind, TextEdit,
    Ui, Vec2,
};
use std::ops::RangeInclusive;

fn field_frame(theme: &Theme) -> egui::Frame {
    egui::Frame::NONE
        .fill(theme.control)
        .stroke(Stroke::new(tokens::BORDER_WIDTH, theme.border_subtle))
        .corner_radius(CornerRadius::same(tokens::RADIUS_SM as u8))
        .inner_margin(egui::Margin::symmetric(tokens::GAP_ROW as i8, 3))
}

/// Campo numerico intero con unità. Ritorna `true` se il valore cambia.
pub fn number_field(
    ui: &mut Ui,
    value: &mut i64,
    range: RangeInclusive<i64>,
    unit: &str,
    width: f32,
) -> bool {
    let theme = Theme::load(ui.ctx());
    let mut changed = false;
    let suffix = if unit.is_empty() {
        String::new()
    } else {
        format!(" {unit}")
    };
    ui.scope(|ui| {
        ui.style_mut().text_styles.insert(
            egui::TextStyle::Body,
            theme::font_numeric(tokens::SIZE_NUMERIC),
        );
        field_frame(&theme).show(ui, |ui| {
            changed = ui
                .add_sized(
                    Vec2::new(width, tokens::CONTROL_H - 8.0),
                    egui::DragValue::new(value)
                        .range(range)
                        .speed(1.0)
                        .suffix(suffix),
                )
                .changed();
        });
    });
    changed
}

/// Campo numerico decimale, con tre decimali (ritardi delle macro).
pub fn decimal_field(
    ui: &mut Ui,
    value: &mut f64,
    range: RangeInclusive<f64>,
    width: f32,
) -> bool {
    let theme = Theme::load(ui.ctx());
    let mut changed = false;
    ui.scope(|ui| {
        ui.style_mut().text_styles.insert(
            egui::TextStyle::Body,
            theme::font_numeric(tokens::SIZE_NUMERIC),
        );
        field_frame(&theme).show(ui, |ui| {
            changed = ui
                .add_sized(
                    Vec2::new(width, tokens::CONTROL_H - 8.0),
                    egui::DragValue::new(value)
                        .range(range)
                        .speed(0.01)
                        .max_decimals(3)
                        .suffix(" s"),
                )
                .changed();
        });
    });
    changed
}

/// Campo di testo a riga singola, senza cornice stock.
pub fn text_field(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> Response {
    let theme = Theme::load(ui.ctx());
    let mut response = None;
    field_frame(&theme)
        .inner_margin(egui::Margin::symmetric(tokens::GAP_ROW as i8, 5))
        .show(ui, |ui| {
            response = Some(ui.add(
                TextEdit::singleline(text)
                    .hint_text(hint)
                    .desired_width(width)
                    .frame(false)
                    .text_color(theme.text_primary),
            ));
        });
    response.unwrap_or_else(|| ui.allocate_response(Vec2::ZERO, Sense::hover()))
}

/// Interruttore rettangolare: binario da 34 x 18, cursore da 10 x 12.
pub fn switch(ui: &mut Ui, theme: &Theme, value: &mut bool) -> Response {
    let (rect, mut response) =
        ui.allocate_exact_size(Vec2::new(34.0, 18.0), Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }

    let progress = ui
        .ctx()
        .animate_bool_with_time(response.id, *value, tokens::FADE_SECS);
    let radius = CornerRadius::same(tokens::RADIUS_SM as u8);
    let track = if *value { theme.accent } else { theme.control };
    ui.painter().rect(
        rect,
        radius,
        track,
        Stroke::new(tokens::BORDER_WIDTH, theme.border_subtle),
        StrokeKind::Inside,
    );

    let x = egui::lerp((rect.left() + 3.0)..=(rect.right() - 13.0), progress);
    let thumb = egui::Rect::from_min_size(
        egui::pos2(x, rect.center().y - 6.0),
        Vec2::new(10.0, 12.0),
    );
    ui.painter().rect(
        thumb,
        CornerRadius::same(tokens::RADIUS_NONE as u8),
        theme.text_primary,
        Stroke::NONE,
        StrokeKind::Inside,
    );

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Riga con etichetta a sinistra e interruttore a destra.
pub fn switch_row(ui: &mut Ui, theme: &Theme, label: &str, value: &mut bool) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .font(theme::font_label())
                .color(theme.text_primary),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if switch(ui, theme, value).changed() {
                changed = true;
            }
        });
    });
    changed
}

/// Riga selezionabile: quadratino di stato, testo e, se serve, nota a destra.
pub fn option_row(ui: &mut Ui, theme: &Theme, label: &str, selected: bool) -> Response {
    let width = ui.available_width();
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width, tokens::ROW_H), Sense::click());

    if selected {
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, theme.accent_tint);
    } else if response.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, theme.elevated);
    }

    let marker = egui::Rect::from_center_size(
        egui::pos2(rect.left() + tokens::GAP_ROW, rect.center().y),
        Vec2::splat(tokens::LED_DIAMETER),
    );
    if selected {
        ui.painter()
            .rect_filled(marker, CornerRadius::same(tokens::RADIUS_SM as u8), theme.accent);
    } else {
        ui.painter().rect_stroke(
            marker,
            CornerRadius::same(tokens::RADIUS_SM as u8),
            Stroke::new(tokens::BORDER_WIDTH, theme.border_active),
            StrokeKind::Inside,
        );
    }

    ui.painter().text(
        egui::pos2(
            rect.left() + tokens::GAP_ROW + tokens::PAD_PANEL,
            rect.center().y,
        ),
        egui::Align2::LEFT_CENTER,
        label,
        theme::font_label(),
        if selected {
            theme.text_primary
        } else {
            theme.text_secondary
        },
    );

    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - tokens::BORDER_WIDTH * 0.5,
        Stroke::new(tokens::BORDER_WIDTH, theme.border_subtle),
    );

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
