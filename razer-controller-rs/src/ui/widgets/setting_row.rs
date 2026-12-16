//! Riga tabellare: etichetta a sinistra, controllo a destra, hairline sotto.

use crate::ui::theme::{self, Theme};
use crate::ui::tokens;
use crate::ui::widgets::foundation::hairline;
use eframe::egui::{self, Align, Layout, Margin, RichText, Ui};

/// Riga standard con hairline sotto.
pub fn setting_row(ui: &mut Ui, label: &str, control: impl FnOnce(&mut Ui)) {
    row(ui, label, control, false);
}

/// Ultima riga di una sezione: nessun divisore sotto.
pub fn setting_row_last(ui: &mut Ui, label: &str, control: impl FnOnce(&mut Ui)) {
    row(ui, label, control, true);
}

fn row(ui: &mut Ui, label: &str, control: impl FnOnce(&mut Ui), last: bool) {
    let theme = Theme::load(ui.ctx());
    egui::Frame::NONE
        .inner_margin(Margin::symmetric(0, tokens::SPACE_2 as i8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(label)
                        .font(theme::font_label())
                        .color(theme.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    control(ui);
                });
            });
        });
    if last {
        ui.add_space(tokens::SPACE_2);
    } else {
        hairline(ui);
    }
}
