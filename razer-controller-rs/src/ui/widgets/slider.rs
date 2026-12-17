//! Slider a larghezza piena: binario sottile, cursore rettangolare, min/max mono.

use crate::ui::theme::{self, Theme};
use crate::ui::tokens;
use crate::ui::widgets::foundation::focus_ring;
use eframe::egui::{
    self, Align2, CornerRadius, CursorIcon, Key, Rect, Sense, Stroke, Ui, Vec2,
};

pub struct Slider<'a> {
    id: &'a str,
    value: i32,
    min: i32,
    max: i32,
    step: i32,
    fine_step: i32,
    default_value: i32,
    unit: &'a str,
    enabled: bool,
    ticks: bool,
}

pub struct SliderResponse {
    pub value: i32,
    pub changed: bool,
}

impl<'a> Slider<'a> {
    pub fn new(id: &'a str, value: i32, min: i32, max: i32) -> Self {
        Slider {
            id,
            value: value.clamp(min, max),
            min,
            max,
            step: 1,
            fine_step: 1,
            default_value: value.clamp(min, max),
            unit: "",
            enabled: true,
            ticks: false,
        }
    }

    pub fn step(mut self, step: i32) -> Self {
        self.step = step.max(1);
        self
    }

    pub fn fine_step(mut self, step: i32) -> Self {
        self.fine_step = step.max(1);
        self
    }

    pub fn default_value(mut self, value: i32) -> Self {
        self.default_value = value;
        self
    }

    pub fn unit(mut self, unit: &'a str) -> Self {
        self.unit = unit;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Mostra una tacca per ogni valore del passo.
    pub fn ticks(mut self, ticks: bool) -> Self {
        self.ticks = ticks;
        self
    }

    pub fn show(self, ui: &mut Ui, theme: &Theme) -> SliderResponse {
        let id = ui.make_persistent_id(self.id);
        let (rect, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), tokens::SLIDER_H),
            Sense::hover(),
        );
        let track_y = rect.top() + tokens::SPACE_2 + tokens::SLIDER_TRACK_H * 0.5;
        let track = Rect::from_min_max(
            egui::pos2(rect.left(), track_y - tokens::SLIDER_TRACK_H * 0.5),
            egui::pos2(rect.right(), track_y + tokens::SLIDER_TRACK_H * 0.5),
        );
        let hit_rect = Rect::from_min_max(
            rect.left_top(),
            egui::pos2(rect.right(), track_y + tokens::SPACE_3),
        );
        let response = ui.interact(
            hit_rect,
            id.with("hit"),
            if self.enabled {
                Sense::click_and_drag()
            } else {
                Sense::hover()
            },
        );

        let mut value = self.value.clamp(self.min, self.max);
        let mut changed = false;
        let span = (self.max - self.min).max(1);
        let shift = ui.input(|input| input.modifiers.shift);
        let step = if shift { self.fine_step } else { self.step };

        if self.enabled {
            if response.dragged() || response.clicked() {
                if let Some(pointer) = response.interact_pointer_pos() {
                    let fraction =
                        ((pointer.x - track.left()) / track.width()).clamp(0.0, 1.0);
                    let raw = (self.min as f32 + span as f32 * fraction) as i32;
                    let next = snap(raw, self.step, self.min, self.max);
                    if next != value {
                        value = next;
                        changed = true;
                    }
                }
            }
            if response.clicked() {
                ui.memory_mut(|memory| memory.request_focus(response.id));
            }
            if response.hovered() {
                let scroll = ui.input(|input| input.smooth_scroll_delta.y);
                if scroll.abs() > 0.0 {
                    let delta = if scroll > 0.0 { step } else { -step };
                    let next = (value + delta).clamp(self.min, self.max);
                    if next != value {
                        value = next;
                        changed = true;
                    }
                }
            }
            if response.has_focus() {
                let delta = ui.input(|input| {
                    if input.key_pressed(Key::ArrowRight) || input.key_pressed(Key::ArrowUp) {
                        step
                    } else if input.key_pressed(Key::ArrowLeft)
                        || input.key_pressed(Key::ArrowDown)
                    {
                        -step
                    } else {
                        0
                    }
                });
                if delta != 0 {
                    let next = (value + delta).clamp(self.min, self.max);
                    if next != value {
                        value = next;
                        changed = true;
                    }
                }
            }
            if response.double_clicked() {
                let next = self.default_value.clamp(self.min, self.max);
                if next != value {
                    value = next;
                    changed = true;
                }
            }
        }

        let painter = ui.painter().clone();
        let track_color = theme.border_subtle;
        let fill_color = if self.enabled {
            theme.accent
        } else {
            theme.text_muted
        };

        painter.rect_filled(track, CornerRadius::ZERO, track_color);
        let fraction = ((value - self.min) as f32 / span as f32).clamp(0.0, 1.0);
        let knob_x = track.left() + track.width() * fraction;
        let filled = Rect::from_min_max(track.min, egui::pos2(knob_x, track.max.y));
        painter.rect_filled(filled, CornerRadius::ZERO, fill_color);

        if self.ticks {
            let tick_half = tokens::SPACE_1 + 1.0;
            let mut tick = self.min;
            let mut count = 0;
            while tick <= self.max && count < 64 {
                let tick_fraction =
                    ((tick - self.min) as f32 / span as f32).clamp(0.0, 1.0);
                let x = track.left() + track.width() * tick_fraction;
                let color = if x <= knob_x {
                    theme.text_on_accent
                } else {
                    theme.text_muted
                };
                painter.line_segment(
                    [
                        egui::pos2(x, track.center().y - tick_half),
                        egui::pos2(x, track.center().y + tick_half),
                    ],
                    Stroke::new(tokens::BORDER_W, color),
                );
                tick += self.step.max(1);
                count += 1;
            }
        }

        let thumb = Rect::from_center_size(
            egui::pos2(knob_x, track.center().y),
            Vec2::new(tokens::SLIDER_THUMB_W, tokens::SLIDER_THUMB_H),
        );
        painter.rect_filled(thumb, CornerRadius::ZERO, fill_color);
        if self.enabled {
            painter.line_segment(
                [
                    egui::pos2(thumb.center().x, thumb.center().y - tokens::SPACE_1),
                    egui::pos2(thumb.center().x, thumb.center().y + tokens::SPACE_1),
                ],
                Stroke::new(tokens::BORDER_W, theme.text_on_accent),
            );
        }

        if self.enabled && response.has_focus() {
            focus_ring(&painter, rect, tokens::RADIUS_CONTROL as u8, theme.accent);
        }

        let font = theme::font_mono(tokens::font::OVERLINE_SIZE);
        let min_text = if self.unit.is_empty() {
            self.min.to_string()
        } else {
            format!("{} {}", self.min, self.unit)
        };
        let max_text = if self.unit.is_empty() {
            self.max.to_string()
        } else {
            format!("{} {}", self.max, self.unit)
        };
        painter.text(
            egui::pos2(rect.left(), rect.bottom() - tokens::SPACE_1),
            Align2::LEFT_BOTTOM,
            min_text,
            font.clone(),
            theme.text_muted,
        );
        painter.text(
            egui::pos2(rect.right(), rect.bottom() - tokens::SPACE_1),
            Align2::RIGHT_BOTTOM,
            max_text,
            font,
            theme.text_muted,
        );

        if self.enabled {
            response.on_hover_cursor(CursorIcon::PointingHand);
        }

        SliderResponse { value, changed }
    }
}

fn snap(raw: i32, step: i32, min: i32, max: i32) -> i32 {
    let step = step.max(1);
    let snapped = ((raw as f32 / step as f32).round() * step as f32) as i32;
    snapped.clamp(min, max)
}
