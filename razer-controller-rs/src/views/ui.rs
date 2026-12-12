//! Componenti grafici della vecchia UI: card scure, accento verde Razer.

use crate::theme::{self, Colors};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontId, Layout, Margin, Response, RichText,
    Sense, Stroke, Ui, Vec2,
};
use serde_json::Value;
use std::ops::RangeInclusive;

pub fn page_header(ui: &mut Ui, c: &Colors, title: &str, subtitle: &str) {
    ui.horizontal(|ui| {
        let (bar, _) = ui.allocate_exact_size(Vec2::new(3.0, 24.0), Sense::hover());
        ui.painter()
            .rect_filled(bar, CornerRadius::same(2), c.accent);
        ui.add_space(4.0);
        ui.label(RichText::new(title).size(22.0).strong().color(c.text));
    });
    ui.add_space(3.0);
    ui.label(RichText::new(subtitle).size(12.5).color(c.text_secondary));
    ui.add_space(20.0);
}

pub fn group<R>(ui: &mut Ui, c: &Colors, title: Option<&str>, add: impl FnOnce(&mut Ui) -> R) -> R {
    if let Some(title) = title {
        ui.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(Vec2::new(6.0, 6.0), Sense::hover());
            ui.painter()
                .rect_filled(dot, CornerRadius::same(2), c.accent);
            ui.add_space(3.0);
            ui.label(
                RichText::new(title.to_uppercase())
                    .size(10.0)
                    .strong()
                    .color(c.text_tertiary),
            );
        });
        ui.add_space(8.0);
    }
    theme::group_frame(c)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn divider(ui: &mut Ui) {
    ui.add_space(12.0);
    ui.separator();
    ui.add_space(12.0);
}

pub fn primary_button(ui: &mut Ui, c: &Colors, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(13.0).strong().color(Color32::BLACK))
            .fill(c.accent)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(7))
            .min_size(Vec2::new(0.0, 30.0)),
    )
}

pub fn secondary_button(ui: &mut Ui, c: &Colors, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(13.0).color(c.text))
            .stroke(Stroke::new(1.0_f32, c.border))
            .corner_radius(CornerRadius::same(7))
            .min_size(Vec2::new(0.0, 30.0)),
    )
}

pub fn danger_button(ui: &mut Ui, c: &Colors, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(13.0).color(c.red))
            .fill(c.inset_bg)
            .stroke(Stroke::new(1.0_f32, c.red.gamma_multiply(0.5)))
            .corner_radius(CornerRadius::same(7))
            .min_size(Vec2::new(0.0, 30.0)),
    )
}

pub fn destructive_button(ui: &mut Ui, c: &Colors, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(13.0).strong().color(Color32::WHITE))
            .fill(c.red)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(7))
            .min_size(Vec2::new(0.0, 30.0)),
    )
}

pub fn text_button(ui: &mut Ui, c: &Colors, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(13.0).color(c.accent))
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(6)),
    )
}

pub fn switch(ui: &mut Ui, c: &Colors, value: &mut bool) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(Vec2::new(42.0, 24.0), Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }

    let progress = ui.ctx().animate_bool_with_time(response.id, *value, 0.10);
    let track = if *value { c.accent } else { c.switch_off };
    ui.painter().rect_filled(rect, CornerRadius::same(12), track);

    let x = egui::lerp((rect.left() + 12.0)..=(rect.right() - 12.0), progress);
    ui.painter()
        .circle_filled(egui::pos2(x, rect.center().y), 9.0, Color32::WHITE);

    response.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn switch_row(ui: &mut Ui, c: &Colors, label: &str, value: &mut bool) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(13.0).color(c.text));
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            if switch(ui, c, value).changed() {
                changed = true;
            }
        });
    });
    changed
}

pub fn setting_row<R>(ui: &mut Ui, c: &Colors, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(13.0).color(c.text));
        ui.with_layout(Layout::right_to_left(egui::Align::Center), add)
    })
    .inner
    .inner
}

pub fn segmented(
    ui: &mut Ui,
    c: &Colors,
    labels: &[&str],
    selected: Option<usize>,
) -> Option<usize> {
    if labels.is_empty() {
        return None;
    }
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 32.0), Sense::click());
    let count = labels.len() as f32;
    let segment_width = rect.width() / count;

    ui.painter()
        .rect_filled(rect, CornerRadius::same(8), c.segment_track);

    if let Some(index) = selected {
        if index < labels.len() {
            let thumb = egui::Rect::from_min_size(
                egui::pos2(
                    rect.left() + segment_width * index as f32 + 2.0,
                    rect.top() + 2.0,
                ),
                Vec2::new(segment_width - 4.0, rect.height() - 4.0),
            );
            ui.painter()
                .rect_filled(thumb, CornerRadius::same(6), c.segment_thumb);
            ui.painter().rect_stroke(
                thumb,
                CornerRadius::same(6),
                Stroke::new(1.0_f32, c.accent),
                egui::StrokeKind::Inside,
            );
        }
    }

    for (index, label) in labels.iter().enumerate() {
        let center = egui::pos2(
            rect.left() + segment_width * (index as f32 + 0.5),
            rect.center().y,
        );
        ui.painter().text(
            center,
            Align2::CENTER_CENTER,
            *label,
            FontId::proportional(12.5),
            if selected == Some(index) {
                c.accent
            } else {
                c.text_secondary
            },
        );
    }

    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if response.clicked() {
        response.hover_pos().map(|pointer| {
            (((pointer.x - rect.left()) / segment_width).floor() as usize)
                .min(labels.len() - 1)
        })
    } else {
        None
    }
}

pub fn number_field(
    ui: &mut Ui,
    c: &Colors,
    value: &mut i64,
    range: RangeInclusive<i64>,
    suffix: &str,
    width: f32,
) -> bool {
    let mut changed = false;
    egui::Frame::NONE
        .fill(c.control_bg)
        .stroke(Stroke::new(1.0_f32, c.border))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            changed = ui
                .add_sized(
                    Vec2::new(width, 18.0),
                    egui::DragValue::new(value)
                        .range(range)
                        .speed(1.0)
                        .suffix(suffix),
                )
                .changed();
        });
    changed
}

pub fn decimal_field(
    ui: &mut Ui,
    c: &Colors,
    value: &mut f64,
    range: RangeInclusive<f64>,
    width: f32,
) -> bool {
    let mut changed = false;
    egui::Frame::NONE
        .fill(c.control_bg)
        .stroke(Stroke::new(1.0_f32, c.border))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            changed = ui
                .add_sized(
                    Vec2::new(width, 18.0),
                    egui::DragValue::new(value)
                        .range(range)
                        .speed(0.01)
                        .max_decimals(3),
                )
                .changed();
        });
    changed
}

pub fn text_field(
    ui: &mut Ui,
    c: &Colors,
    text: &mut String,
    hint: &str,
    width: f32,
) -> Response {
    let mut response = None;
    egui::Frame::NONE
        .fill(c.control_bg)
        .stroke(Stroke::new(1.0_f32, c.border))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(8, 5))
        .show(ui, |ui| {
            response = Some(ui.add(
                egui::TextEdit::singleline(text)
                    .hint_text(hint)
                    .desired_width(width)
                    .frame(false)
                    .text_color(c.text),
            ));
        });
    response.expect("text field response")
}

pub fn pill(ui: &mut Ui, c: &Colors, text: &str, fg: Color32, bg: Color32) {
    let _ = c;
    egui::Frame::NONE
        .fill(bg)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).strong().color(fg));
        });
}

pub fn status_dot(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(10.0, 10.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.0, color);
}

pub fn slider_i32(
    ui: &mut Ui,
    c: &Colors,
    value: &mut i32,
    range: RangeInclusive<i32>,
    step: i32,
) -> bool {
    let (rect, mut response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), Sense::click_and_drag());
    let min = *range.start() as f32;
    let max = *range.end() as f32;
    let inset = 8.0;

    let track = egui::Rect::from_center_size(
        rect.center(),
        Vec2::new(rect.width() - inset * 2.0, 6.0),
    );
    ui.painter()
        .rect_filled(track, CornerRadius::same(3), c.switch_off);

    let fraction = ((*value as f32 - min) / (max - min)).clamp(0.0, 1.0);
    let knob_x = track.left() + track.width() * fraction;
    let filled = egui::Rect::from_min_max(
        track.min,
        egui::pos2(knob_x.max(track.left()), track.max.y),
    );
    ui.painter()
        .rect_filled(filled, CornerRadius::same(3), c.accent);

    let knob = egui::pos2(knob_x, rect.center().y);
    ui.painter().circle_filled(knob, 10.0, Color32::WHITE);
    ui.painter()
        .circle_stroke(knob, 10.0, Stroke::new(1.0_f32, Color32::from_black_alpha(45)));

    if response.dragged() || response.clicked() {
        if let Some(pointer) = response.interact_pointer_pos() {
            let fraction = ((pointer.x - track.left()) / track.width()).clamp(0.0, 1.0);
            let raw = min + (max - min) * fraction;
            let step = step.max(1) as f32;
            let snapped = (raw / step).round() * step;
            let new_value = (snapped as i32).clamp(*range.start(), *range.end());
            if new_value != *value {
                *value = new_value;
                response.mark_changed();
            }
        }
    }

    response.on_hover_cursor(CursorIcon::PointingHand).changed()
}

pub fn progress_bar(ui: &mut Ui, c: &Colors, fraction: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 10.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(5), c.switch_off);
    let fraction = fraction.clamp(0.0, 1.0);
    if fraction > 0.0 {
        let mut fill = rect;
        fill.set_width(rect.width() * fraction);
        ui.painter()
            .rect_filled(fill, CornerRadius::same(5), color);
    }
}

pub fn nav_row(ui: &mut Ui, c: &Colors, label: &str, selected: bool) -> bool {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 38.0), Sense::click());

    if selected {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(8), c.nav_active_bg);
        ui.painter().rect_filled(
            egui::Rect::from_center_size(
                egui::pos2(rect.left() + 8.0, rect.center().y),
                Vec2::new(3.0, 16.0),
            ),
            CornerRadius::same(2),
            c.accent,
        );
    } else if response.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(8), c.control_hover);
    }

    ui.painter().text(
        egui::pos2(rect.left() + 18.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.5),
        if selected { c.accent } else { c.text_secondary },
    );

    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

pub fn format_config_text(cfg: &Value) -> String {
    match cfg.get("type").and_then(Value::as_str).unwrap_or("default") {
        "default" => "Predefinito di sistema".into(),
        "mouse_remap" => {
            let target = cfg
                .get("target_button")
                .and_then(Value::as_str)
                .unwrap_or("left");
            let mut chars = target.chars();
            let label = match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            };
            format!("Click {label}")
        }
        "key_combo" => {
            let keys = cfg
                .get("keys")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join("+")
                })
                .unwrap_or_default();
            let label = cfg.get("label").and_then(Value::as_str).unwrap_or(&keys);
            format!("Tasti: {label}")
        }
        "rapid_fire" => {
            let target = cfg
                .get("target_button")
                .and_then(Value::as_str)
                .unwrap_or("left");
            let interval = cfg.get("interval_ms").and_then(Value::as_i64).unwrap_or(40);
            format!("Rapid-Fire ({target}, {interval} ms)")
        }
        "macro" => format!(
            "Macro: '{}'",
            cfg.get("macro_name").and_then(Value::as_str).unwrap_or("")
        ),
        "dpi_cycle" => "Cambia profilo DPI".into(),
        _ => "Non configurato".into(),
    }
}

pub fn step_type_text(step: &Value) -> String {
    step.get("type")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

pub fn step_detail_text(step: &Value) -> String {
    let step_type = step.get("type").and_then(Value::as_str).unwrap_or("");
    match step_type {
        "mouse_down" | "mouse_up" => format!(
            "Tasto: {} ({}, {})",
            step.get("button").and_then(Value::as_str).unwrap_or(""),
            step.get("x").and_then(Value::as_i64).unwrap_or(0),
            step.get("y").and_then(Value::as_i64).unwrap_or(0)
        ),
        "mouse_move" => format!(
            "Posizione: ({}, {})",
            step.get("x").and_then(Value::as_i64).unwrap_or(0),
            step.get("y").and_then(Value::as_i64).unwrap_or(0)
        ),
        "mouse_wheel" => format!(
            "Scroll: {}",
            step.get("delta").and_then(Value::as_i64).unwrap_or(0)
        ),
        "key_down" | "key_up" => format!(
            "Tasto: {}",
            step.get("key")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_uppercase()
        ),
        _ => String::new(),
    }
}

