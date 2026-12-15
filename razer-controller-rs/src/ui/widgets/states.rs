//! Stati comuni: vuoto, caricamento e errore.

#![allow(dead_code)] // transitorio: le schermate arrivano al passo 4

use crate::ui::icons::{self, Icon};
use crate::ui::theme::Theme;
use crate::ui::tokens;
use crate::ui::widgets::button::Button;
use crate::ui::widgets::text;
use eframe::egui::{self, CornerRadius, Margin, Sense, Stroke, Ui, Vec2};

/// Stato vuoto centrato. Ritorna `true` se è stato premuto il bottone.
pub fn empty_state(
    ui: &mut Ui,
    icon: Icon,
    title: &str,
    description: &str,
    action: Option<&str>,
) -> bool {
    let theme = Theme::load(ui.ctx());
    let mut clicked = false;
    ui.vertical_centered(|ui| {
        ui.add_space(tokens::SPACE_8);
        let (circle, _) = ui.allocate_exact_size(
            Vec2::splat(tokens::EMPTY_CIRCLE),
            Sense::hover(),
        );
        ui.painter().circle_filled(
            circle.center(),
            tokens::EMPTY_CIRCLE * 0.5,
            theme.surface,
        );
        icons::paint(
            ui.painter(),
            egui::Rect::from_center_size(
                circle.center(),
                Vec2::splat(tokens::EMPTY_ICON),
            ),
            icon,
            theme.text_muted,
        );
        ui.add_space(tokens::SPACE_4);
        text::h2(ui, title);
        ui.add_space(tokens::SPACE_1);
        text::caption(ui, description);
        if let Some(label) = action {
            ui.add_space(tokens::SPACE_5);
            clicked = ui.add(Button::primary(label)).clicked();
        }
        ui.add_space(tokens::SPACE_8);
    });
    clicked
}

/// Skeleton statico.
pub fn skeleton(ui: &mut Ui, width: f32, height: f32) {
    let theme = Theme::load(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(tokens::RADIUS_SM as u8),
        theme.surface,
    );
}

/// Card di errore con icona rossa e bottone "Riprova".
pub fn error_card(ui: &mut Ui, message: &str, retry_label: &str) -> bool {
    let theme = Theme::load(ui.ctx());
    let mut retry = false;
    egui::Frame::NONE
        .fill(theme.surface)
        .stroke(Stroke::new(tokens::BORDER_W, theme.border_subtle))
        .corner_radius(CornerRadius::same(tokens::RADIUS_LG as u8))
        .inner_margin(Margin::same(tokens::CARD_PAD as i8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                icons::icon(ui, Icon::AlertTriangle, tokens::ICON_INLINE, theme.error);
                ui.add_space(tokens::SPACE_2);
                text::label(ui, message);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    retry = ui
                        .add(
                            Button::secondary(retry_label)
                                .icon(Icon::RotateCcw)
                                .size(crate::ui::widgets::button::Size::Small),
                        )
                        .clicked();
                });
            });
        });
    retry
}
