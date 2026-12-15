//! Select a discesa: trigger 36px, menu in overlay con ombra media.

#![allow(dead_code)] // transitorio: le schermate arrivano al passo 4

use crate::ui::icons::{self, Icon};
use crate::ui::theme::Theme;
use crate::ui::tokens;
use crate::ui::widgets::foundation::focus_ring;
use eframe::egui::{
    self, Align2, CornerRadius, Key, Margin, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
};

pub struct Select<'a, T> {
    id: &'a str,
    options: &'a [(T, &'a str)],
    selected: Option<T>,
    width: f32,
}

pub struct SelectResponse<T> {
    pub selected: Option<T>,
    pub changed: bool,
}

impl<'a, T: Copy + PartialEq> Select<'a, T> {
    pub fn new(id: &'a str, options: &'a [(T, &'a str)], selected: Option<T>) -> Self {
        Select {
            id,
            options,
            selected,
            width: 160.0,
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn show(self, ui: &mut Ui, theme: &Theme) -> SelectResponse<T> {
        let trigger_id = ui.make_persistent_id(self.id);
        let open_id = trigger_id.with("open");
        let mut open = ui
            .ctx()
            .data(|data| data.get_temp::<bool>(open_id))
            .unwrap_or(false);
        let mut selected = self.selected;
        let mut changed = false;

        let (rect, response) = ui.allocate_exact_size(
            Vec2::new(self.width, tokens::BUTTON_H),
            Sense::click(),
        );
        if response.clicked() {
            open = !open;
            ui.ctx().data_mut(|data| data.insert_temp(open_id, open));
        }

        let radius = CornerRadius::same(tokens::RADIUS_MD as u8);
        let hovered = response.hovered();
        ui.painter().rect_filled(rect, radius, theme.control);
        let border = if response.has_focus() {
            theme.accent
        } else if hovered || open {
            theme.accent
        } else {
            theme.border_active
        };
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(tokens::BORDER_W, border),
            StrokeKind::Inside,
        );
        if response.has_focus() {
            focus_ring(ui.painter(), rect, tokens::RADIUS_MD as u8, theme.accent);
        }

        let label = selected
            .and_then(|value| {
                self.options
                    .iter()
                    .find(|(item, _)| *item == value)
                    .map(|(_, label)| *label)
            })
            .unwrap_or("—");
        ui.painter().text(
            egui::pos2(rect.left() + tokens::SPACE_3, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            egui::FontId::new(tokens::font::BODY_SIZE, egui::FontFamily::Proportional),
            theme.text_primary,
        );
        icons::paint(
            ui.painter(),
            egui::Rect::from_center_size(
                egui::pos2(
                    rect.right() - tokens::SPACE_3 - tokens::ICON_INLINE * 0.5,
                    rect.center().y,
                ),
                Vec2::splat(tokens::ICON_INLINE),
            ),
            if open { Icon::ChevronUp } else { Icon::ChevronDown },
            theme.text_secondary,
        );

        if open {
            let pos = rect.left_bottom() + Vec2::new(0.0, tokens::SPACE_1);

            let menu = egui::Area::new(trigger_id.with("menu"))
                .order(egui::Order::Foreground)
                .fixed_pos(pos)
                .show(ui.ctx(), |ui| {
                    egui::Frame::NONE
                        .fill(theme.elevated)
                        .stroke(Stroke::new(tokens::BORDER_W, theme.border_subtle))
                        .corner_radius(CornerRadius::same(tokens::RADIUS_MD as u8))
                        .inner_margin(Margin::same(tokens::SPACE_1 as i8))
                        .show(ui, |ui| {
                            ui.set_width(self.width - tokens::SPACE_2);
                            let mut chosen = None;
                            for (value, label) in self.options {
                                let (row, row_response) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), tokens::MENU_ROW_H),
                                    Sense::click(),
                                );
                                if row_response.hovered() {
                                    ui.painter().rect_filled(
                                        row,
                                        CornerRadius::same(tokens::RADIUS_SM as u8),
                                        theme.surface,
                                    );
                                }
                                ui.painter().text(
                                    egui::pos2(row.left() + tokens::SPACE_2, row.center().y),
                                    Align2::LEFT_CENTER,
                                    *label,
                                    egui::FontId::new(
                                        tokens::font::BODY_SIZE,
                                        egui::FontFamily::Proportional,
                                    ),
                                    if selected == Some(*value) {
                                        theme.text_primary
                                    } else {
                                        theme.text_secondary
                                    },
                                );
                                if selected == Some(*value) {
                                    icons::paint(
                                        ui.painter(),
                                        egui::Rect::from_center_size(
                                            egui::pos2(
                                                row.right() - tokens::SPACE_2 - 8.0,
                                                row.center().y,
                                            ),
                                            Vec2::splat(tokens::ICON_INLINE),
                                        ),
                                        Icon::Check,
                                        theme.accent,
                                    );
                                }
                                if row_response.clicked() {
                                    chosen = Some(*value);
                                }
                            }
                            chosen
                        })
                        .inner
                });
            let menu_rect = menu.response.rect;

            if let Some(value) = menu.inner {
                if selected != Some(value) {
                    selected = Some(value);
                    changed = true;
                }
                open = false;
            }
            if ui.input(|input| input.key_pressed(Key::Escape)) {
                open = false;
            }
            if ui.input(|input| input.pointer.any_click()) {
                if let Some(pointer) = ui.ctx().pointer_latest_pos() {
                    if !menu_rect.contains(pointer) && !rect.contains(pointer) {
                        open = false;
                    }
                }
            }
            ui.ctx().data_mut(|data| data.insert_temp(open_id, open));
        }

        let response: Response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        let _ = response;

        SelectResponse { selected, changed }
    }
}
