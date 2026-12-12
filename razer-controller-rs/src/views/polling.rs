//! Polling Rate in stile vecchia app: card grandi, accento verde, stato dal mouse.

use crate::app::App;
use crate::views::ui::{group, page_header, secondary_button};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Layout, Response, RichText,
    Sense, Stroke, Vec2,
};

const RATES: [(i32, &str, &str, &str, &str); 3] = [
    (1000, "1000 Hz", "1 ms", "Massima reattività", "per il gaming"),
    (500, "500 Hz", "2 ms", "Buon compromesso", "con la batteria"),
    (125, "125 Hz", "8 ms", "Massima autonomia,", "uso ufficio"),
];

impl App {
    pub(crate) fn page_polling(&mut self, ui: &mut egui::Ui) {
        let c = self.colors;
        let current = self.polling;
        let mut clicked: Option<i32> = None;

        page_header(
            ui,
            &c,
            "⚡ Polling Rate",
            "Frequenza con cui il mouse invia la posizione del sensore al computer",
        );

        group(ui, &c, Some("Seleziona frequenza"), |ui| {
            let gap = 10.0;
            let width = ((ui.available_width() - gap * 2.0) / 3.0).max(130.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (rate, title, latency, line1, line2) in RATES {
                    if rate_card(
                        ui,
                        &c,
                        width,
                        rate,
                        title,
                        latency,
                        line1,
                        line2,
                        current == rate,
                    )
                    .clicked()
                    {
                        clicked = Some(rate);
                    }
                }
            });
            ui.add_space(10.0);
            ui.label(
                RichText::new("Il Viper V3 HyperSpeed supporta 125, 500 e 1000 Hz.")
                    .size(11.0)
                    .color(c.text_tertiary),
            );
        });

        if let Some(rate) = clicked {
            self.change_polling(rate);
        }

        ui.add_space(16.0);

        let status = self.polling_status.clone();
        let status_ok = self.polling_status_ok;
        let rate = self.polling;
        let connected = self.device_connected;
        let mut reread = false;

        group(ui, &c, Some("Stato del mouse"), |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Frequenza letta dal mouse")
                        .size(13.0)
                        .color(c.text),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{rate} Hz"))
                            .size(18.0)
                            .strong()
                            .color(if connected { c.accent } else { c.text_secondary }),
                    );
                });
            });
            ui.add_space(6.0);
            ui.label(
                RichText::new(&status)
                    .size(11.0)
                    .color(if status_ok { c.text_secondary } else { c.red }),
            );
            ui.add_space(10.0);
            if secondary_button(ui, &c, "Rileggi dal mouse").clicked() {
                reread = true;
            }
            ui.add_space(4.0);
            ui.label(
                RichText::new("Il valore arriva dal mouse via USB e non è una stima.")
                    .size(11.0)
                    .color(c.text_tertiary),
            );
        });

        if reread {
            self.read_polling();
        }

        if !connected {
            ui.add_space(16.0);
            let lines = self.device_scan.clone();
            let message = self.device_message.clone();
            let mut retry = false;

            group(ui, &c, Some("Diagnostica USB"), |ui| {
                ui.label(RichText::new(&message).size(11.0).color(c.red));
                ui.add_space(6.0);
                for line in &lines {
                    ui.label(RichText::new(line).size(11.0).color(c.text_tertiary));
                }
                ui.add_space(10.0);
                if secondary_button(ui, &c, "Riprova connessione").clicked() {
                    retry = true;
                }
            });

            if retry {
                self.retry_connection();
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn rate_card(
    ui: &mut egui::Ui,
    c: &crate::theme::Colors,
    width: f32,
    rate: i32,
    title: &str,
    latency: &str,
    line1: &str,
    line2: &str,
    selected: bool,
) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width, 136.0), Sense::click());
    let hovered = response.hovered();
    let background = if selected {
        c.nav_active_bg
    } else if hovered {
        c.control_hover
    } else {
        c.control_bg
    };
    let border = if selected { c.accent } else { c.border };
    let border_width = if selected { 2.0_f32 } else { 1.0_f32 };

    ui.painter().rect(
        rect,
        CornerRadius::same(10),
        background,
        Stroke::new(border_width, border),
        egui::StrokeKind::Inside,
    );

    if selected {
        let badge = egui::pos2(rect.right() - 18.0, rect.top() + 18.0);
        ui.painter().circle_filled(badge, 9.0, c.accent);
        ui.painter().text(
            badge,
            Align2::CENTER_CENTER,
            "✓",
            FontId::proportional(12.0),
            Color32::BLACK,
        );
    }

    let center_x = rect.center().x;
    ui.painter().text(
        egui::pos2(center_x, rect.top() + 30.0),
        Align2::CENTER_CENTER,
        title,
        FontId::proportional(18.0),
        if selected { c.accent } else { c.text },
    );
    ui.painter().text(
        egui::pos2(center_x, rect.top() + 58.0),
        Align2::CENTER_CENTER,
        format!("Latenza {latency}"),
        FontId::proportional(12.0),
        c.text_secondary,
    );
    ui.painter().text(
        egui::pos2(center_x, rect.top() + 86.0),
        Align2::CENTER_CENTER,
        line1,
        FontId::proportional(11.0),
        c.text_tertiary,
    );
    ui.painter().text(
        egui::pos2(center_x, rect.top() + 101.0),
        Align2::CENTER_CENTER,
        line2,
        FontId::proportional(11.0),
        c.text_tertiary,
    );

    let _ = rate;
    response.on_hover_cursor(CursorIcon::PointingHand)
}
