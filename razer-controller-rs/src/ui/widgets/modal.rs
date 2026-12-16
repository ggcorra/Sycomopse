//! Contenitore modale: overlay nero 85%, superficie piatta, spigoli netti.
//! L'uscita visibile è una sola: il pulsante Annulla nel piè di pagina.

use crate::ui::theme::Theme;
use crate::ui::tokens;
use crate::ui::widgets::foundation::hairline;
use crate::ui::widgets::text;
use eframe::egui::{self, Frame, Id, Margin, Stroke, Ui};

pub struct Dialog<'a> {
    id: &'a str,
    title: &'a str,
}

impl<'a> Dialog<'a> {
    pub fn new(id: &'a str, title: &'a str) -> Self {
        Dialog { id, title }
    }

    /// Mostra la modale e ritorna `true` se va chiusa (Esc o clic fuori).
    pub fn show(self, ctx: &egui::Context, add: impl FnOnce(&mut Ui)) -> bool {
        let theme = Theme::load(ctx);

        let modal = egui::Modal::new(Id::new(self.id))
            .backdrop_color(tokens::color(tokens::color::OVERLAY))
            .frame(
                Frame::NONE
                    .fill(theme.surface)
                    .stroke(Stroke::new(tokens::BORDER_W, theme.border_active))
                    .corner_radius(egui::CornerRadius::ZERO)
                    .inner_margin(Margin::same(tokens::SPACE_6 as i8)),
            )
            .show(ctx, |ui| {
                ui.set_width(tokens::MODAL_W - tokens::SPACE_6 * 2.0);
                let _ = text::h2(ui, self.title);
                ui.add_space(tokens::SPACE_3);
                hairline(ui);
                ui.add_space(tokens::SPACE_4);
                add(ui);
            });

        modal.should_close()
    }
}
