//! Pagina Polling: frequenza, lettura dal mouse e stato connessione.

use crate::app::App;
use crate::ui::icons::Icon;
use crate::ui::theme::{tokens, Theme};
use crate::ui::widgets::{
    badge::{self, Tone},
    button::Button,
    card::readout_frame,
    segmented::SegmentedControl,
    select::Select,
    setting_row::setting_row_last,
    text,
};
use crate::views::common::{bar, gap, readout, section, status};
use eframe::egui::Ui;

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
    readout_frame(ui, |ui| {
        let _ = readout(ui, &current.to_string(), "Hz", theme.text_primary);
        if options.len() <= 4 {
            let segmented = SegmentedControl::new("polling_rate", &options, Some(current))
                .mono(true)
                .show(ui, &theme);
            if segmented.changed {
                if let Some(rate) = segmented.selected {
                    app.change_polling(rate);
                }
            }
        } else {
            let select = Select::new("polling_rate", &options, Some(current))
                .width(ui.available_width())
                .mono(true)
                .show(ui, &theme);
            if select.changed {
                if let Some(rate) = select.selected {
                    app.change_polling(rate);
                }
            }
        }
    });

    gap(ui);
    section(ui, "Lettura");
    let max_rate = rates.iter().copied().max().unwrap_or(current).max(1);
    bar(
        ui,
        &theme,
        current as f32 / max_rate as f32,
        if connected { theme.accent } else { theme.text_muted },
    );
    ui.add_space(tokens::SPACE_2);
    let latency = ((1000.0 / current.max(1) as f32) * 1000.0).round() / 1000.0;
    setting_row_last(ui, "Latenza nominale", |ui| {
        let _ = text::data(ui, &format!("{latency} ms"));
    });
    ui.add_space(tokens::SPACE_1);
    status(ui, &app.polling_status, app.polling_status_ok);
    ui.add_space(tokens::SPACE_3);
    if ui
        .add(Button::secondary("Rileggi").icon(Icon::RotateCcw))
        .clicked()
    {
        reread = true;
    }

    if !connected {
        gap(ui);
        section(ui, "Connessione");
        let (label, tone) = if app.device_connecting {
            ("Connessione in corso", Tone::Warning)
        } else {
            ("Non collegato", Tone::Neutral)
        };
        let _ = badge::status(ui, label, tone);
        ui.add_space(tokens::SPACE_3);
        if ui
            .add(Button::secondary("Riprova connessione").icon(Icon::RotateCcw))
            .clicked()
        {
            retry = true;
        }
    }

    if reread {
        app.read_polling();
    }
    if retry {
        app.retry_connection();
    }
}
