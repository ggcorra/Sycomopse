//! Pagina di rimappatura dei tasti, con elenco in stile impostazioni macOS.

use crate::app::{App, ButtonEdit, Modal};
use crate::views::ui::{
    divider,group, page_header, secondary_button, text_button};
use eframe::egui::{self, Align, Layout, RichText};
use serde_json::json;

const BUTTONS: [(&str, &str); 5] = [
    ("button_left", "Pulsante sinistro"),
    ("button_right", "Pulsante destro"),
    ("button_middle", "Rotellina"),
    ("button_x1", "Pulsante laterale 1"),
    ("button_x2", "Pulsante laterale 2"),
];

impl App {
    pub(crate) fn page_remap(&mut self, ui: &mut egui::Ui) {
        let c = self.colors;
        let remap = self.remap.clone();
        let macro_names: Vec<String> = self.macros.keys().cloned().collect();
        let mut reset: Option<String> = None;
        let mut edit: Option<(String, serde_json::Value)> = None;

        page_header(
            ui,
            &c,
            "🖱️ Rimappatura Tasti",
            "Assegna azioni ai tasti fisici del mouse",
        );

        group(ui, &c, Some("Tasti"), |ui| {
            for (index, (button_id, button_name)) in BUTTONS.iter().enumerate() {
                if index > 0 {
                    divider(ui);
                }

                let config = remap
                    .get(*button_id)
                    .cloned()
                    .unwrap_or_else(|| json!({"type": "default"}));

                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(*button_name).size(13.0));
                        ui.label(
                            RichText::new(crate::views::ui::format_config_text(&config))
                                .size(11.0)
                                .color(c.text_secondary),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if secondary_button(ui, &c, "Modifica").clicked() {
                            edit = Some((button_id.to_string(), config.clone()));
                        }
                        ui.add_space(4.0);
                        if text_button(ui, &c, "Ripristina").clicked() {
                            reset = Some(button_id.to_string());
                        }
                    });
                });
            }
        });

        ui.add_space(16.0);

        group(ui, &c, None, |ui| {
            ui.label(
                RichText::new(
                    "La rimappatura usa un hook Win32 a bassa latenza. Il tasto originale viene soppresso quando è assegnata un'azione.",
                )
                .size(11.0)
                .color(c.text_secondary),
            );
        });

        if let Some(button_id) = reset {
            self.set_mapping(&button_id, json!({"type": "default"}));
        }
        if let Some((button_id, config)) = edit {
            self.modal = Some(Modal::EditButton(ButtonEdit::from_config(
                &button_id,
                &config,
                &macro_names,
            )));
        }
    }
}
