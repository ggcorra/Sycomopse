//! Campi input: testo a riga singola e numero con unità.

use crate::ui::theme::{self, Theme};
use crate::ui::tokens;
use crate::ui::widgets::foundation::focus_ring;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Response, Sense, Stroke, StrokeKind, TextEdit,
    TextStyle, Ui, Vec2,
};
use std::ops::RangeInclusive;

/// Campo di testo: 36px, sfondo input, bordo forte, focus con anello netto.
pub fn text_input(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> Response {
    let theme = Theme::load(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, tokens::BUTTON_H), Sense::hover());
    paint_field(&theme, ui, rect);
    let inner = rect.shrink2(Vec2::new(tokens::SPACE_3, tokens::SPACE_2));
    let response = ui.put(
        inner,
        TextEdit::singleline(text)
            .hint_text(hint)
            .frame(false)
            .font(FontId::new(
                tokens::font::BODY_SIZE,
                egui::FontFamily::Proportional,
            ))
            .text_color(theme.text_primary),
    );
    paint_border(&theme, ui, rect, response.has_focus(), false);
    response
}

/// Variante monospaziata per scorciatoie da tastiera.
pub fn text_input_mono(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> Response {
    let theme = Theme::load(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, tokens::BUTTON_H), Sense::hover());
    paint_field(&theme, ui, rect);
    let inner = rect.shrink2(Vec2::new(tokens::SPACE_3, tokens::SPACE_2));
    let response = ui.put(
        inner,
        TextEdit::singleline(text)
            .hint_text(hint)
            .frame(false)
            .font(theme::font_mono(tokens::font::BODY_SIZE))
            .text_color(theme.text_primary),
    );
    paint_border(&theme, ui, rect, response.has_focus(), false);
    response
}

/// Campo numerico: un solo bordo, numero mono a destra, unità dentro il campo.
pub fn number_input(
    ui: &mut Ui,
    value: &mut i64,
    range: RangeInclusive<i64>,
    unit: &str,
    width: f32,
) -> bool {
    let theme = Theme::load(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, tokens::BUTTON_H), Sense::hover());
    let radius = CornerRadius::same(tokens::RADIUS_CONTROL as u8);
    let pad = tokens::SPACE_3;
    let painter = ui.painter().clone();

    painter.rect_filled(rect, radius, theme.control);

    let unit_font = theme::font_mono(tokens::font::CAPTION_SIZE);
    let unit_width = if unit.is_empty() {
        0.0
    } else {
        painter
            .layout_no_wrap(unit.to_owned(), unit_font.clone(), theme.text_muted)
            .size()
            .x
    };
    let right = rect.right() - pad;
    if !unit.is_empty() {
        painter.text(
            egui::pos2(right, rect.center().y),
            Align2::RIGHT_CENTER,
            unit,
            unit_font,
            theme.text_muted,
        );
    }
    let number_right = right - if unit.is_empty() {
        0.0
    } else {
        unit_width + tokens::SPACE_1
    };

    let font = theme::font_numeric(tokens::font::LABEL_SIZE);
    let text = value.to_string();
    let text_width = painter
        .layout_no_wrap(text.clone(), font.clone(), theme.text_primary)
        .size()
        .x;
    let max_width = (number_right - rect.left() - pad).max(tokens::SPACE_6);
    let number_width = text_width.min(max_width).max(tokens::SPACE_6);
    let number_rect = egui::Rect::from_min_max(
        egui::pos2(
            number_right - number_width,
            rect.top() + tokens::BORDER_W,
        ),
        egui::pos2(number_right, rect.bottom() - tokens::BORDER_W),
    );

    let response = ui
        .scope(|ui| {
            ui.style_mut().text_styles.insert(TextStyle::Body, font);
            let visuals = ui.visuals_mut();
            for widget in [
                &mut visuals.widgets.inactive,
                &mut visuals.widgets.hovered,
                &mut visuals.widgets.active,
                &mut visuals.widgets.open,
            ] {
                widget.fg_stroke.color = theme.text_primary;
                widget.bg_fill = Color32::TRANSPARENT;
                widget.weak_bg_fill = Color32::TRANSPARENT;
                widget.bg_stroke = Stroke::NONE;
            }
            ui.put(
                number_rect,
                egui::DragValue::new(value)
                    .range(range)
                    .speed(1.0),
            )
        })
        .inner;

    let active = response.has_focus() || response.dragged();
    paint_border(&theme, ui, rect, active, false);
    if response.has_focus() {
        focus_ring(ui.painter(), rect, tokens::RADIUS_CONTROL as u8, theme.accent);
    }
    response.changed()
}

/// Campo numerico decimale (per esempio millimetri con due cifre).
pub fn decimal_input(
    ui: &mut Ui,
    value: &mut f64,
    range: RangeInclusive<f64>,
    decimals: usize,
    step: f64,
    unit: &str,
    width: f32,
) -> bool {
    let theme = Theme::load(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, tokens::BUTTON_H), Sense::hover());
    let radius = CornerRadius::same(tokens::RADIUS_CONTROL as u8);
    let pad = tokens::SPACE_3;
    let painter = ui.painter().clone();

    painter.rect_filled(rect, radius, theme.control);

    let unit_font = theme::font_mono(tokens::font::CAPTION_SIZE);
    let unit_width = if unit.is_empty() {
        0.0
    } else {
        painter
            .layout_no_wrap(unit.to_owned(), unit_font.clone(), theme.text_muted)
            .size()
            .x
    };
    let right = rect.right() - pad;
    if !unit.is_empty() {
        painter.text(
            egui::pos2(right, rect.center().y),
            Align2::RIGHT_CENTER,
            unit,
            unit_font,
            theme.text_muted,
        );
    }
    let number_right = right - if unit.is_empty() {
        0.0
    } else {
        unit_width + tokens::SPACE_1
    };

    let font = theme::font_numeric(tokens::font::LABEL_SIZE);
    let text = format!("{:.*}", decimals, *value);
    let text_width = painter
        .layout_no_wrap(text, font.clone(), theme.text_primary)
        .size()
        .x;
    let max_width = (number_right - rect.left() - pad).max(tokens::SPACE_6);
    let number_width = text_width.min(max_width).max(tokens::SPACE_6);
    let number_rect = egui::Rect::from_min_max(
        egui::pos2(
            number_right - number_width,
            rect.top() + tokens::BORDER_W,
        ),
        egui::pos2(number_right, rect.bottom() - tokens::BORDER_W),
    );

    let response = ui
        .scope(|ui| {
            ui.style_mut().text_styles.insert(TextStyle::Body, font);
            let visuals = ui.visuals_mut();
            for widget in [
                &mut visuals.widgets.inactive,
                &mut visuals.widgets.hovered,
                &mut visuals.widgets.active,
                &mut visuals.widgets.open,
            ] {
                widget.fg_stroke.color = theme.text_primary;
                widget.bg_fill = Color32::TRANSPARENT;
                widget.weak_bg_fill = Color32::TRANSPARENT;
                widget.bg_stroke = Stroke::NONE;
            }
            ui.put(
                number_rect,
                egui::DragValue::new(value)
                    .range(range)
                    .speed(step)
                    .fixed_decimals(decimals),
            )
        })
        .inner;

    let active = response.has_focus() || response.dragged();
    paint_border(&theme, ui, rect, active, false);
    if response.has_focus() {
        focus_ring(ui.painter(), rect, tokens::RADIUS_CONTROL as u8, theme.accent);
    }
    response.changed()
}

fn paint_field(theme: &Theme, ui: &mut Ui, rect: egui::Rect) {
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(tokens::RADIUS_CONTROL as u8),
        theme.control,
    );
}

fn paint_border(theme: &Theme, ui: &mut Ui, rect: egui::Rect, focused: bool, disabled: bool) {
    let color = if disabled {
        theme.border_subtle
    } else if focused {
        theme.accent
    } else {
        theme.border_active
    };
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(tokens::RADIUS_CONTROL as u8),
        Stroke::new(tokens::BORDER_W, color),
        StrokeKind::Inside,
    );
}
