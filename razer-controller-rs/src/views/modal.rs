//! Finestre modali: titolo, campi e azioni di conferma.

use crate::app::{App, Modal};
use crate::ui::controls::{number_field, option_row, text_field};
use crate::ui::theme::{self as ui_theme, tokens, Theme};
use crate::ui::widgets::{caption, inspector_row, section_label, ActionButton, SegmentedControl};
use eframe::egui::{self, Align, Layout, RichText};

const KIND_NAMES: [&str; 6] = [
    "Predefinito",
    "Click del mouse",
    "Scorciatoia da tastiera",
    "Ripetizione continua",
    "Esegui macro",
    "Cambia profilo DPI",
];

const MOUSE_TARGETS: [(usize, &str); 5] = [
    (0, "Sinistro"),
    (1, "Destro"),
    (2, "Centrale"),
    (3, "Laterale 1"),
    (4, "Laterale 2"),
];

fn dialog_buttons(
    ui: &mut egui::Ui,
    theme: &Theme,
    confirm_label: &str,
    enabled: bool,
) -> (bool, bool) {
    let mut confirmed = false;
    let mut cancelled = false;

    ui.add_space(tokens::GAP_ROW);
    ui.painter().hline(
        ui.max_rect().x_range(),
        ui.cursor().top() + tokens::BORDER_WIDTH * 0.5,
        egui::Stroke::new(tokens::BORDER_WIDTH, theme.border_subtle),
    );
    ui.add_space(tokens::GAP_ROW * 1.5);

    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add(ActionButton::primary(confirm_label).enabled(enabled))
                .clicked()
            {
                confirmed = true;
            }
            if ui.add(ActionButton::secondary("Annulla")).clicked() {
                cancelled = true;
            }
        });
    });

    (confirmed, cancelled)
}

impl App {
    pub(crate) fn modals_ui(&mut self, ctx: &egui::Context) {
        let Some(mut modal) = self.modal.take() else {
            return;
        };
        let theme = Theme::load(ctx);
        let macro_names: Vec<String> = self.macros.keys().cloned().collect();
        let step_count = self.steps.len();
        let mut confirmed = false;
        let mut cancelled = false;

        let title = match &modal {
            Modal::NewProfile(_) => "Nuovo profilo",
            Modal::DeleteProfile(_) => "Elimina profilo",
            Modal::SaveMacro(_) => "Salva macro",
            Modal::DeleteMacro(_) => "Elimina macro",
            Modal::EditButton(_) => "Configura tasto",
        };

        egui::Window::new(title)
            .id(egui::Id::new("app_modal"))
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .min_width(440.0)
            .frame(
                egui::Frame::NONE
                    .fill(theme.panel)
                    .stroke(egui::Stroke::new(
                        tokens::BORDER_WIDTH,
                        theme.border_active,
                    ))
                    .corner_radius(egui::CornerRadius::same(tokens::RADIUS_LG as u8))
                    .inner_margin(egui::Margin::same(tokens::PAD_PANEL as i8 * 2)),
            )
            .show(ctx, |ui| {
                ui.set_min_width(400.0);
                section_label(ui, "Richiesta");
                ui.add_space(tokens::GAP_ROW * 0.5);
                ui.label(
                    RichText::new(title)
                        .font(ui_theme::font_title())
                        .color(theme.text_primary),
                );
                ui.add_space(tokens::GAP_ROW * 1.5);

                match &mut modal {
                    Modal::NewProfile(name) => {
                        caption(ui, "Nome del nuovo profilo");
                        ui.add_space(tokens::GAP_ROW);
                        let response = text_field(ui, name, "Per esempio: FPS", 360.0);
                        if ui.memory(|memory| memory.focused().is_none()) {
                            response.request_focus();
                        }
                        if name.trim().is_empty() {
                            ui.add_space(tokens::GAP_ROW);
                            ui.label(
                                RichText::new("Il nome non può essere vuoto.")
                                    .font(ui_theme::font_small())
                                    .color(theme.error),
                            );
                        }
                        let (ok, cancel) =
                            dialog_buttons(ui, &theme, "Crea", !name.trim().is_empty());
                        confirmed |= ok;
                        cancelled |= cancel;
                        if !name.trim().is_empty()
                            && ui.input(|input| input.key_pressed(egui::Key::Enter))
                        {
                            confirmed = true;
                        }
                    }

                    Modal::DeleteProfile(name) => {
                        caption(
                            ui,
                            &format!(
                                "Il profilo '{name}' viene rimosso. L'operazione non può essere annullata."
                            ),
                        );
                        let (ok, cancel) = dialog_buttons(ui, &theme, "Elimina", true);
                        confirmed |= ok;
                        cancelled |= cancel;
                    }

                    Modal::SaveMacro(name) => {
                        caption(ui, "Nome della macro");
                        ui.add_space(tokens::GAP_ROW);
                        let response = text_field(ui, name, "Per esempio: Triplo click", 360.0);
                        if ui.memory(|memory| memory.focused().is_none()) {
                            response.request_focus();
                        }
                        ui.add_space(tokens::GAP_ROW);
                        caption(ui, &format!("Azioni nella sequenza: {step_count}"));
                        if name.trim().is_empty() {
                            ui.add_space(tokens::GAP_ROW);
                            ui.label(
                                RichText::new("Il nome non può essere vuoto.")
                                    .font(ui_theme::font_small())
                                    .color(theme.error),
                            );
                        }
                        let (ok, cancel) =
                            dialog_buttons(ui, &theme, "Salva", !name.trim().is_empty());
                        confirmed |= ok;
                        cancelled |= cancel;
                        if !name.trim().is_empty()
                            && ui.input(|input| input.key_pressed(egui::Key::Enter))
                        {
                            confirmed = true;
                        }
                    }

                    Modal::DeleteMacro(name) => {
                        caption(
                            ui,
                            &format!(
                                "La macro '{name}' viene rimossa. L'operazione non può essere annullata."
                            ),
                        );
                        let (ok, cancel) = dialog_buttons(ui, &theme, "Elimina", true);
                        confirmed |= ok;
                        cancelled |= cancel;
                    }

                    Modal::EditButton(edit) => {
                        section_label(ui, "Azione");
                        ui.add_space(tokens::GAP_ROW * 0.5);
                        for (index, name) in KIND_NAMES.iter().enumerate() {
                            if option_row(ui, &theme, name, edit.kind == index).clicked() {
                                edit.kind = index;
                            }
                        }

                        match edit.kind {
                            1 | 3 => {
                                ui.add_space(tokens::GAP_ROW);
                                caption(ui, "Pulsante del mouse");
                                ui.add_space(tokens::GAP_ROW * 0.5);
                                let selected = if edit.target <= 4 { edit.target } else { 0 };
                                let segmented = SegmentedControl::new(
                                    "edit_target",
                                    &MOUSE_TARGETS,
                                    Some(selected),
                                )
                                .show(ui, &theme);
                                if let Some(value) = segmented.selected {
                                    edit.target = value;
                                }

                                if edit.kind == 3 {
                                    ui.add_space(tokens::GAP_ROW);
                                    inspector_row(ui, "Intervallo", false, |ui| {
                                        number_field(
                                            ui,
                                            &mut edit.interval,
                                            10..=1000,
                                            "ms",
                                            56.0,
                                        );
                                    });
                                }
                            }
                            2 => {
                                ui.add_space(tokens::GAP_ROW);
                                caption(ui, "Scorciatoia");
                                ui.add_space(tokens::GAP_ROW);
                                let response = text_field(
                                    ui,
                                    &mut edit.keys,
                                    "ctrl+c oppure alt+tab",
                                    360.0,
                                );
                                // Il campo prende il focus da solo: chi apre la
                                // finestra puo' scrivere subito la scorciatoia.
                                if ui.memory(|memory| memory.focused().is_none()) {
                                    response.request_focus();
                                }
                                ui.add_space(tokens::GAP_ROW * 0.5);
                                caption(
                                    ui,
                                    "Lettere, numeri, frecce, F1-F24, ctrl, alt, shift, win, tab, enter, esc, spazio e segni.",
                                );
                            }
                            4 => {
                                ui.add_space(tokens::GAP_ROW);
                                caption(ui, "Macro");
                                ui.add_space(tokens::GAP_ROW * 0.5);
                                if macro_names.is_empty() {
                                    caption(ui, "Nessuna macro registrata.");
                                } else {
                                    egui::ScrollArea::vertical()
                                        .max_height(150.0)
                                        .auto_shrink([false, true])
                                        .show(ui, |ui| {
                                            for name in &macro_names {
                                                if option_row(
                                                    ui,
                                                    &theme,
                                                    name,
                                                    &edit.macro_name == name,
                                                )
                                                .clicked()
                                                {
                                                    edit.macro_name = name.clone();
                                                }
                                            }
                                        });
                                }
                            }
                            _ => {}
                        }

                        if let Some(error) = &edit.error {
                            ui.add_space(tokens::GAP_ROW);
                            ui.label(
                                RichText::new(error)
                                    .font(ui_theme::font_small())
                                    .color(theme.error),
                            );
                        }

                        let (ok, cancel) = dialog_buttons(ui, &theme, "Salva", true);
                        if cancel {
                            cancelled = true;
                        }
                        if ok {
                            if edit.to_config().is_some() {
                                confirmed = true;
                            } else {
                                edit.error = Some(
                                    "Scorciatoia non valida. Usa per esempio ctrl+c.".into(),
                                );
                            }
                        }
                    }
                }

                if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                    cancelled = true;
                }
            });

        if confirmed {
            match modal {
                Modal::NewProfile(name) => self.add_profile(name.trim()),
                Modal::DeleteProfile(name) => self.delete_profile(&name),
                Modal::SaveMacro(name) => self.save_macro(name.trim()),
                Modal::DeleteMacro(name) => self.delete_macro(&name),
                Modal::EditButton(edit) => {
                    if let Some(config) = edit.to_config() {
                        self.set_mapping(&edit.button_id, config);
                    } else {
                        self.modal = Some(Modal::EditButton(edit));
                    }
                }
            }
        } else if !cancelled {
            self.modal = Some(modal);
        }
    }
}
