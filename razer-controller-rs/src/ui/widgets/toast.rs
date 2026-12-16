//! Toast in basso a destra: resta 3 secondi, senza animazioni.

use crate::ui::icons::{self, Icon};
use crate::ui::theme::{self, Theme};
use crate::ui::tokens;
use eframe::egui::{self, Align2, Margin, RichText, Stroke, Vec2};

pub fn toast(ctx: &egui::Context, text: &str, age: f32) {
    let theme = Theme::load(ctx);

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
                .stroke(Stroke::new(tokens::BORDER_W, theme.border_active))
                .corner_radius(egui::CornerRadius::same(tokens::RADIUS_CONTROL as u8))
                .inner_margin(Margin::symmetric(tokens::SPACE_4 as i8, tokens::SPACE_3 as i8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        icons::icon(ui, Icon::Info, tokens::ICON_INLINE, theme.text_primary);
                        ui.add_space(tokens::SPACE_1);
                        ui.label(
                            RichText::new(text)
                                .font(theme::font_label())
                                .color(theme.text_primary),
                        );
                    });
                });
        });
}
