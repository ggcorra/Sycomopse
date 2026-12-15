//! Pagina Batteria: carica, avviso di batteria scarica e informazioni.

use crate::app::App;
use crate::ui::icons::Icon;
use crate::ui::theme::{self, tokens, Theme};
use crate::ui::widgets::{
    badge::{badge, Tone},
    button::Button,
    card::card,
    input::number_input,
    setting_row::{setting_row, setting_row_last},
    text,
    toggle::toggle,
};
use crate::views::common::{bar, gap, section};
use eframe::egui::{self, FontId, RichText, Ui};

pub(crate) fn panel(app: &mut App, ui: &mut Ui) {
    let theme = Theme::load(ui.ctx());
    let (level, raw, charging, has_data) = match app.battery {
        Some((level, raw, charging)) => (level, raw, charging, true),
        None => (0, 0, false, false),
    };
    let low = has_data && level <= 20;
    let bar_color = if has_data { theme.accent } else { theme.text_muted };

    let mut refresh = false;
    let mut notify_enabled = app.notify_enabled;
    let mut notify_threshold = app.notify_threshold;

    section(ui, "Stato");
    card(ui, |ui| {
        ui.horizontal(|ui| {
            if has_data {
                ui.label(
                    RichText::new(level.to_string())
                        .font(FontId::new(
                            tokens::font::DISPLAY_SIZE,
                            theme::family_semibold(),
                        ))
                        .color(if low { theme.error } else { theme.text_primary }),
                );
                ui.add_space(tokens::SPACE_1);
                ui.label(
                    RichText::new("%")
                        .font(FontId::new(
                            tokens::font::CAPTION_SIZE,
                            theme::family_regular(),
                        ))
                        .color(if low { theme.error } else { theme.text_muted }),
                );
            } else {
                text::hint(ui, "—");
            }
            ui.add_space(tokens::SPACE_2);
            if charging {
                badge(ui, "IN CARICA", Tone::Success);
            } else if has_data {
                badge(ui, "A BATTERIA", Tone::Neutral);
            } else {
                badge(ui, "IN ATTESA", Tone::Neutral);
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
        ui.add_space(tokens::SPACE_3);
        bar(ui, &theme, level as f32 / 100.0, bar_color);
        ui.add_space(tokens::SPACE_1);
        if has_data {
            text::hint(ui, &format!("Valore hardware {raw} su 255."));
        } else {
            text::hint(ui, "In attesa di lettura dal dispositivo.");
        }
    });

    gap(ui);
    section(ui, "Avviso di batteria scarica");
    card(ui, |ui| {
        setting_row(ui, "Avvisa sotto la soglia", None, |ui| {
            toggle(ui, &mut notify_enabled);
        });
        setting_row(ui, "Soglia", Some("Da 5% a 50%"), |ui| {
            number_input(ui, &mut notify_threshold, 5..=50, "%", tokens::FIELD_W_MD);
        });
    });

    gap(ui);
    section(ui, "Informazioni");
    card(ui, |ui| {
        setting_row(ui, "Modello", None, |ui| {
            text::caption(ui, &app.device_product);
        });
        setting_row(ui, "Identificativi", None, |ui| {
            text::hint(ui, "VID 0x1532 · PID 0x00B8");
        });
        setting_row(ui, "Protocollo", None, |ui| {
            text::hint(ui, "Feature report Razer da 90 byte");
        });
        setting_row_last(ui, "Connessione", None, |ui| {
            let text = if app.device_connected {
                "Wireless 2.4 GHz"
            } else {
                "Non connesso"
            };
            text::caption(ui, text);
        });
    });

    if refresh {
        app.poll_battery_hardware();
    }
    if notify_enabled != app.notify_enabled || notify_threshold != app.notify_threshold {
        app.notify_enabled = notify_enabled;
        app.notify_threshold = notify_threshold;
        app.settings.set_notifications(notify_enabled, notify_threshold);
    }
}
