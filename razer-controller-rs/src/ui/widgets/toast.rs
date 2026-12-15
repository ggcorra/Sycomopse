//! Toast in basso a destra: resta 3 secondi, senza animazioni.

#![allow(dead_code)] // transitorio: le schermate arrivano al passo 4

use crate::ui::icons::{self, Icon};
use crate::ui::theme::Theme;
use crate::ui::tokens;
use eframe::egui::{self, Align2, Margin, Stroke, Vec2};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Info,
    Success,
    Warning,
    Danger,
}

pub fn toast(ctx: &egui::Context, text: &str, tone: Tone, age: f32) {
    let theme = Theme::load(ctx);
    let (icon, color) = match tone {
        Tone::Info => (Icon::Info, theme.text_primary),
        Tone::Success => (Icon::Check, theme.text_primary),
        Tone::Warning => (Icon::AlertTriangle, theme.text_primary),
        Tone::Danger => (Icon::AlertTriangle, theme.error),
    };

    let life = tokens::motion::TOAST_DURATION;
    if age > life {
        return;
    }

    egui::Area::new(egui::Id::new("app_toast"))
        .order(egui::Order::Foreground)
        .anchor(
            Align2::RIGHT_BOTTOM,
            Vec2::new(-tokens::SPACE_6, -tokens::SPACE_6),
        )
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(theme.elevated)
                .stroke(Stroke::new(tokens::BORDER_W, theme.border_subtle))
                .corner_radius(egui::CornerRadius::same(tokens::RADIUS_MD as u8))
                .inner_margin(Margin::symmetric(tokens::SPACE_4 as i8, tokens::SPACE_3 as i8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        icons::icon(ui, icon, tokens::ICON_INLINE, color);
                        ui.add_space(tokens::SPACE_1);
                        ui.label(
                            egui::RichText::new(text)
                                .font(egui::FontId::new(
                                    tokens::font::LABEL_SIZE,
                                    egui::FontFamily::Proportional,
                                ))
                                .color(theme.text_primary),
                        );
                    });
                });
        });
}
