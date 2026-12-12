//! Pagina DPI e profili.

use crate::app::{App, Modal};
use crate::ui::controls::{number_field, option_row};
use crate::ui::theme::{self as ui_theme, tokens, Theme};
use crate::ui::widgets::{
    caption, inspector_row, numeric_value, section_label, small_pill, ActionButton,
    PrecisionSlider, SegmentedControl,
};
use eframe::egui::{self, Align, Layout, RichText};

const PRESETS: [i32; 6] = [400, 800, 1200, 1600, 3200, 6400];

impl App {
    pub(crate) fn page_dpi(&mut self, ui: &mut egui::Ui) {
        let theme = Theme::load(ui.ctx());
        let profiles = self.profiles.clone();
        let active = self.active_profile.clone();
        let mut chosen: Option<String> = None;
        let mut do_new = false;
        let mut do_delete = false;

        section_label(ui, "Profilo");
        ui.add_space(tokens::GAP_ROW * 0.5);
        for name in &profiles {
            if option_row(ui, &theme, name, *name == active).clicked() && *name != active {
                chosen = Some(name.clone());
            }
        }

        ui.add_space(tokens::GAP_ROW);
        ui.horizontal(|ui| {
            if ui.add(ActionButton::secondary("Nuovo profilo")).clicked() {
                do_new = true;
            }
            if ui
                .add(ActionButton::ghost("Elimina profilo").enabled(profiles.len() > 1))
                .clicked()
            {
                do_delete = true;
            }
        });

        ui.add_space(tokens::GAP_ROW * 2.0);
        section_label(ui, "Sensibilità");
        ui.add_space(tokens::GAP_ROW);

        let mut dpi_value = self.dpi;
        ui.horizontal(|ui| {
            numeric_value(ui, &dpi_value.to_string(), "DPI", 34.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut exact = dpi_value as i64;
                if number_field(ui, &mut exact, 100..=30000, "DPI", 62.0) {
                    dpi_value = exact as i32;
                }
                caption(ui, "Valore esatto");
            });
        });

        ui.add_space(tokens::GAP_ROW);
        let slider = PrecisionSlider::new("dpi_slider", self.dpi_slider, 100, 10000)
            .step(50)
            .fine_step(10)
            .unit("DPI")
            .dirty(self.is_dirty())
            .syncing(self.pending_dpi.is_some())
            .enabled(self.pending_dpi.is_none())
            .default_value(self.dpi.clamp(100, 10000))
            .show(ui, &theme);
        if slider.changed {
            dpi_value = slider.value;
        }

        ui.add_space(tokens::GAP_ROW);
        let preset_index = PRESETS.iter().position(|preset| *preset == dpi_value);
        let options: [(i32, &str); 6] = [
            (400, "400"),
            (800, "800"),
            (1200, "1200"),
            (1600, "1600"),
            (3200, "3200"),
            (6400, "6400"),
        ];
        let selected = preset_index.map(|index| PRESETS[index]);
        let segmented = SegmentedControl::new("dpi_presets", &options, selected).show(ui, &theme);
        if segmented.changed {
            if let Some(value) = segmented.selected {
                dpi_value = value;
            }
        }

        if dpi_value != self.dpi {
            self.request_dpi(dpi_value);
        }

        ui.add_space(tokens::GAP_ROW * 2.0);
        section_label(ui, "Stato");
        ui.add_space(tokens::GAP_ROW);
        let status = self.dpi_status.clone();
        ui.label(
            RichText::new(status)
                .font(ui_theme::font_small())
                .color(if self.dpi_status_ok {
                    theme.text_secondary
                } else {
                    theme.error
                }),
        );

        ui.add_space(tokens::GAP_ROW);
        let hotkey = self.settings.hotkey("switch_profile", "F7");
        inspector_row(ui, "Cambio profilo", false, |ui| {
            small_pill(ui, &theme, &hotkey, theme.accent);
        });
        caption(ui, "Funziona anche in gioco e in background.");

        if do_delete {
            self.modal = Some(Modal::DeleteProfile(self.active_profile.clone()));
        }
        if do_new {
            self.modal = Some(Modal::NewProfile(String::new()));
        }
        if let Some(name) = chosen {
            self.apply_profile(&name);
        }
    }
}
