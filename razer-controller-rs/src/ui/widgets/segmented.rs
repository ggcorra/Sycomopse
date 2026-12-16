//! Controllo segmentato: segmenti uguali, cursore netto sul segmento attivo.

use crate::ui::theme::{self, Theme};
use crate::ui::tokens;
use crate::ui::widgets::foundation::focus_ring;
use eframe::egui::{
    self, Align2, CornerRadius, CursorIcon, FontId, Key, Sense, Stroke, Ui, Vec2,
};

pub struct SegmentedControl<'a, T> {
    id: &'a str,
    options: &'a [(T, &'a str)],
    selected: Option<T>,
    mono: bool,
}

pub struct SegmentedResponse<T> {
    pub selected: Option<T>,
    pub changed: bool,
}

impl<'a, T: Copy + PartialEq> SegmentedControl<'a, T> {
    pub fn new(id: &'a str, options: &'a [(T, &'a str)], selected: Option<T>) -> Self {
        SegmentedControl {
            id,
            options,
            selected,
            mono: false,
        }
    }

    /// Usa JetBrains Mono per valori numerici (DPI, Hz).
    pub fn mono(mut self, mono: bool) -> Self {
        self.mono = mono;
        self
    }

    pub fn show(self, ui: &mut Ui, theme: &Theme) -> SegmentedResponse<T> {
        let mut selected = self.selected;
        let mut changed = false;

        if self.options.is_empty() {
            return SegmentedResponse { selected, changed };
        }

        let (rect, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), tokens::SEGMENT_H),
            Sense::hover(),
        );
        let response = ui.interact(rect, ui.make_persistent_id(self.id), Sense::click());
        let radius = CornerRadius::same(tokens::RADIUS_CONTROL as u8);

        ui.painter().rect_filled(rect, radius, theme.control);
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(tokens::BORDER_W, theme.border_subtle),
            egui::StrokeKind::Inside,
        );

        let count = self.options.len();
        let inner = rect.shrink(tokens::SEGMENT_INSET);
        let segment_width = inner.width() / count as f32;
        let hovered_index = response.hover_pos().map(|pointer| {
            (((pointer.x - inner.left()) / segment_width).floor() as isize)
                .clamp(0, count as isize - 1) as usize
        });

        if response.has_focus() {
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

        if response.clicked() {
            if let Some(index) = hovered_index {
                let value = self.options[index].0;
                if selected != Some(value) {
                    selected = Some(value);
                    changed = true;
                }
            }
        }

        let selected_index = selected
            .and_then(|value| self.options.iter().position(|(item, _)| *item == value));
        if let Some(index) = selected_index {
            let thumb_id = ui.make_persistent_id((self.id, "thumb"));
            let target = index as f32;
            let animated = if theme::reduced_motion() {
                target
            } else {
                ui.ctx().animate_value_with_time(
                    thumb_id,
                    target,
                    tokens::motion::SNAP,
                )
            }
            .clamp(0.0, (count - 1) as f32);
            let thumb = egui::Rect::from_min_size(
                egui::pos2(inner.left() + segment_width * animated, inner.top()),
                Vec2::new(segment_width, inner.height()),
            );
            ui.painter().rect_filled(thumb, CornerRadius::ZERO, theme.accent);
        }

        let font = if self.mono {
            theme::font_numeric(tokens::font::LABEL_SIZE)
        } else {
            FontId::new(tokens::font::LABEL_SIZE, theme::family_medium())
        };
        for (index, (value, label)) in self.options.iter().enumerate() {
            let seg = egui::Rect::from_min_size(
                egui::pos2(inner.left() + segment_width * index as f32, inner.top()),
                Vec2::new(segment_width, inner.height()),
            );
            let is_selected = selected == Some(*value);
            let color = if is_selected {
                theme.text_on_accent
            } else if hovered_index == Some(index) {
                theme.text_primary
            } else {
                theme.text_secondary
            };
            ui.painter().text(
                seg.center(),
                Align2::CENTER_CENTER,
                *label,
                font.clone(),
                color,
            );
        }

        if response.has_focus() {
            focus_ring(ui.painter(), rect, tokens::RADIUS_CONTROL as u8, theme.accent);
        }

        response.on_hover_cursor(CursorIcon::PointingHand);

        SegmentedResponse { selected, changed }
    }
}
