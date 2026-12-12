//! Pulsante con tre varianti e tutti gli stati di interazione.

use crate::ui::theme::{self, tokens, Theme};
use eframe::egui::{
    self, CornerRadius, CursorIcon, Response, Sense, Stroke, StrokeKind, Ui, Vec2, Widget,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    /// Solo per "Scrivi sul dispositivo".
    Primary,
    Secondary,
    Ghost,
}

pub struct ActionButton<'a> {
    text: &'a str,
    kind: ActionKind,
    enabled: bool,
    dirty: bool,
    min_width: f32,
}

impl<'a> ActionButton<'a> {
    pub fn new(text: &'a str, kind: ActionKind) -> Self {
        ActionButton {
            text,
            kind,
            enabled: true,
            dirty: false,
            min_width: 0.0,
        }
    }

    pub fn primary(text: &'a str) -> Self {
        Self::new(text, ActionKind::Primary)
    }

    pub fn secondary(text: &'a str) -> Self {
        Self::new(text, ActionKind::Secondary)
    }

    pub fn ghost(text: &'a str) -> Self {
        Self::new(text, ActionKind::Ghost)
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Mostra il punto di modifica accanto alla didascalia.
    pub fn dirty(mut self, dirty: bool) -> Self {
        self.dirty = dirty;
        self
    }

    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }
}

impl Widget for ActionButton<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let theme = Theme::load(ui.ctx());
        let font = theme::font_label();

        let measured = ui.painter().layout_no_wrap(
            self.text.to_owned(),
            font.clone(),
            theme.text_primary,
        );
        let dot = if self.dirty {
            tokens::DIRTY_DOT + tokens::GAP_ROW * 0.5
        } else {
            0.0
        };
        let width = (measured.size().x + tokens::PAD_PANEL * 2.0 + dot).max(self.min_width);
        let (rect, response) = ui.allocate_exact_size(
            Vec2::new(width, tokens::CONTROL_H),
            if self.enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );

        let hovered = self.enabled && response.hovered();
        let pressed = self.enabled && response.is_pointer_button_down_on();
        let focused = self.enabled && response.has_focus();

        let (fill, border) = match self.kind {
            ActionKind::Primary => {
                let fill = if !self.enabled {
                    theme.control
                } else if pressed || hovered {
                    theme.accent_pressed
                } else {
                    theme.accent
                };
                (fill, egui::Color32::TRANSPARENT)
            }
            ActionKind::Secondary => {
                let fill = if !self.enabled {
                    theme.panel
                } else if pressed || hovered {
                    theme.elevated
                } else {
                    theme.control
                };
                let border = if pressed {
                    theme.border_active
                } else {
                    theme.border_subtle
                };
                (fill, border)
            }
            ActionKind::Ghost => {
                let fill = if self.enabled && (pressed || hovered) {
                    theme.elevated
                } else {
                    egui::Color32::TRANSPARENT
                };
                (fill, egui::Color32::TRANSPARENT)
            }
        };

        let radius = CornerRadius::same(tokens::RADIUS_MD as u8);
        ui.painter()
            .rect(rect, radius, fill, Stroke::NONE, StrokeKind::Inside);
        if border != egui::Color32::TRANSPARENT {
            ui.painter().rect_stroke(
                rect,
                radius,
                Stroke::new(tokens::BORDER_WIDTH, border),
                StrokeKind::Inside,
            );
        }
        if focused {
            ui.painter().rect_stroke(
                rect,
                radius,
                Stroke::new(tokens::FOCUS_WIDTH, theme.border_focus),
                StrokeKind::Inside,
            );
        }

        let text_color = match (self.kind, self.enabled) {
            (ActionKind::Primary, true) => theme.canvas,
            (_, false) => theme.text_muted,
            _ => theme.text_primary,
        };
        let label = ui
            .painter()
            .layout_no_wrap(self.text.to_owned(), font, text_color);
        ui.painter().galley(
            egui::pos2(
                rect.left() + tokens::PAD_PANEL,
                rect.center().y - label.size().y * 0.5,
            ),
            label,
            text_color,
        );

        if self.dirty {
            ui.painter().circle_filled(
                egui::pos2(rect.right() - tokens::PAD_PANEL, rect.center().y),
                tokens::DIRTY_DOT * 0.5,
                theme.dirty,
            );
        }

        if self.enabled {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        }
    }
}

/// Etichetta compatta dentro una riga di ispezione (badge di stato).
pub fn small_pill(ui: &mut Ui, theme: &Theme, text: &str, color: egui::Color32) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), theme::font_small(), color);
    let width = galley.size().x + tokens::GAP_ROW * 2.0;
    let height = tokens::CONTROL_H * 0.72;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(tokens::RADIUS_SM as u8),
        theme.elevated,
    );
    ui.painter().galley(
        egui::pos2(
            rect.left() + tokens::GAP_ROW,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        color,
    );
    response
}
