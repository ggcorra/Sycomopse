//! Pagina Polling: frequenza, lettura dal mouse e diagnostica USB.

use crate::app::App;
use crate::ui::icons::Icon;
use crate::ui::theme::{self, tokens, Theme};
use crate::ui::widgets::{
    button::Button, card::card, segmented::SegmentedControl, text,
};
use crate::views::common::{bar, gap, section, status};
use eframe::egui::{self, FontId, RichText, Ui};

const RATES: [(i32, &str); 3] = [(1000, "1000 Hz"), (500, "500 Hz"), (125, "125 Hz")];

pub(crate) fn panel(app: &mut App, ui: &mut Ui) {
    let theme = Theme::load(ui.ctx());
    let current = app.polling;
    let connected = app.device_connected;
    let mut reread = false;
    let mut retry = false;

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
        let segmented =
            SegmentedControl::new("polling_rate", &RATES, Some(current)).show(ui, &theme);
        if segmented.changed {
            if let Some(rate) = segmented.selected {
                app.change_polling(rate);
            }
        }
        ui.add_space(tokens::SPACE_2);
        text::hint(
            ui,
            "Solo 125, 500 e 1000 Hz: il Viper V3 HyperSpeed non supporta 250 Hz.",
        );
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
        bar(
            ui,
            &theme,
            current as f32 / 1000.0,
            if connected { theme.accent } else { theme.text_muted },
        );
        ui.add_space(tokens::SPACE_1);
        let latency = match current {
            500 => "2 ms",
            125 => "8 ms",
            _ => "1 ms",
        };
        text::hint(ui, &format!("Latenza nominale {latency}."));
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
