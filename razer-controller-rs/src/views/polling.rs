//! Pagina Polling: frequenza, lettura dal mouse e diagnostica USB.

use crate::app::App;
use crate::ui::icons::Icon;
use crate::ui::theme::{self, tokens, Theme};
use crate::ui::widgets::{
    button::Button, card::card, segmented::SegmentedControl, select::Select, text,
};
use crate::views::common::{bar, gap, section, status};
use eframe::egui::{self, FontId, RichText, Ui};

pub(crate) fn panel(app: &mut App, ui: &mut Ui) {
    let theme = Theme::load(ui.ctx());
    let current = app.polling;
    let connected = app.device_connected;
    let mut reread = false;
    let mut retry = false;

    let mut rates: Vec<i32> = app.polling_rates.clone();
    if rates.is_empty() {
        rates = vec![1000, 500, 125];
    }
    if current > 0 && !rates.contains(&current) {
        rates.push(current);
    }
    rates.sort_unstable_by(|a, b| b.cmp(a));
    rates.dedup();
    let labels: Vec<String> = rates.iter().map(|rate| format!("{rate} Hz")).collect();
    let options: Vec<(i32, &str)> = rates
        .iter()
        .zip(labels.iter())
        .map(|(rate, label)| (*rate, label.as_str()))
        .collect();

    section(ui, "Frequenza");
    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(current.to_string())
                    .font(FontId::new(
                        tokens::font::DISPLAY_SIZE,
                        theme::family_semibold(),
                    ))
                    .color(theme.text_primary),
            );
            ui.add_space(tokens::SPACE_1);
            ui.label(
                RichText::new("Hz")
                    .font(FontId::new(
                        tokens::font::CAPTION_SIZE,
                        theme::family_regular(),
                    ))
                    .color(theme.text_muted),
            );
        });
        ui.add_space(tokens::SPACE_3);
        if options.len() <= 4 {
            let segmented = SegmentedControl::new("polling_rate", &options, Some(current))
                .show(ui, &theme);
            if segmented.changed {
                if let Some(rate) = segmented.selected {
                    app.change_polling(rate);
                }
            }
        } else {
            let select = Select::new("polling_rate", &options, Some(current))
                .width(160.0)
                .show(ui, &theme);
            if select.changed {
                if let Some(rate) = select.selected {
                    app.change_polling(rate);
                }
            }
        }
        ui.add_space(tokens::SPACE_2);
        let supported = options
            .iter()
            .map(|(_, label)| *label)
            .collect::<Vec<_>>()
            .join(", ");
        text::hint(ui, &format!("Frequenze disponibili: {supported}."));
    });

    gap(ui);
    section(ui, "Lettura dal mouse");
    card(ui, |ui| {
        ui.horizontal(|ui| {
            text::label(ui, "Valore letto");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(Button::secondary("Rileggi").icon(Icon::RotateCcw))
                    .clicked()
                {
                    reread = true;
                }
            });
        });
        ui.add_space(tokens::SPACE_2);
        let max_rate = rates.iter().copied().max().unwrap_or(current).max(1);
        bar(
            ui,
            &theme,
            current as f32 / max_rate as f32,
            if connected { theme.accent } else { theme.text_muted },
        );
        ui.add_space(tokens::SPACE_1);
        let latency = ((1000.0 / current.max(1) as f32) * 1000.0).round() / 1000.0;
        text::hint(ui, &format!("Latenza nominale {latency} ms."));
        status(ui, &app.polling_status, app.polling_status_ok);
    });

    if !connected {
        gap(ui);
        section(ui, "Diagnostica USB");
        card(ui, |ui| {
            text::caption(ui, &app.device_message);
            for line in &app.device_scan {
                ui.add_space(tokens::SPACE_1);
                text::hint(ui, line);
            }
            ui.add_space(tokens::SPACE_3);
            if ui
                .add(Button::secondary("Riprova connessione").icon(Icon::RotateCcw))
                .clicked()
            {
                retry = true;
            }
        });
    }

    if reread {
        app.read_polling();
    }
    if retry {
        app.retry_connection();
    }
}
