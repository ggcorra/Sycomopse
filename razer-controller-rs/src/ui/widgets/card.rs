//! Card e intestazione di card.

#![allow(dead_code)] // transitorio: le schermate arrivano al passo 4

use crate::ui::icons::Icon;
use crate::ui::theme::Theme;
use crate::ui::tokens;
use crate::ui::widgets::foundation::icon_square;
use crate::ui::widgets::text;
use eframe::egui::{self, CornerRadius, Id, Margin, Response, Sense, Stroke, Ui};

fn frame(fill: egui::Color32, border: egui::Color32) -> egui::Frame {
    egui::Frame::NONE
        .fill(fill)
        .stroke(Stroke::new(tokens::BORDER_W, border))
        .corner_radius(CornerRadius::same(tokens::RADIUS_LG as u8))
        .inner_margin(Margin::same(tokens::CARD_PAD as i8))
}

/// Card statica: `bg-surface`, bordo subtle, padding 20, nessuna ombra.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let theme = Theme::load(ui.ctx());
    frame(theme.surface, theme.border_subtle)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// Card cliccabile: hover su `bg-elevated` e bordo forte.
pub fn interactive_card<R>(
    ui: &mut Ui,
    id: Id,
    add: impl FnOnce(&mut Ui) -> R,
) -> (Response, R) {
    let theme = Theme::load(ui.ctx());
    let hovered = ui
        .ctx()
        .data(|data| data.get_temp::<bool>(id.with("hover")))
        .unwrap_or(false);
    let fill = if hovered {
        theme.elevated
    } else {
        theme.surface
    };
    let border = if hovered {
        theme.border_active
    } else {
        theme.border_subtle
    };
    let inner = frame(fill, border).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        add(ui)
    });
    let response = ui.interact(inner.response.rect, id, Sense::click());
    ui.ctx()
        .data_mut(|data| data.insert_temp(id.with("hover"), response.hovered()));
    (
        response.on_hover_cursor(egui::CursorIcon::PointingHand),
        inner.inner,
    )
}

/// Intestazione: quadrato icona, titolo h2, azione a destra.
pub fn card_header(
    ui: &mut Ui,
    icon: Icon,
    title: &str,
    trailing: impl FnOnce(&mut Ui),
) {
    ui.horizontal(|ui| {
        icon_square(ui, icon, tokens::SPACE_8);
        ui.add_space(tokens::SPACE_3);
        text::h2(ui, title);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), trailing);
    });
    ui.add_space(tokens::SPACE_4);
}
