//! Contenitore modale: overlay nero 85%, superficie, raggio XL.

#![allow(dead_code)] // transitorio: le schermate arrivano al passo 4

use crate::ui::icons::Icon;
use crate::ui::theme::Theme;
use crate::ui::tokens;
use crate::ui::widgets::button::icon_button;
use crate::ui::widgets::foundation::divider;
use crate::ui::widgets::text;
use eframe::egui::{self, Frame, Id, Margin, Stroke, Ui};

pub struct Dialog<'a> {
    id: &'a str,
    title: &'a str,
    width: f32,
}

pub struct DialogResponse<R> {
    pub inner: R,
    pub close: bool,
}

impl<'a> Dialog<'a> {
    pub fn new(id: &'a str, title: &'a str) -> Self {
        Dialog {
            id,
            title,
            width: tokens::MODAL_W,
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn show<R>(
        self,
        ctx: &egui::Context,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> DialogResponse<R> {
        let theme = Theme::load(ctx);
        let mut close = false;
        let width = self.width;

        let modal = egui::Modal::new(Id::new(self.id))
            .backdrop_color(tokens::color(tokens::color::OVERLAY))
            .frame(
                Frame::NONE
                    .fill(theme.surface)
                    .stroke(Stroke::new(tokens::BORDER_W, theme.border_subtle))
                    .corner_radius(egui::CornerRadius::same(tokens::RADIUS_XL as u8))
                    .inner_margin(Margin::same(tokens::SPACE_6 as i8)),
            )
            .show(ctx, |ui| {
                ui.set_width(width - tokens::SPACE_6 * 2.0);
                ui.horizontal(|ui| {
                    text::h2(ui, self.title);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(ui, Icon::X, "Chiudi", false).clicked() {
                            close = true;
                        }
                    });
                });
                ui.add_space(tokens::SPACE_3);
                divider(ui, 0.0);
                add(ui)
            });

        close |= modal.should_close();
        DialogResponse {
            inner: modal.inner,
            close,
        }
    }
}
