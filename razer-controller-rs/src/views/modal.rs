//! Finestre modali in stile sheet di macOS: titolo, campi e pulsanti a destra.

use crate::app::{App, Modal};
use crate::views::ui::{
    destructive_button, number_field, primary_button, secondary_button, setting_row, text_field,
};
use crate::theme::Colors;
use eframe::egui::{
    self, Align, CornerRadius, Layout, Margin, RichText, Stroke, Ui,
};

const KIND_NAMES: [&str; 6] = [
    "Predefinito",
    "Click del mouse",
    "Scorciatoia da tastiera",
    "Ripetizione continua",
    "Esegui macro",
    "Cambia profilo DPI",
];

const MOUSE_TARGETS: [(&str, &str); 5] = [
    ("Sinistro", "left"),
    ("Destro", "right"),
    ("Centrale", "middle"),
    ("Laterale 1", "x1"),
    ("Laterale 2", "x2"),
];

fn buttons(
    ui: &mut Ui,
    c: &Colors,
    confirm_label: &str,
    confirm_enabled: bool,
    destructive: bool,
) -> (bool, bool) {
    let mut confirmed = false;
    let mut cancelled = false;
    ui.add_space(2.0);
    ui.separator();
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let clicked = if destructive {
                destructive_button(ui, c, confirm_label).clicked()
            } else {
                primary_button(ui, c, confirm_label).clicked()
            };
            if clicked && confirm_enabled {
                confirmed = true;
            }
            if secondary_button(ui, c, "Annulla").clicked() {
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
        let c = self.colors;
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
            .min_width(420.0)
            .frame(
                egui::Frame::NONE
                    .fill(c.group_bg)
                    .stroke(Stroke::new(1.0_f32, c.border))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::same(22)),
            )
            .show(ctx, |ui| {
                ui.set_min_width(400.0);
                let (bar, _) = ui.allocate_exact_size(
                    egui::vec2(30.0, 3.0),
                    egui::Sense::hover(),
                );
                ui.painter().rect_filled(bar, CornerRadius::same(2), c.accent);
                ui.add_space(10.0);
                ui.label(RichText::new(title).size(17.0).strong());
                ui.add_space(14.0);

                match &mut modal {
                    Modal::NewProfile(name) => {
                        ui.label(
                            RichText::new("Nome del nuovo profilo")
                                .size(12.0)
                                .color(c.text_secondary),
                        );
                        ui.add_space(6.0);
                        let response = text_field(ui, &c, name, "Per esempio: FPS", 360.0);
                        if ui.memory(|memory| memory.focused().is_none()) {
                            response.request_focus();
                        }
                        if name.trim().is_empty() {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new("Il nome non può essere vuoto.")
                                    .size(11.0)
                                    .color(c.red),
                            );
                        }
                        ui.add_space(16.0);
                        let (ok, cancel) =
                            buttons(ui, &c, "Crea", !name.trim().is_empty(), false);
                        confirmed |= ok;
                        cancelled |= cancel;
                        if !name.trim().is_empty()
                            && ui.input(|input| input.key_pressed(egui::Key::Enter))
                        {
                            confirmed = true;
                        }
                    }

                    Modal::DeleteProfile(name) => {
                        ui.label(
                            RichText::new(format!(
                                "Il profilo '{name}' verrà rimosso. L'operazione non può essere annullata."
                            ))
                            .size(12.0)
                            .color(c.text_secondary),
                        );
                        ui.add_space(16.0);
                        let (ok, cancel) = buttons(ui, &c, "Elimina", true, true);
                        confirmed |= ok;
                        cancelled |= cancel;
                    }

                    Modal::SaveMacro(name) => {
                        ui.label(
                            RichText::new("Nome della macro")
                                .size(12.0)
                                .color(c.text_secondary),
                        );
                        ui.add_space(6.0);
                        let response = text_field(ui, &c, name, "Per esempio: Triplo click", 360.0);
                        if ui.memory(|memory| memory.focused().is_none()) {
                            response.request_focus();
                        }
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(format!("Azioni nella sequenza: {step_count}"))
                                .size(11.0)
                                .color(c.text_secondary),
                        );
                        if name.trim().is_empty() {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new("Il nome non può essere vuoto.")
                                    .size(11.0)
                                    .color(c.red),
                            );
                        }
                        ui.add_space(16.0);
                        let (ok, cancel) =
                            buttons(ui, &c, "Salva", !name.trim().is_empty(), false);
                        confirmed |= ok;
                        cancelled |= cancel;
                        if !name.trim().is_empty()
                            && ui.input(|input| input.key_pressed(egui::Key::Enter))
                        {
                            confirmed = true;
                        }
                    }

                    Modal::DeleteMacro(name) => {
                        ui.label(
                            RichText::new(format!(
                                "La macro '{name}' verrà rimossa. L'operazione non può essere annullata."
                            ))
                            .size(12.0)
                            .color(c.text_secondary),
                        );
                        ui.add_space(16.0);
                        let (ok, cancel) = buttons(ui, &c, "Elimina", true, true);
                        confirmed |= ok;
                        cancelled |= cancel;
                    }

                    Modal::EditButton(edit) => {
                        setting_row(ui, &c, "Azione", |ui| {
                            egui::ComboBox::from_id_salt("edit_kind")
                                .width(230.0)
                                .selected_text(KIND_NAMES[edit.kind.min(5)])
                                .show_ui(ui, |ui| {
                                    for (index, name) in KIND_NAMES.iter().enumerate() {
                                        if ui
                                            .selectable_label(edit.kind == index, *name)
                                            .clicked()
                                        {
                                            edit.kind = index;
                                        }
                                    }
                                });
                        });

                        match edit.kind {
                            1 | 3 => {
                                ui.add_space(10.0);
                                setting_row(ui, &c, "Pulsante", |ui| {
                                    egui::ComboBox::from_id_salt("edit_target")
                                        .width(180.0)
                                        .selected_text(MOUSE_TARGETS[edit.target.min(4)].0)
                                        .show_ui(ui, |ui| {
                                            for (index, (label, _)) in
                                                MOUSE_TARGETS.iter().enumerate()
                                            {
                                                if ui
                                                    .selectable_label(edit.target == index, *label)
                                                    .clicked()
                                                {
                                                    edit.target = index;
                                                }
                                            }
                                        });
                                });

                                if edit.kind == 3 {
                                    ui.add_space(10.0);
                                    setting_row(ui, &c, "Intervallo", |ui| {
                                        number_field(
                                            ui,
                                            &c,
                                            &mut edit.interval,
                                            10..=1000,
                                            " ms",
                                            56.0,
                                        );
                                    });
                                }
                            }
                            2 => {
                                ui.add_space(10.0);
                                ui.label(
                                    RichText::new("Scorciatoia")
                                        .size(12.0)
                                        .color(c.text_secondary),
                                );
                                ui.add_space(6.0);
                                text_field(
                                    ui,
                                    &c,
                                    &mut edit.keys,
                                    "ctrl+c oppure alt+tab",
                                    360.0,
                                );
                            }
                            4 => {
                                ui.add_space(10.0);
                                setting_row(ui, &c, "Macro", |ui| {
                                    let current = if edit.macro_name.is_empty() {
                                        "Nessuna".to_string()
                                    } else {
                                        edit.macro_name.clone()
                                    };
                                    egui::ComboBox::from_id_salt("edit_macro")
                                        .width(200.0)
                                        .selected_text(current)
                                        .show_ui(ui, |ui| {
                                            if macro_names.is_empty() {
                                                ui.label("Nessuna macro registrata");
                                            } else {
                                                for name in &macro_names {
                                                    if ui
                                                        .selectable_label(
                                                            &edit.macro_name == name,
                                                            name,
                                                        )
                                                        .clicked()
                                                    {
                                                        edit.macro_name = name.clone();
                                                    }
                                                }
                                            }
                                        });
                                });
                            }
                            _ => {}
                        }

                        if let Some(error) = &edit.error {
                            ui.add_space(8.0);
                            ui.label(RichText::new(error).size(11.0).color(c.red));
                        }

                        ui.add_space(16.0);
                        let (ok, cancel) = buttons(ui, &c, "Salva", true, false);
                        if ok {
                            if edit.to_config().is_some() {
                                confirmed = true;
                            } else {
                                edit.error = Some(
                                    "Inserisci almeno un tasto o una combinazione.".into(),
                                );
                            }
                        }
                        cancelled |= cancel;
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
