//! Slider calibrato con tick reali, valore monospaziato e modifica inline.

use crate::ui::theme::{self, tokens, Theme};
use eframe::egui::{
    self, Align, Align2, CornerRadius, CursorIcon, Key, Rect, Response, Sense, Stroke, StrokeKind,
    Ui, Vec2,
};

pub struct PrecisionSlider<'a> {
    id: &'a str,
    value: i32,
    min: i32,
    max: i32,
    step: i32,
    fine_step: i32,
    default_value: i32,
    unit: &'a str,
    dirty: bool,
    syncing: bool,
    enabled: bool,
}

pub struct SliderResponse {
    /// Risposta del binario: pronta per menu contestuali e tooltip.
    #[allow(dead_code)]
    pub response: Response,
    pub value: i32,
    pub changed: bool,
}

fn snap(raw: i32, step: i32, min: i32, max: i32) -> i32 {
    let step = step.max(1);
    let snapped = ((raw as f32 / step as f32).round() * step as f32) as i32;
    snapped.clamp(min, max)
}

impl<'a> PrecisionSlider<'a> {
    pub fn new(id: &'a str, value: i32, min: i32, max: i32) -> Self {
        let value = value.clamp(min, max);
        PrecisionSlider {
            id,
            value,
            min,
            max,
            step: 50,
            fine_step: 10,
            default_value: value,
            unit: "",
            dirty: false,
            syncing: false,
            enabled: true,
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

    /// Unità fisica mostrata dopo il numero (es. "DPI", "Hz", "%").
    pub fn unit(mut self, unit: &'a str) -> Self {
        self.unit = unit;
        self
    }

    pub fn dirty(mut self, dirty: bool) -> Self {
        self.dirty = dirty;
        self
    }

    /// Blocca gli input mentre il valore viene scritto sul dispositivo.
    pub fn syncing(mut self, syncing: bool) -> Self {
        self.syncing = syncing;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn show(self, ui: &mut Ui, theme: &Theme) -> SliderResponse {
        let id = ui.make_persistent_id(self.id);
        let track_id = id.with("track");
        let readout_id = id.with("readout");
        let edit_id = id.with("edit");
        let buffer_id = id.with("buffer");

        let (row_rect, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), tokens::SLIDER_H),
            Sense::hover(),
        );
        let readout_rect = Rect::from_min_size(
            egui::pos2(
                row_rect.right() - tokens::READOUT_W,
                row_rect.center().y - tokens::CONTROL_H * 0.5,
            ),
            Vec2::new(tokens::READOUT_W, tokens::CONTROL_H),
        );
        let track_area = Rect::from_min_max(
            row_rect.left_top(),
            egui::pos2(readout_rect.left() - tokens::LABEL_GAP, row_rect.bottom()),
        );
        let track_rect = Rect::from_center_size(
            egui::pos2(track_area.center().x, row_rect.center().y),
            Vec2::new(track_area.width().max(1.0), tokens::TRACK_H),
        );

        let interactive = self.enabled && !self.syncing;
        let track_response = ui.interact(
            track_area,
            track_id,
            if interactive {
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

        if interactive {
            if track_response.dragged() || track_response.clicked() {
                if let Some(pointer) = track_response.interact_pointer_pos() {
                    let fraction =
                        ((pointer.x - track_rect.left()) / track_rect.width()).clamp(0.0, 1.0);
                    let raw = (self.min as f32 + span as f32 * fraction) as i32;
                    let next = snap(raw, self.step, self.min, self.max);
                    if next != value {
                        value = next;
                        changed = true;
                    }
                }
            }

            if track_response.hovered() {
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

            if track_response.has_focus() {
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

            if track_response.double_clicked() {
                let next = self.default_value.clamp(self.min, self.max);
                if next != value {
                    value = next;
                    changed = true;
                }
            }
        }

        // --- Pista e tick -------------------------------------------------
        let radius = CornerRadius::same(tokens::RADIUS_SM as u8);
        ui.painter().rect_filled(track_rect, radius, theme.control);

        let fraction = ((value - self.min) as f32 / span as f32).clamp(0.0, 1.0);
        let knob_x = track_rect.left() + track_rect.width() * fraction;
        if self.enabled {
            let filled = Rect::from_min_max(track_rect.min, egui::pos2(knob_x, track_rect.max.y));
            ui.painter().rect_filled(filled, radius, theme.accent);
        }

        let tick_count = ((self.max - self.min) / self.step.max(1)).clamp(1, 40);
        let tick_top = track_rect.bottom() + tokens::GAP_ROW * 0.5;
        for index in 0..=tick_count {
            let t = index as f32 / tick_count as f32;
            let x = egui::lerp(track_rect.left()..=track_rect.right(), t);
            let stroke = if self.enabled {
                theme.text_muted
            } else {
                theme.border_subtle
            };
            ui.painter().line_segment(
                [egui::pos2(x, tick_top), egui::pos2(x, tick_top + tokens::TICK_H)],
                Stroke::new(tokens::BORDER_WIDTH, stroke),
            );
        }

        let knob = Rect::from_center_size(
            egui::pos2(knob_x, track_rect.center().y),
            Vec2::new(tokens::KNOB_W, tokens::CONTROL_H * 0.55),
        );
        let knob_color = if self.enabled {
            theme.text_primary
        } else {
            theme.text_muted
        };
        ui.painter().rect_filled(knob, radius, knob_color);

        if track_response.has_focus() {
            ui.painter().rect_stroke(
                track_area,
                radius,
                Stroke::new(tokens::FOCUS_WIDTH, theme.border_focus),
                StrokeKind::Inside,
            );
        }

        // --- Riquadro del valore -----------------------------------------
        ui.painter().rect(
            readout_rect,
            radius,
            theme.control,
            Stroke::new(tokens::BORDER_WIDTH, theme.border_subtle),
            StrokeKind::Inside,
        );

        let editing = interactive && ui.memory(|memory| memory.has_focus(edit_id));
        if editing {
            let mut buffer = ui
                .data_mut(|data| data.get_temp::<String>(buffer_id))
                .unwrap_or_else(|| value.to_string());
            let inner = readout_rect.shrink2(Vec2::new(
                tokens::GAP_ROW * 0.5,
                (tokens::CONTROL_H - tokens::SIZE_NUMERIC * 1.5) * 0.5,
            ));
            let edit_response = ui.put(
                inner,
                egui::TextEdit::singleline(&mut buffer)
                    .id(edit_id)
                    .font(theme::font_numeric(tokens::SIZE_NUMERIC))
                    .horizontal_align(Align::RIGHT)
                    .frame(false)
                    .text_color(theme.text_primary),
            );

            let enter = ui.input(|input| input.key_pressed(Key::Enter));
            let escape = ui.input(|input| input.key_pressed(Key::Escape));
            if escape {
                ui.memory_mut(|memory| memory.surrender_focus(edit_id));
            } else if enter || edit_response.lost_focus() {
                if let Ok(parsed) = buffer.trim().parse::<i32>() {
                    let next = snap(parsed, self.step, self.min, self.max);
                    if next != value {
                        value = next;
                        changed = true;
                    }
                }
                ui.memory_mut(|memory| memory.surrender_focus(edit_id));
            }
            ui.data_mut(|data| data.insert_temp(buffer_id, buffer));
        } else {
            let readout_response = ui.interact(
                readout_rect,
                readout_id,
                if interactive {
                    Sense::click()
                } else {
                    Sense::hover()
                },
            );

            let (text, color) = if self.syncing {
                ("WRITING".to_string(), theme.dirty)
            } else if self.unit.is_empty() {
                (value.to_string(), theme.text_primary)
            } else {
                (format!("{value} {}", self.unit), theme.text_primary)
            };
            ui.painter().text(
                egui::pos2(readout_rect.right() - tokens::GAP_ROW * 0.5, readout_rect.center().y),
                Align2::RIGHT_CENTER,
                text,
                theme::font_numeric(tokens::SIZE_NUMERIC),
                color,
            );

            if interactive && readout_response.double_clicked() {
                let next = self.default_value.clamp(self.min, self.max);
                if next != value {
                    value = next;
                    changed = true;
                }
            } else if interactive && readout_response.clicked() {
                ui.data_mut(|data| data.insert_temp(buffer_id, value.to_string()));
                ui.memory_mut(|memory| memory.request_focus(edit_id));
            }
        }

        if self.dirty {
            ui.painter().circle_filled(
                egui::pos2(
                    readout_rect.left() - tokens::GAP_ROW * 0.6,
                    readout_rect.center().y,
                ),
                tokens::DIRTY_DOT * 0.5,
                theme.dirty,
            );
        }

        let response = if interactive {
            track_response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            track_response
        };

        SliderResponse {
            response,
            value,
            changed,
        }
    }
}
