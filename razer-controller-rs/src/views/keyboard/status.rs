//! Pagine "Polling" e "Batteria".

use super::{chip, KbUi};
use crate::ui::theme::{self, tokens, Theme};
use crate::ui::widgets::{
    badge::{self, Tone},
    button::Button,
    text,
};
use crate::views::common::{bar, status};
use eframe::egui::{RichText, Ui};
use serde_json::{json, Value};

const POLLING_RATES: [u32; 7] = [125, 250, 500, 1000, 2000, 4000, 8000];

pub fn polling(kb: &mut KbUi, ui: &mut Ui, theme: &Theme) {
    let snapshot = &kb.snapshot;
    let current = snapshot.polling;
    // Le frequenze dichiarate dal driver, se le dichiara.
    let mut rates: Vec<u32> = snapshot
        .settings
        .iter()
        .filter(|s| s.id == "pollingRate")
        .flat_map(|s| &s.options)
        .filter_map(|o| o.value.as_u64())
        .map(|v| v as u32)
        .collect();
    if rates.is_empty() {
        rates = POLLING_RATES.to_vec();
    }
    let writable = snapshot.can_write("pollingRate");
    ui.label(
        RichText::new(current.map_or_else(|| "—".into(), |hz| format!("{hz} Hz")))
            .font(theme::font_numeric(48.0))
            .color(theme.text_primary),
    );
    let _ = text::hint(ui, "Frequenza letta dalla tastiera");
    ui.add_space(tokens::SPACE_3);
    if !writable {
        let _ = badge::status(ui, "Polling non configurabile", Tone::Warning);
    }
    let mut chosen = None;
    ui.add_enabled_ui(writable, |ui| {
        ui.horizontal_wrapped(|ui| {
            for hz in rates {
                if chip(ui, &format!("{hz} Hz"), current == Some(hz)) && current != Some(hz) {
                    chosen = Some(hz);
                }
            }
        });
    });
    if let Some(error) = &snapshot.polling_error {
        status(ui, error, false);
    }
    ui.add_space(tokens::SPACE_3);
    let reread = ui.add(Button::secondary("Rileggi la frequenza")).clicked();
    if let Some(hz) = chosen {
        kb.send("setPolling", json!(hz));
    }
    if reread {
        kb.send("polling", Value::Null);
    }
}

pub fn battery(kb: &mut KbUi, ui: &mut Ui, theme: &Theme) {
    let snapshot = &kb.snapshot;
    match &snapshot.battery {
        Some(battery) => {
            let level = battery.level.clamp(0, 100) as u8;
            let charging = battery.charging.unwrap_or(false);
            ui.label(
                RichText::new(format!("{level}%"))
                    .font(theme::font_numeric(48.0))
                    .color(theme.text_primary),
            );
            ui.allocate_ui([320.0, 8.0].into(), |ui| {
                let low = level <= 20 && !charging;
                let color = if low { theme.error } else { theme.accent };
                bar(ui, theme, f32::from(level) / 100.0, color);
            });
            ui.add_space(tokens::SPACE_2);
            let _ = text::caption(ui, if charging { "In carica" } else { "A batteria" });
        }
        None => {
            let _ = text::hint(
                ui,
                snapshot.battery_error.as_deref().unwrap_or(
                    "La tastiera non riporta il livello della batteria su questo collegamento.",
                ),
            );
        }
    }
    let _ = text::caption(ui, &format!("Collegamento: {}", snapshot.transport()));
    ui.add_space(tokens::SPACE_3);
    if ui.add(Button::secondary("Rileggi la batteria")).clicked() {
        kb.send("battery", Value::Null);
    }
}
