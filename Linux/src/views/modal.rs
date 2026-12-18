//! Finestre modali: profili, macro e configurazione dei tasti.

use crate::app::{App, Modal};
use crate::ui::theme::{self, tokens, Theme};
use crate::updater::{UpdateDialog, UpdatePhase};
use crate::ui::widgets::{
    button::Button,
    input::{number_input, text_input, text_input_mono},
    modal::Dialog,
    select::Select,
    setting_row::setting_row,
    text,
};
use eframe::egui::{self, RichText, Ui};

const KIND_NAMES: [(usize, &str); 6] = [
    (0, "Predefinito"),
    (1, "Clic del mouse"),
    (2, "Scorciatoia da tastiera"),
    (3, "Ripetizione continua"),
    (4, "Esegui macro"),
    (5, "Cambia profilo DPI"),
];

const MOUSE_TARGETS: [(usize, &str); 5] = [
    (0, "Sinistro"),
    (1, "Destro"),
    (2, "Centrale"),
    (3, "Laterale indietro"),
    (4, "Laterale avanti"),
];

fn dialog_buttons(
    ui: &mut Ui,
    confirm_label: &str,
    enabled: bool,
    danger: bool,
) -> (bool, bool) {
    let mut confirmed = false;
    let mut cancelled = false;
    ui.add_space(tokens::SPACE_4);
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let confirm = if danger {
                Button::danger(confirm_label)
            } else {
                Button::primary(confirm_label)
            };
            if ui.add(confirm.enabled(enabled)).clicked() {
                confirmed = true;
            }
            if ui.add(Button::secondary("Annulla")).clicked() {
                cancelled = true;
            }
        });
    });
    (confirmed, cancelled)
}

fn name_dialog(
    ui: &mut Ui,
    label: &str,
    placeholder: &str,
    name: &mut String,
    confirm: &str,
    extra: Option<String>,
) -> (bool, bool) {
    let _ = text::caption(ui, label);
    ui.add_space(tokens::SPACE_2);
    let response = text_input(ui, name, placeholder, ui.available_width());
    if ui.memory(|memory| memory.focused().is_none()) {
        response.request_focus();
    }
    if let Some(extra) = extra {
        ui.add_space(tokens::SPACE_2);
        let _ = text::hint(ui, &extra);
    }
    let empty = name.trim().is_empty();
    if empty {
        ui.add_space(tokens::SPACE_2);
        ui.label(
            RichText::new("Il nome non può essere vuoto.")
                .font(theme::font_small())
                .color(Theme::load(ui.ctx()).error),
        );
    }
    let (ok, cancel) = dialog_buttons(ui, confirm, !empty, false);
    let enter = !empty && ui.input(|input| input.key_pressed(egui::Key::Enter));
    (ok || enter, cancel)
}

impl App {
    /// Popup di aggiornamento: avviso, download, installazione ed errori.
    fn update_dialog_ui(&mut self, ctx: &egui::Context, mut dialog: UpdateDialog) {
        let theme = Theme::load(ctx);
        let mut start_update = false;
        let mut dismiss = false;
        let close = Dialog::new("app_update", "Aggiornamento disponibile").show(ctx, |ui| {
            let _ = text::caption(
                ui,
                &format!(
                    "È disponibile la versione {} (hai la versione {}).",
                    dialog.info.version,
                    crate::updater::current_version()
                ),
            );
            ui.add_space(tokens::SPACE_2);
            match &dialog.phase {
                UpdatePhase::Available => {
                    let _ = text::hint(
                        ui,
                        "L'app scarica la nuova versione, si chiude e si riavvia.",
                    );
                    ui.add_space(tokens::SPACE_4);
                    ui.horizontal(|ui| {
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if ui.add(Button::primary("Aggiorna e riavvia")).clicked() {
                                    start_update = true;
                                }
                                if ui.add(Button::secondary("Più tardi")).clicked() {
                                    dismiss = true;
                                }
                            },
                        );
                    });
                }
                UpdatePhase::Downloading => {
                    let _ = text::hint(ui, "Scarico l'aggiornamento...");
                }
                UpdatePhase::Installing => {
                    let _ = text::hint(ui, "Installazione e riavvio in corso...");
                }
                UpdatePhase::Error(message) => {
                    ui.label(
                        RichText::new(message)
                            .font(theme::font_small())
                            .color(theme.error),
                    );
                    ui.add_space(tokens::SPACE_4);
                    ui.horizontal(|ui| {
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if ui.add(Button::primary("Riprova")).clicked() {
                                    start_update = true;
                                }
                                if ui.add(Button::secondary("Chiudi")).clicked() {
                                    dismiss = true;
                                }
                            },
                        );
                    });
                }
            }
        });
        let waiting = matches!(
            dialog.phase,
            UpdatePhase::Downloading | UpdatePhase::Installing
        );
        if close && !waiting {
            dismiss = true;
        }
        if start_update {
            dialog.phase = UpdatePhase::Downloading;
            crate::updater::spawn_update(self.updater_tx.clone(), dialog.info.clone());
        }
        if !dismiss {
            self.modal = Some(Modal::Update(dialog));
        }
    }

    pub(crate) fn modals_ui(&mut self, ctx: &egui::Context) {
        let Some(taken) = self.modal.take() else {
            return;
        };
        let mut modal = match taken {
            Modal::Update(dialog) => {
                self.update_dialog_ui(ctx, dialog);
                return;
            }
            other => other,
        };
        let macro_names: Vec<String> = self.macros.keys().cloned().collect();
        let step_count = self.steps.len();
        let theme = Theme::load(ctx);
        let mut confirmed = false;
        let mut cancelled = false;

        let title = match &modal {
            Modal::NewProfile(_) => "Nuovo profilo",
            Modal::DeleteProfile(_) => "Elimina profilo",
            Modal::SaveMacro(_) => "Salva macro",
            Modal::DeleteMacro(_) => "Elimina macro",
            Modal::EditButton(_) => "Configura tasto",
            Modal::Update(_) => "Aggiornamento disponibile",
        };

        let close = Dialog::new("app_modal", title).show(ctx, |ui| {
            match &mut modal {
                Modal::NewProfile(name) => {
                    let (ok, cancel) = name_dialog(
                        ui,
                        "Nome del nuovo profilo",
                        "FPS",
                        name,
                        "Crea",
                        None,
                    );
                    confirmed |= ok;
                    cancelled |= cancel;
                }

                Modal::DeleteProfile(name) => {
                    let _ = text::caption(
                        ui,
                        &format!("Il profilo \"{name}\" viene eliminato."),
                    );
                    let (ok, cancel) = dialog_buttons(ui, "Elimina", true, true);
                    confirmed |= ok;
                    cancelled |= cancel;
                }

                Modal::SaveMacro(name) => {
                    let (ok, cancel) = name_dialog(
                        ui,
                        "Nome della macro",
                        "Triplo clic",
                        name,
                        "Salva",
                        Some(format!("Azioni: {step_count}")),
                    );
                    confirmed |= ok;
                    cancelled |= cancel;
                }

                Modal::DeleteMacro(name) => {
                    let _ = text::caption(
                        ui,
                        &format!("La macro \"{name}\" viene eliminata."),
                    );
                    let (ok, cancel) = dialog_buttons(ui, "Elimina", true, true);
                    confirmed |= ok;
                    cancelled |= cancel;
                }

                Modal::EditButton(edit) => {
                    section_label(ui, "Azione");
                    let kind = Select::new("edit_kind", &KIND_NAMES, Some(edit.kind))
                        .width(ui.available_width())
                        .show(ui, &theme);
                    if kind.changed {
                        if let Some(value) = kind.selected {
                            edit.kind = value;
                        }
                    }

                    match edit.kind {
                        1 | 3 => {
                            ui.add_space(tokens::SPACE_3);
                            section_label(ui, "Pulsante del mouse");
                            let target = Select::new(
                                "edit_target",
                                &MOUSE_TARGETS,
                                Some(edit.target),
                            )
                            .width(ui.available_width())
                            .show(ui, &theme);
                            if target.changed {
                                if let Some(value) = target.selected {
                                    edit.target = value;
                                }
                            }
                            if edit.kind == 3 {
                                ui.add_space(tokens::SPACE_2);
                                setting_row(ui, "Intervallo (10–1000 ms)", |ui| {
                                    let _ = number_input(
                                        ui,
                                        &mut edit.interval,
                                        10..=1000,
                                        "ms",
                                        tokens::FIELD_W_STEP,
                                    );
                                });
                            }
                        }
                        2 => {
                            ui.add_space(tokens::SPACE_3);
                            section_label(ui, "Scorciatoia");
                            let response = text_input_mono(
                                ui,
                                &mut edit.keys,
                                "ctrl+c",
                                ui.available_width(),
                            );
                            if ui.memory(|memory| memory.focused().is_none()) {
                                response.request_focus();
                            }
                        }
                        4 => {
                            ui.add_space(tokens::SPACE_3);
                            section_label(ui, "Macro");
                            if macro_names.is_empty() {
                                let _ = text::hint(ui, "Nessuna macro registrata.");
                            } else {
                                let options: Vec<(usize, &str)> = macro_names
                                    .iter()
                                    .enumerate()
                                    .map(|(index, name)| (index, name.as_str()))
                                    .collect();
                                let active = macro_names
                                    .iter()
                                    .position(|name| name == &edit.macro_name)
                                    .unwrap_or(0);
                                let select = Select::new("edit_macro", &options, Some(active))
                                    .width(ui.available_width())
                                    .show(ui, &theme);
                                if select.changed {
                                    if let Some(index) = select.selected {
                                        edit.macro_name = macro_names[index].clone();
                                    }
                                }
                            }
                        }
                        _ => {}
                    }

                    if let Some(error) = &edit.error {
                        ui.add_space(tokens::SPACE_2);
                        ui.label(
                            RichText::new(error)
                                .font(theme::font_small())
                                .color(Theme::load(ui.ctx()).error),
                        );
                    }

                    let (ok, cancel) = dialog_buttons(ui, "Salva", true, false);
                    if cancel {
                        cancelled = true;
                    }
                    if ok {
                        if edit.to_config().is_some() {
                            confirmed = true;
                        } else {
                            edit.error = Some("Scorciatoia non valida.".into());
                        }
                    }
                }
                Modal::Update(_) => {}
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
                Modal::Update(_) => {}
            }
        } else if !cancelled && !close {
            self.modal = Some(modal);
        }
    }
}

fn section_label(ui: &mut Ui, title: &str) {
    let _ = text::overline(ui, title);
    ui.add_space(tokens::SPACE_2);
}
