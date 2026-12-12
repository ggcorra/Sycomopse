//! Fase 2: shell a quattro zone.
//!
//! Rail a sinistra (dispositivo, batteria, sezioni), stage al centro con la
//! pagina attiva, inspector a destra (letture del mouse), status strip in basso
//! con stato di sincronizzazione e azioni di scrittura.
//!
//! Le pagine legacy restano nello stage fino alla Fase 4.

use crate::app::{App, Page};
use crate::ui::theme::{self, tokens, Theme};
use crate::ui::widgets::{
    caption, connection_led, inspector_row, numeric_value, progress_track, section_label,
    small_pill, status_led, ActionButton,
};
use eframe::egui::{self, CornerRadius, Rect, RichText, Stroke, Vec2};

pub(crate) fn draw(app: &mut App, ctx: &egui::Context) {
    let theme = Theme::load(ctx);

    egui::TopBottomPanel::bottom("status_strip")
        .exact_height(tokens::STATUS_BAR_H)
        .frame(panel_frame(&theme))
        .show(ctx, |ui| status_strip(app, ui, &theme));

    egui::SidePanel::left("rail")
        .exact_width(tokens::RAIL_W)
        .resizable(false)
        .frame(panel_frame(&theme))
        .show(ctx, |ui| rail(app, ui, &theme));

    egui::SidePanel::right("inspector")
        .exact_width(tokens::INSPECTOR_W)
        .resizable(false)
        .frame(panel_frame(&theme))
        .show(ctx, |ui| inspector(app, ui, &theme));

    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(theme.canvas))
        .show(ctx, |ui| stage(app, ui));
}

fn panel_frame(theme: &Theme) -> egui::Frame {
    egui::Frame::NONE
        .fill(theme.panel)
        .stroke(Stroke::new(tokens::BORDER_WIDTH, theme.border_subtle))
        .inner_margin(egui::Margin::ZERO)
}

// ---------------------------------------------------------------------------
// RAIL
// ---------------------------------------------------------------------------
fn rail(app: &mut App, ui: &mut egui::Ui, theme: &Theme) {
    ui.add_space(tokens::PAD_PANEL);

    ui.horizontal(|ui| {
        ui.add_space(tokens::PAD_PANEL);
        ui.label(
            RichText::new("RAZER")
                .font(theme::font_section())
                .color(theme.accent),
        );
        ui.label(
            RichText::new("CONTROL")
                .font(theme::font_section())
                .color(theme.text_secondary),
        );
    });
    ui.horizontal(|ui| {
        ui.add_space(tokens::PAD_PANEL);
        ui.label(
            RichText::new("VIPER V3 HYPERSPEED")
                .font(theme::font_small())
                .color(theme.text_muted),
        );
    });

    ui.add_space(tokens::PAD_PANEL);
    rule(ui, theme);
    ui.add_space(tokens::PAD_PANEL);

    ui.horizontal(|ui| {
        ui.add_space(tokens::PAD_PANEL);
        connection_led(ui, theme, app.device_connected, app.device_connecting);
        ui.add_space(tokens::GAP_ROW * 0.5);
        let (text, color) = if app.device_connected {
            ("2.4 GHZ · COLLEGATO", theme.text_secondary)
        } else if app.device_connecting {
            ("RICERCA HARDWARE", theme.dirty)
        } else {
            ("NON COLLEGATO", theme.error)
        };
        ui.label(RichText::new(text).font(theme::font_small()).color(color));
    });

    ui.add_space(tokens::GAP_ROW);
    let battery_color = match app.battery {
        Some((_level, _raw, true)) => theme.synced,
        Some((level, _raw, false)) if level <= 20 => theme.dirty,
        Some(_) => theme.text_secondary,
        None => theme.text_muted,
    };
    ui.horizontal(|ui| {
        ui.add_space(tokens::PAD_PANEL);
        match app.battery {
            Some((level, _raw, charging)) => {
                numeric_value(ui, &level.to_string(), "%", tokens::SIZE_NUMERIC);
                if charging {
                    ui.add_space(tokens::GAP_ROW * 0.5);
                    ui.label(
                        RichText::new("IN CARICA")
                            .font(theme::font_small())
                            .color(theme.synced),
                    );
                }
            }
            None => {
                ui.label(
                    RichText::new("-- %")
                        .font(theme::font_numeric(tokens::SIZE_NUMERIC))
                        .color(theme.text_muted),
                );
            }
        }
    });
    ui.horizontal(|ui| {
        ui.add_space(tokens::PAD_PANEL);
        let fraction = app
            .battery
            .map(|(level, _raw, _charging)| level as f32 / 100.0)
            .unwrap_or(0.0);
        progress_track(ui, theme, fraction, battery_color);
    });

    ui.add_space(tokens::PAD_PANEL);
    rule(ui, theme);
    ui.add_space(tokens::PAD_PANEL);
    ui.horizontal(|ui| {
        ui.add_space(tokens::PAD_PANEL);
        section_label(ui, "Sezioni");
    });

    let items: [(&str, &str, Page); 5] = [
        ("01", "Sensore", Page::Dpi),
        ("02", "Polling", Page::Polling),
        ("03", "Tasti", Page::Remap),
        ("04", "Macro", Page::Macro),
        ("05", "Batteria", Page::Battery),
    ];
    for (index, label, page) in items {
        if nav_item(ui, theme, index, label, app.page == page).clicked() {
            app.page = page;
        }
    }

    let footer = ui.available_height() - 62.0;
    if footer > 0.0 {
        ui.add_space(footer);
    }
    ui.horizontal(|ui| {
        ui.add_space(tokens::PAD_PANEL);
        ui.vertical(|ui| {
            caption(ui, "PROFILO");
            ui.label(
                RichText::new(&app.active_profile)
                    .font(theme::font_label())
                    .color(theme.text_primary),
            );
            caption(ui, "F7 cambia profilo");
        });
    });
    ui.horizontal(|ui| {
        ui.add_space(tokens::PAD_PANEL);
        ui.label(
            RichText::new("v2.0.0")
                .font(theme::font_small())
                .color(theme.text_muted),
        );
    });
    ui.add_space(tokens::PAD_PANEL);
}

fn nav_item(ui: &mut egui::Ui, theme: &Theme, index: &str, label: &str, active: bool) -> egui::Response {
    let width = ui.available_width();
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width, tokens::ROW_H), egui::Sense::click());

    if active {
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, theme.accent_tint);
        let bar = Rect::from_min_size(
            rect.left_top(),
            Vec2::new(tokens::BORDER_WIDTH * 2.0, rect.height()),
        );
        ui.painter().rect_filled(bar, CornerRadius::ZERO, theme.accent);
    } else if response.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, theme.elevated);
    }

    let index_color = if active { theme.accent } else { theme.text_muted };
    let index_galley = ui.painter().layout_no_wrap(
        index.to_owned(),
        theme::font_numeric(tokens::SIZE_SMALL),
        index_color,
    );
    ui.painter().galley(
        egui::pos2(
            rect.left() + tokens::PAD_PANEL,
            rect.center().y - index_galley.size().y * 0.5,
        ),
        index_galley,
        index_color,
    );

    let text_color = if active {
        theme.text_primary
    } else {
        theme.text_secondary
    };
    let label_galley =
        ui.painter()
            .layout_no_wrap(label.to_owned(), theme::font_label(), text_color);
    ui.painter().galley(
        egui::pos2(
            rect.left() + tokens::PAD_PANEL + tokens::PAD_PANEL * 2.0,
            rect.center().y - label_galley.size().y * 0.5,
        ),
        label_galley,
        text_color,
    );

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

// ---------------------------------------------------------------------------
// INSPECTOR
// ---------------------------------------------------------------------------
fn inspector(app: &mut App, ui: &mut egui::Ui, theme: &Theme) {
    ui.add_space(tokens::PAD_PANEL);
    ui.horizontal(|ui| {
        ui.add_space(tokens::PAD_PANEL);
        section_label(ui, "Lettura dispositivo");
    });

    let dpi_dirty = app.device_connected && app.device_dpi.is_some_and(|dpi| dpi != app.dpi);
    let polling_dirty =
        app.device_connected && app.device_polling.is_some_and(|rate| rate != app.polling);

    ui.add_space(tokens::GAP_ROW * 0.5);
    ui.horizontal(|ui| {
        ui.add_space(tokens::PAD_PANEL);
        ui.vertical(|ui| {
            ui.set_width((ui.available_width() - tokens::PAD_PANEL).max(0.0));

            inspector_row(ui, "DPI", dpi_dirty, |ui| {
                numeric_value(ui, &app.dpi.to_string(), "DPI", tokens::SIZE_NUMERIC);
            });
            inspector_row(ui, "Polling", polling_dirty, |ui| {
                numeric_value(ui, &app.polling.to_string(), "Hz", tokens::SIZE_NUMERIC);
            });
            inspector_row(ui, "Batteria", false, |ui| match app.battery {
                Some((level, _raw, _charging)) => {
                    numeric_value(ui, &level.to_string(), "%", tokens::SIZE_NUMERIC);
                }
                None => {
                    ui.label(
                        RichText::new("--")
                            .font(theme::font_numeric(tokens::SIZE_NUMERIC))
                            .color(theme.text_muted),
                    );
                }
            });
            inspector_row(ui, "Ricarica", false, |ui| {
                let text = match app.battery {
                    Some((_level, _raw, true)) => "In corso",
                    Some((_level, _raw, false)) => "A batteria",
                    None => "--",
                };
                ui.label(
                    RichText::new(text)
                        .font(theme::font_label())
                        .color(theme.text_primary),
                );
            });
            inspector_row(ui, "Profilo", false, |ui| {
                ui.label(
                    RichText::new(&app.active_profile)
                        .font(theme::font_label())
                        .color(theme.text_primary),
                );
            });
            inspector_row(ui, "Stato", false, |ui| {
                let (text, color) = if app.device_connected {
                    ("CONNESSO", theme.synced)
                } else if app.device_connecting {
                    ("RICERCA", theme.dirty)
                } else {
                    ("SOFTWARE", theme.text_muted)
                };
                small_pill(ui, theme, text, color);
            });

            ui.add_space(tokens::GAP_ROW * 2.0);
            section_label(ui, "Sincronizzazione");
            if app.device_connected {
                caption(ui, "Ctrl+S scrive DPI e polling sul mouse.");
            } else {
                caption(ui, "Mouse non collegato: i valori restano in locale.");
            }
            caption(ui, "Ctrl+Z riporta i valori letti dal mouse.");

            ui.add_space(tokens::GAP_ROW);
            caption(ui, &app.dpi_status);
            caption(ui, &app.polling_status);
            if !app.device_connected && !app.device_message.is_empty() {
                ui.add_space(tokens::GAP_ROW);
                caption(ui, &app.device_message);
            }
        });
    });
}

// ---------------------------------------------------------------------------
// STATUS STRIP
// ---------------------------------------------------------------------------
fn status_strip(app: &mut App, ui: &mut egui::Ui, theme: &Theme) {
    let dirty = app.is_dirty();
    let (text, color) = if app.device_connected {
        (
            format!("{} · 2.4 GHZ", app.device_product.to_uppercase()),
            theme.synced,
        )
    } else if app.device_connecting {
        ("RICERCA HARDWARE".to_string(), theme.dirty)
    } else {
        (short(&app.device_message, 64), theme.error)
    };

    let mut do_write = false;
    let mut do_revert = false;

    ui.horizontal_centered(|ui| {
        ui.add_space(tokens::PAD_PANEL);
        status_led(ui, color);
        ui.add_space(tokens::GAP_ROW * 0.5);
        ui.label(
            RichText::new(text)
                .font(theme::font_small())
                .color(theme.text_secondary),
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(tokens::PAD_PANEL);
            do_write = ui
                .add(
                    ActionButton::primary("Scrivi sul dispositivo")
                        .enabled(app.device_connected)
                        .dirty(dirty)
                        .min_width(150.0),
                )
                .clicked();
            ui.add_space(tokens::GAP_ROW * 0.5);
            do_revert = ui
                .add(ActionButton::secondary("Ripristina").enabled(dirty))
                .clicked();
            ui.add_space(tokens::GAP_ROW);
            let (sync, sync_color) = if !app.device_connected {
                ("LOCALE", theme.text_muted)
            } else if dirty {
                ("MODIFICHE NON SALVATE", theme.dirty)
            } else {
                ("SINCRONIZZATO", theme.synced)
            };
            ui.label(
                RichText::new(sync)
                    .font(theme::font_numeric(tokens::SIZE_SMALL))
                    .color(sync_color),
            );
            ui.add_space(tokens::GAP_ROW * 0.5);
            ui.label(
                RichText::new("Ctrl+S / Ctrl+Z")
                    .font(theme::font_small())
                    .color(theme.text_muted),
            );
        });
    });

    if do_revert {
        app.revert_to_device();
    }
    if do_write {
        app.write_to_device();
    }
}

// ---------------------------------------------------------------------------
// STAGE
// ---------------------------------------------------------------------------
fn stage(app: &mut App, ui: &mut egui::Ui) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::NONE
                .inner_margin(egui::Margin {
                    left: (tokens::PAD_PANEL * 2.0) as i8,
                    right: (tokens::PAD_PANEL * 2.0) as i8,
                    top: (tokens::PAD_PANEL * 1.5) as i8,
                    bottom: (tokens::PAD_PANEL * 2.0) as i8,
                })
                .show(ui, |ui| {
                    let available = ui.available_width();
                    let width = available.min(900.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.add_space(((available - width) * 0.5).max(0.0));
                        ui.vertical(|ui| {
                            ui.set_width(width);
                            match app.page {
                                Page::Dpi => app.page_dpi(ui),
                                Page::Polling => app.page_polling(ui),
                                Page::Remap => app.page_remap(ui),
                                Page::Macro => app.page_macro(ui),
                                Page::Battery => app.page_battery(ui),
                            }
                        });
                    });
                });
        });
}

// ---------------------------------------------------------------------------
// Aiutanti di disegno
// ---------------------------------------------------------------------------
fn rule(ui: &egui::Ui, theme: &Theme) {
    let y = ui.cursor().top();
    ui.painter().hline(
        ui.max_rect().x_range(),
        y,
        Stroke::new(tokens::BORDER_WIDTH, theme.border_subtle),
    );
}

fn short(text: &str, max: usize) -> String {
    let mut chars = text.chars();
    let mut out: String = chars.by_ref().take(max).collect();
    if chars.next().is_some() {
        out.push_str("...");
    }
    out.to_uppercase()
}
