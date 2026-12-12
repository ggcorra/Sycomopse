//! Controllo segmentato per enum hardware discrete (polling, LOD, profili).

use crate::ui::theme::{self, tokens, Theme};
use eframe::egui::{
    self, Align2, CornerRadius, CursorIcon, Key, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
};

pub struct SegmentedControl<'a, T> {
    id: &'a str,
    options: &'a [(T, &'a str)],
    selected: Option<T>,
    enabled: bool,
}

pub struct SegmentedResponse<T> {
    /// Risposta del contenitore: pronta per tooltip e menu contestuali.
    #[allow(dead_code)]
    pub response: Response,
    pub selected: Option<T>,
    pub changed: bool,
}

impl<'a, T: Copy + PartialEq> SegmentedControl<'a, T> {
    pub fn new(id: &'a str, options: &'a [(T, &'a str)], selected: Option<T>) -> Self {
        SegmentedControl {
            id,
            options,
            selected,
            enabled: true,
        }
    }

    /// Stato disabilitato del design system: pronto per i controlli bloccati.
    #[allow(dead_code)]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn show(self, ui: &mut Ui, theme: &Theme) -> SegmentedResponse<T> {
        let mut selected = self.selected;
        let mut changed = false;

        if self.options.is_empty() {
            let (_rect, response) = ui.allocate_exact_size(Vec2::ZERO, Sense::hover());
            return SegmentedResponse {
                response,
                selected,
                changed,
            };
        }

        let width = ui.available_width();
        let height = tokens::CONTROL_H;
        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        let response = ui.interact(rect, ui.make_persistent_id(self.id), sense);
        let radius = CornerRadius::same(tokens::RADIUS_SM as u8);

        // Stato 6: disabilitato.
        let frame_fill = theme.control;
        ui.painter()
            .rect(rect, radius, frame_fill, Stroke::NONE, StrokeKind::Inside);
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(tokens::BORDER_WIDTH, theme.border_subtle),
            StrokeKind::Inside,
        );

        let count = self.options.len();
        let segment_width = rect.width() / count as f32;
        let hovered_index = response.hover_pos().map(|pointer| {
            (((pointer.x - rect.left()) / segment_width).floor() as isize)
                .clamp(0, count as isize - 1) as usize
        });

        // Tastiera: frecce per cambiare segmento quando il controllo ha il fuoco.
        if self.enabled && response.has_focus() {
            let delta = ui.input(|input| {
                if input.key_pressed(Key::ArrowRight) || input.key_pressed(Key::ArrowDown) {
                    1
                } else if input.key_pressed(Key::ArrowLeft) || input.key_pressed(Key::ArrowUp) {
                    -1
                } else {
                    0
                }
            });
            if delta != 0 {
                let current = selected
                    .and_then(|value| self.options.iter().position(|(item, _)| *item == value))
                    .unwrap_or(0) as isize;
                let next = (current + delta).rem_euclid(count as isize) as usize;
                selected = Some(self.options[next].0);
                changed = true;
            }
        }

        // Mouse: click sul segmento.
        if self.enabled && response.clicked() {
            if let Some(index) = hovered_index {
                let value = self.options[index].0;
                if selected != Some(value) {
                    selected = Some(value);
                    changed = true;
                }
            }
        }

        for (index, (value, label)) in self.options.iter().enumerate() {
            let seg_rect = egui::Rect::from_min_size(
                egui::pos2(rect.left() + segment_width * index as f32, rect.top()),
                Vec2::new(segment_width, rect.height()),
            );
            let is_selected = selected == Some(*value);
            let is_hovered = self.enabled && hovered_index == Some(index) && !is_selected;

            if is_selected {
                let thumb = seg_rect.shrink(tokens::BORDER_WIDTH);
                ui.painter()
                    .rect(thumb, radius, theme.elevated, Stroke::NONE, StrokeKind::Inside);
                ui.painter().rect_stroke(
                    thumb,
                    radius,
                    Stroke::new(tokens::BORDER_WIDTH, theme.border_active),
                    StrokeKind::Inside,
                );
                // Indicatore hardware: barra dell'accento sotto il segmento attivo.
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(
                        egui::pos2(thumb.left(), thumb.bottom() - tokens::RADIUS_SM),
                        Vec2::new(thumb.width(), tokens::RADIUS_SM),
                    ),
                    CornerRadius::ZERO,
                    theme.accent,
                );
            } else if is_hovered {
                ui.painter().rect_filled(
                    seg_rect.shrink(tokens::BORDER_WIDTH),
                    radius,
                    theme.control,
                );
            }

            let text_color = if !self.enabled {
                theme.text_muted
            } else if is_selected {
                theme.text_primary
            } else {
                theme.text_secondary
            };
            ui.painter().text(
                seg_rect.center(),
                Align2::CENTER_CENTER,
                *label,
                theme::font_numeric(tokens::SIZE_SMALL),
                text_color,
            );
        }

        // Stato 4: fuoco da tastiera.
        if self.enabled && response.has_focus() {
            ui.painter().rect_stroke(
                rect,
                radius,
                Stroke::new(tokens::FOCUS_WIDTH, theme.border_focus),
                StrokeKind::Inside,
            );
        }
        let response = if self.enabled {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        };

        SegmentedResponse {
            response,
            selected,
            changed,
        }
    }
}
