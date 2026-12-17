//! Pagina Sensore: DPI, preset e profili.

use crate::app::{App, Modal};
use crate::ui::theme::{tokens, Theme};
use crate::ui::widgets::{
    badge::keycap,
    button::Button,
    card::readout_frame,
    input::number_input,
    segmented::SegmentedControl,
    setting_row::{setting_row, setting_row_last},
    slider::Slider,
};
use crate::views::common::{gap, readout, section};
use eframe::egui::Ui;

/// Preset comuni: vengono filtrati sui limiti del mouse connesso.
const PRESETS: [(i32, &str); 6] = [
    (400, "400"),
    (800, "800"),
    (1200, "1200"),
    (1600, "1600"),
    (3200, "3200"),
    (6400, "6400"),
];

pub(crate) fn panel(app: &mut App, ui: &mut Ui) {
    let theme = Theme::load(ui.ctx());
    let mut dpi_value = app.dpi;
    let mut new_profile = false;
    let mut delete_profile = false;
    let dpi_min = app.dpi_min.max(1);
    let dpi_max = app.dpi_max.max(dpi_min + 1);
    let dpi_step = app.dpi_step.max(1);
    let presets: Vec<(i32, &str)> = PRESETS
        .iter()
        .copied()
        .filter(|(value, _)| *value >= dpi_min && *value <= dpi_max)
        .collect();
    let default_dpi = app.dpi.clamp(dpi_min, dpi_max);
    let enabled = app.pending_dpi.is_none();

    section(ui, "Sensibilità");
    readout_frame(ui, |ui| {
        let _ = readout(ui, &dpi_value.to_string(), "DPI", theme.text_primary);
        let mut exact = dpi_value as i64;
        setting_row(ui, "Valore esatto", |ui| {
            if number_input(
                ui,
                &mut exact,
                dpi_min as i64..=dpi_max as i64,
                "DPI",
                tokens::FIELD_W_DPI,
            ) {
                dpi_value = exact as i32;
            }
        });

        let slider = Slider::new(
            "dpi_slider",
            dpi_value.clamp(dpi_min, dpi_max),
            dpi_min,
            dpi_max,
        )
        .step(dpi_step)
        .fine_step((dpi_step / 5).max(1))
        .unit("DPI")
        .default_value(default_dpi)
        .enabled(enabled)
        .show(ui, &theme);
        if slider.changed {
            dpi_value = slider.value;
        }

        if !presets.is_empty() {
            ui.add_space(tokens::SPACE_2);
            let selected = presets
                .iter()
                .position(|(preset, _)| *preset == dpi_value)
                .map(|index| presets[index].0);
            let segmented = SegmentedControl::new("dpi_presets", &presets, selected)
                .mono(true)
                .show(ui, &theme);
            if segmented.changed {
                if let Some(value) = segmented.selected {
                    dpi_value = value;
                }
            }
        }
    });

    gap(ui);
    section(ui, "Profilo");
    ui.horizontal(|ui| {
        if ui.add(Button::secondary("Nuovo profilo")).clicked() {
            new_profile = true;
        }
        if ui
            .add(Button::danger("Elimina profilo").enabled(app.profiles.len() > 1))
            .clicked()
        {
            delete_profile = true;
        }
    });

    gap(ui);
    section(ui, "Sistema");
    let hotkey = app.settings.hotkey("switch_profile", "F7");
    setting_row_last(ui, "Scorciatoia cambio profilo", |ui| {
        let _ = keycap(ui, &hotkey);
    });

    if dpi_value != app.dpi {
        app.request_dpi(dpi_value);
    }
    if new_profile {
        app.modal = Some(Modal::NewProfile(String::new()));
    }
    if delete_profile {
        app.modal = Some(Modal::DeleteProfile(app.active_profile.clone()));
    }
}
