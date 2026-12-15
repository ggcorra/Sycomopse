//! Bottone con cinque varianti, tre taglie e tutti gli stati di interazione.

#![allow(dead_code)] // transitorio: le schermate arrivano al passo 4

use crate::ui::icons::{self, Icon};
use crate::ui::theme::{self, Theme};
use crate::ui::tokens;
use crate::ui::widgets::foundation::focus_ring;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
    Widget,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Size {
    Small,
    Medium,
    Large,
}

impl Size {
    fn height(self) -> f32 {
        match self {
            Size::Small => tokens::BUTTON_SM_H,
            Size::Medium => tokens::BUTTON_H,
            Size::Large => tokens::BUTTON_LG_H,
        }
    }
}

pub struct Button<'a> {
    label: &'a str,
    icon: Option<Icon>,
    variant: Variant,
    size: Size,
    enabled: bool,
}

impl<'a> Button<'a> {
    fn new(label: &'a str, variant: Variant) -> Self {
        Button {
            label,
            icon: None,
            variant,
            size: Size::Medium,
            enabled: true,
        }
    }

    pub fn primary(label: &'a str) -> Self {
        Self::new(label, Variant::Primary)
    }

    pub fn secondary(label: &'a str) -> Self {
        Self::new(label, Variant::Secondary)
    }

    pub fn ghost(label: &'a str) -> Self {
        Self::new(label, Variant::Ghost)
    }

    pub fn danger(label: &'a str) -> Self {
        Self::new(label, Variant::Danger)
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    fn colors(&self, theme: &Theme, hovered: bool, pressed: bool) -> (Color32, Option<Color32>, Color32) {
        match self.variant {
            Variant::Primary => {
                let fill = if pressed {
                    theme.accent_pressed
                } else if hovered {
                    theme.accent_hover
                } else {
                    theme.accent
                };
                (fill, None, theme.text_on_accent)
            }
            Variant::Secondary => {
                let border = if hovered || pressed {
                    theme.accent
                } else {
                    theme.border_active
                };
                (Color32::TRANSPARENT, Some(border), theme.text_primary)
            }
            Variant::Ghost => {
                let text = if hovered || pressed {
                    theme.text_primary
                } else {
                    theme.text_secondary
                };
                (Color32::TRANSPARENT, None, text)
            }
            Variant::Danger => (Color32::TRANSPARENT, None, theme.error),
        }
    }
}

impl Widget for Button<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let theme = Theme::load(ui.ctx());
        let font = FontId::new(tokens::font::BODY_SIZE, theme::family_medium());
        let text_width = ui
            .painter()
            .layout_no_wrap(self.label.to_owned(), font.clone(), Color32::WHITE)
            .size()
            .x;
        let gap = if self.icon.is_some() {
            tokens::SPACE_2
        } else {
            0.0
        };
        let icon_width = if self.icon.is_some() {
            tokens::ICON_BUTTON
        } else {
            0.0
        };
        let width = tokens::SPACE_4 * 2.0 + icon_width + gap + text_width;
        let height = self.size.height();
        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), sense);
        let hovered = self.enabled && response.hovered();
        let pressed = self.enabled && response.is_pointer_button_down_on();
        let (mut fill, mut border, mut text_color) = self.colors(&theme, hovered, pressed);
        let radius = CornerRadius::same(tokens::RADIUS_MD as u8);

        let painter = ui.painter().clone();
        if !self.enabled {
            fill = if self.variant == Variant::Primary {
                theme.border_subtle
            } else {
                Color32::TRANSPARENT
            };
            border = Some(theme.border_subtle);
            text_color = theme.text_muted;
        }

        let draw_rect = rect;

        if fill != Color32::TRANSPARENT {
            painter.rect_filled(draw_rect, radius, fill);
        }
        if let Some(border) = border {
            painter.rect_stroke(
                draw_rect,
                radius,
                Stroke::new(tokens::BORDER_W, border),
                StrokeKind::Inside,
            );
        }
        if response.has_focus() {
            focus_ring(&painter, draw_rect, tokens::RADIUS_MD as u8, theme.accent);
        }

        let content_width = icon_width + gap + text_width;
        let mut x = draw_rect.center().x - content_width * 0.5;
        if let Some(icon) = self.icon {
            let icon_rect = egui::Rect::from_center_size(
                egui::pos2(x + icon_width * 0.5, draw_rect.center().y),
                Vec2::splat(tokens::ICON_BUTTON),
            );
            icons::paint(&painter, icon_rect, icon, text_color);
            x += icon_width + gap;
        }
        painter.text(
            egui::pos2(x, draw_rect.center().y),
            Align2::LEFT_CENTER,
            self.label,
            font,
            text_color,
        );

        if self.enabled {
            response.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            response
        }
    }
}

/// Bottone quadrato di sola icona: 36x36, variante ghost.
pub fn icon_button(ui: &mut Ui, icon: Icon, label: &str, active: bool) -> Response {
    icon_button_sized(ui, icon, label, active, tokens::ICON_BTN)
}

/// Variante compatta 30x30 per le azioni dentro le righe.
pub fn icon_button_sm(ui: &mut Ui, icon: Icon, label: &str, active: bool) -> Response {
    icon_button_sized(ui, icon, label, active, tokens::ICON_BTN_SM)
}

fn icon_button_sized(ui: &mut Ui, icon: Icon, label: &str, active: bool, size: f32) -> Response {
    let theme = Theme::load(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let radius = CornerRadius::same(tokens::RADIUS_MD as u8);
    let hovered = response.hovered();

    let (fill, color) = if active {
        (theme.accent, theme.text_on_accent)
    } else if hovered {
        (theme.elevated, theme.text_primary)
    } else {
        (Color32::TRANSPARENT, theme.text_secondary)
    };

    if fill != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, radius, fill);
    }
    if response.has_focus() {
        focus_ring(ui.painter(), rect, tokens::RADIUS_MD as u8, theme.accent);
    }
    icons::paint(
        ui.painter(),
        egui::Rect::from_center_size(rect.center(), Vec2::splat(tokens::ICON_BUTTON)),
        icon,
        color,
    );

    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(label)
}
