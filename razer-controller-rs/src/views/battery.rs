//! Pagina Batteria: carica, avviso di batteria scarica e informazioni.

use crate::app::App;
use crate::ui::icons::Icon;
use crate::ui::theme::{tokens, Theme};
use crate::ui::widgets::{
    badge::{self, Tone},
    button::Button,
    card::readout_frame,
    input::number_input,
    setting_row::{setting_row, setting_row_last},
    text,
    toggle::toggle,
};
use crate::views::common::{bar, gap, readout, section};
use eframe::egui::{self, Ui};

pub(crate) fn panel(app: &mut App, ui: &mut Ui) {
    let theme = Theme::load(ui.ctx());
    let (level, charging, has_data) = match app.battery {
        Some((level, _raw, charging)) => (level, charging, true),
        None => (0, false, false),
    };
    let low = has_data && level <= 20;
    let bar_color = if has_data { theme.accent } else { theme.text_muted };

    let mut refresh = false;
    let mut notify_enabled = app.notify_enabled;
    let mut notify_threshold = app.notify_threshold;

    section(ui, "Stato");
    readout_frame(ui, |ui| {
        ui.horizontal(|ui| {
            if has_data {
                let _ = readout(
                    ui,
                    &level.to_string(),
                    "%",
                    if low { theme.error } else { theme.text_primary },
                );
            } else {
                let _ = readout(ui, "—", "", theme.text_muted);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(Button::secondary("Aggiorna").icon(Icon::RotateCcw))
                    .clicked()
                {
                    refresh = true;
                }
            });
        });
        ui.add_space(tokens::SPACE_1);
        bar(
            ui,
            &theme,
            if has_data { level as f32 / 100.0 } else { 0.0 },
            bar_color,
        );
        ui.add_space(tokens::SPACE_3);
        if charging {
            let _ = badge::status(ui, "In carica", Tone::Success);
        } else if low {
            let _ = badge::status(ui, "Batteria scarica", Tone::Danger);
        } else if has_data {
            let _ = badge::status(ui, "A batteria", Tone::Neutral);
        } else {
            let _ = badge::status(ui, "In attesa", Tone::Neutral);
        }
    });

    gap(ui);
    section(ui, "Avviso di batteria scarica");
    setting_row(ui, "Avvisa sotto la soglia", |ui| {
        let _ = toggle(ui, &mut notify_enabled);
    });
    setting_row_last(ui, "Soglia (5–50%)", |ui| {
        let _ = number_input(ui, &mut notify_threshold, 5..=50, "%", tokens::FIELD_W_MD);
    });

    gap(ui);
    section(ui, "Informazioni");
    let model = app.device_product.trim();
    let model = if model.is_empty() || model.eq_ignore_ascii_case("mouse") {
        "—"
    } else {
        model
    };
    let identities = app.device_connected && (app.device_vid != 0 || app.device_pid != 0);
    if identities {
        setting_row(ui, "Modello", |ui| {
            let _ = text::caption(ui, model);
        });
        setting_row_last(ui, "Identificativi", |ui| {
            let _ = text::code(
                ui,
                &format!("VID {:04X} · PID {:04X}", app.device_vid, app.device_pid),
            );
        });
    } else {
        setting_row_last(ui, "Modello", |ui| {
            let _ = text::caption(ui, model);
        });
    }

    if refresh {
        app.poll_battery_hardware();
    }
    if notify_enabled != app.notify_enabled || notify_threshold != app.notify_threshold {
        app.notify_enabled = notify_enabled;
        app.notify_threshold = notify_threshold;
        app.settings.set_notifications(notify_enabled, notify_threshold);
    }
}
