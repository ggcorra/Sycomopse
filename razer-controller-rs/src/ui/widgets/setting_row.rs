//! Riga di impostazione: etichetta a sinistra, controllo a destra, divisore.

#![allow(dead_code)] // transitorio: le schermate arrivano al passo 4

use crate::ui::icons;
use crate::ui::theme::{self, Theme};
use crate::ui::tokens;
use crate::ui::widgets::foundation::divider;
use eframe::egui::{self, Align, Layout, Margin, RichText, Ui};

/// Riga standard: altezza minima 56, padding 12/16, divisore con rientro 16.
pub fn setting_row(ui: &mut Ui, label: &str, description: Option<&str>, control: impl FnOnce(&mut Ui)) {
    row(ui, label, description, None, control, false);
}

/// Ultima riga di una card: nessun divisore sotto.
pub fn setting_row_last(
    ui: &mut Ui,
    label: &str,
    description: Option<&str>,
    control: impl FnOnce(&mut Ui),
) {
    row(ui, label, description, None, control, true);
}

/// Come `setting_row`, con icona `info` e tooltip.
pub fn setting_row_info(
    ui: &mut Ui,
    label: &str,
    description: Option<&str>,
    info: &str,
    control: impl FnOnce(&mut Ui),
) {
    row(ui, label, description, Some(info), control, false);
}

fn row(
    ui: &mut Ui,
    label: &str,
    description: Option<&str>,
    info: Option<&str>,
    control: impl FnOnce(&mut Ui),
    last: bool,
) {
    let theme = Theme::load(ui.ctx());
    egui::Frame::NONE
        .inner_margin(Margin::symmetric(tokens::SPACE_4 as i8, tokens::SPACE_3 as i8))
        .show(ui, |ui| {
            ui.set_min_height(tokens::SETTING_ROW_H);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(label)
                                .font(theme::font_label())
                                .color(theme.text_primary),
                        );
                        if let Some(info) = info {
                            icons::info(ui, info);
                        }
                    });
                    if let Some(description) = description {
                        ui.add_space(tokens::ROW_GAP);
                        ui.label(
                            RichText::new(description)
                                .font(theme::font_small())
                                .color(theme.text_muted),
                        );
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    control(ui);
                    ui.add_space(tokens::SPACE_1);
                });
            });
        });
    if last {
        ui.add_space(tokens::SPACE_1);
    } else {
        divider(ui, tokens::SPACE_4);
    }
}
