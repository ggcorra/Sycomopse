//! Pagina Sensore: DPI, preset e profili.

use crate::app::{App, Modal};
use crate::ui::theme::{self, tokens, Theme};
use crate::ui::widgets::{
    badge::{badge, Tone},
    button::Button,
    card::card,
    input::number_input,
    segmented::SegmentedControl,
    setting_row::{setting_row, setting_row_last},
    slider::Slider,
    text,
};
use crate::views::common::{gap, section};
use eframe::egui::{self, Align2, FontId, Sense, Ui, Vec2};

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
    let range_text = format!("Da {dpi_min} a {dpi_max}");
    let presets: Vec<(i32, &str)> = PRESETS
        .iter()
        .copied()
        .filter(|(value, _)| *value >= dpi_min && *value <= dpi_max)
        .collect();

    section(ui, "Sensibilità");
    card(ui, |ui| {
        let font = FontId::new(tokens::font::DISPLAY_SIZE, theme::family_semibold());
        let (row, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), tokens::SPACE_8),
            Sense::hover(),
        );
        let value_text = dpi_value.to_string();
        let value_width = ui
            .painter()
            .layout_no_wrap(value_text.clone(), font.clone(), theme.text_primary)
            .size()
            .x;
        let baseline = row.bottom() - tokens::SPACE_1;
        ui.painter().text(
            egui::pos2(row.left(), baseline),
            Align2::LEFT_BOTTOM,
            value_text,
            font,
            theme.text_primary,
        );
        ui.painter().text(
            egui::pos2(row.left() + value_width + tokens::SPACE_1, baseline),
            Align2::LEFT_BOTTOM,
            "DPI",
            FontId::new(
                tokens::font::CAPTION_SIZE,
                theme::family_regular(),
            ),
            theme.text_muted,
        );

        ui.add_space(tokens::SPACE_3);
        let mut exact = dpi_value as i64;
        setting_row(ui, "Valore esatto", Some(&range_text), |ui| {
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
        .default_value(app.dpi.clamp(dpi_min, dpi_max))
        .enabled(app.pending_dpi.is_none())
        .show(ui, &theme);
        if slider.changed {
            dpi_value = slider.value;
        }

        ui.add_space(tokens::SPACE_2);
        if !presets.is_empty() {
            let selected = presets
                .iter()
                .position(|(preset, _)| *preset == dpi_value)
                .map(|index| presets[index].0);
            let segmented =
                SegmentedControl::new("dpi_presets", &presets, selected).show(ui, &theme);
            if segmented.changed {
                if let Some(value) = segmented.selected {
                    dpi_value = value;
                }
            }
        }
    });

    gap(ui);
    section(ui, "Profilo");
    card(ui, |ui| {
        text::caption(ui, "Il profilo attivo si cambia dalla barra in alto.");
        ui.add_space(tokens::SPACE_3);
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
    });

    gap(ui);
    section(ui, "Sistema");
    card(ui, |ui| {
        setting_row(ui, "Driver", None, |ui| {
            let driver = if app.device_driver.trim().is_empty() {
                "—".to_string()
            } else {
                app.device_driver.clone()
            };
            text::caption(ui, &driver);
        });
        let hotkey = app.settings.hotkey("switch_profile", "F7");
        setting_row_last(ui, "Scorciatoia cambio profilo", None, |ui| {
            badge(ui, &hotkey, Tone::Accent);
        });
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
