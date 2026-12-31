//! Selettore dispositivi (stile Logitech G HUB): schede di mouse e tastiere
//! collegati, più le pagine Audio e cuffie e Illuminazione, sempre presenti.

use crate::app::App;
use crate::ui::icons::{self, battery_icon, Icon};
use crate::ui::theme::{self, tokens, Theme};
use crate::ui::widgets::button::Button;
use eframe::egui::{
    self, Align, Align2, CornerRadius, FontId, Layout, RichText, ScrollArea, Sense, Stroke,
    StrokeKind, Ui, Vec2,
};

#[derive(Clone, Copy, PartialEq)]
enum Tipo {
    Mouse,
    Tastiera,
    Cuffie,
    Luci,
}

#[derive(Clone)]
struct Card {
    key: String,
    name: String,
    subtitle: String,
    detail: String,
    icon: Icon,
    tipo: Tipo,
    battery: Option<(u8, bool)>,
    active: bool,
    busy: bool,
}

pub(crate) fn draw(app: &mut App, ctx: &egui::Context) {
    let theme = Theme::load(ctx);
    let mut cards: Vec<Card> = Vec::new();

    for mouse in &app.mouse_cards {
        let connected = mouse.key == app.device_key && app.device_connected;
        let name = if connected && !app.device_product.trim().is_empty() {
            app.device_product.to_uppercase()
        } else {
            mouse.name.to_uppercase()
        };
        let brand = mouse
            .brands
            .first()
            .cloned()
            .unwrap_or_else(|| "OpenMouse".into());
        cards.push(Card {
            key: mouse.key.clone(),
            name,
            subtitle: format!("Mouse · {brand}"),
            detail: if connected {
                format!("{} DPI · {} Hz", app.dpi, app.polling)
            } else {
                "Collegato via USB / wireless".into()
            },
            icon: Icon::Mouse,
            tipo: Tipo::Mouse,
            battery: if connected {
                app.battery.map(|(level, _, charging)| (level, charging))
            } else {
                None
            },
            active: connected && app.view == crate::app::ViewMode::Mouse,
            busy: app.device_connecting && mouse.key == app.device_key,
        });
    }

    for keyboard in &app.kb_cards {
        let connected = app
            .kb_ui
            .as_ref()
            .is_some_and(|ui| ui.snapshot.key == keyboard.key);
        let connecting = app
            .kb_connecting
            .as_deref()
            .is_some_and(|key| key == keyboard.key);
        let protocol = keyboard
            .best_candidate()
            .map(|c| c.name.clone())
            .unwrap_or_default();
        let brand = if keyboard.manufacturer.trim().is_empty() {
            keyboard
                .best_candidate()
                .map(|c| c.status.clone())
                .unwrap_or_default()
        } else {
            keyboard.manufacturer.clone()
        };
        let detail = match keyboard.transport_hint.as_str() {
            "bluetooth" => "Bluetooth".to_string(),
            "2.4ghz" => "Wireless 2.4 GHz".to_string(),
            "usb" => {
                if protocol.is_empty() {
                    "USB".to_string()
                } else {
                    format!("USB · {protocol}")
                }
            }
            _ => protocol,
        };
        let battery = if connected {
            app.kb_ui.as_ref().and_then(|ui| {
                ui.snapshot
                    .battery
                    .as_ref()
                    .map(|b| (b.level.clamp(0, 100) as u8, b.charging.unwrap_or(false)))
            })
        } else {
            None
        };
        cards.push(Card {
            key: keyboard.key.clone(),
            name: keyboard.product_name.to_uppercase(),
            subtitle: format!("Tastiera · {brand}").trim_end_matches(" · ").to_string(),
            detail,
            icon: Icon::Keyboard,
            tipo: Tipo::Tastiera,
            battery,
            active: connected && app.view == crate::app::ViewMode::Keyboard,
            busy: connecting,
        });
    }

    let nessun_dispositivo = cards.is_empty();
    for (tipo, nome, sottotitolo, dettaglio, icon) in [
        (
            Tipo::Cuffie,
            "AUDIO E CUFFIE",
            "Equalizzatore, surround, microfono",
            app.cuffie.dettaglio(),
            Icon::Headphones,
        ),
        (
            Tipo::Luci,
            "ILLUMINAZIONE",
            "RGB di tutte le periferiche",
            app.luci.dettaglio(),
            Icon::Lightbulb,
        ),
    ] {
        cards.push(Card {
            key: String::new(),
            name: nome.into(),
            subtitle: sottotitolo.into(),
            detail: dettaglio,
            icon,
            tipo,
            battery: None,
            active: false,
            busy: false,
        });
    }

    let mut pick: Option<Card> = None;
    let mut refresh = false;

    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(theme.canvas))
        .show(ctx, |ui| {
            ui.add_space(tokens::SPACE_6);
            ui.horizontal(|ui| {
                ui.add_space(tokens::PAGE_PAD);
                ui.label(
                    RichText::new("Dispositivi")
                        .font(FontId::new(tokens::font::H1_SIZE, theme::family_semibold()))
                        .color(theme.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(tokens::PAGE_PAD);
                    if ui
                        .add(
                            Button::secondary("Aggiorna")
                                .icon(Icon::RotateCcw)
                                .enabled(!app.kb_scanning && app.kb_connecting.is_none()),
                        )
                        .clicked()
                    {
                        refresh = true;
                    }
                    if app.kb_scanning {
                        ui.add_space(tokens::SPACE_3);
                        ui.label(
                            RichText::new("Ricerca tastiere...")
                                .font(theme::font_small())
                                .color(theme.text_secondary),
                        );
                    }
                });
            });
            ui.add_space(tokens::SPACE_2);
            ui.horizontal(|ui| {
                ui.add_space(tokens::PAGE_PAD);
                ui.label(
                    RichText::new("Scegli il dispositivo da configurare")
                        .font(theme::font_small())
                        .color(theme.text_secondary),
                );
            });
            if let Some(error) = app.kb_error.clone() {
                ui.add_space(tokens::SPACE_2);
                ui.horizontal(|ui| {
                    ui.add_space(tokens::PAGE_PAD);
                    ui.label(
                        RichText::new(format!("Tastiere: {error}"))
                            .font(theme::font_small())
                            .color(theme.error),
                    );
                });
            }
            ui.add_space(tokens::SPACE_6);

            ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if nessun_dispositivo {
                        ui.add_space(tokens::SPACE_6);
                        ui.horizontal(|ui| {
                            ui.add_space(tokens::PAGE_PAD);
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new("Nessun mouse o tastiera supportati")
                                        .font(theme::font_label())
                                        .color(theme.text_primary),
                                );
                                ui.add_space(tokens::SPACE_1);
                                ui.label(
                                    RichText::new(
                                        "Collega un mouse supportato da OpenMouse o una tastiera supportata da OpenKey e premi Aggiorna.",
                                    )
                                    .font(theme::font_small())
                                    .color(theme.text_secondary),
                                );
                            });
                        });
                        ui.add_space(tokens::SPACE_6);
                    }
                    let avail = (ui.available_width() - tokens::PAGE_PAD * 2.0).max(260.0);
                    let gap = tokens::SPACE_4;
                    let cols = if avail > 1000.0 {
                        3
                    } else if avail > 640.0 {
                        2
                    } else {
                        1
                    };
                    let card_w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).max(260.0);
                    let card_h = 320.0;
                    ui.horizontal(|ui| {
                        ui.add_space(tokens::PAGE_PAD);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::splat(gap);
                            for row in cards.chunks(cols) {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = gap;
                                    for card in row {
                                        if card_view(ui, &theme, card, card_w, card_h).clicked()
                                            && !card.busy
                                        {
                                            pick = Some(card.clone());
                                        }
                                    }
                                });
                            }
                        });
                    });
                    ui.add_space(tokens::SPACE_8);
                });
        });

    if refresh {
        app.open_picker();
    }
    if let Some(card) = pick {
        match card.tipo {
            Tipo::Mouse => app.pick_mouse(&card.key),
            Tipo::Tastiera => app.pick_keyboard(&card.key),
            Tipo::Cuffie => {
                app.cuffie.apri();
                app.view = crate::app::ViewMode::Cuffie;
            }
            Tipo::Luci => {
                app.luci.apri();
                app.view = crate::app::ViewMode::Luci;
            }
        }
    }
}

fn card_view(ui: &mut Ui, theme: &Theme, card: &Card, w: f32, h: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let hovered = response.hovered() || card.active;
    let painter = ui.painter();

    painter.rect(
        rect,
        CornerRadius::same(10),
        if hovered { theme.surface } else { theme.panel },
        Stroke::new(
            1.0_f32,
            if hovered {
                theme.border_active
            } else {
                theme.border_subtle
            },
        ),
        StrokeKind::Inside,
    );

    let pad = tokens::SPACE_6;
        let name = crate::app::truncate_chars(&card.name, ((w - pad * 2.0) / 12.5) as usize)
        .to_uppercase();
    painter.text(
        egui::pos2(rect.left() + pad, rect.top() + pad),
        Align2::LEFT_TOP,
        name,
        FontId::new(22.0, theme::family_semibold()),
        theme.text_primary,
    );

    // Riga batteria (solo se il dispositivo la riporta).
    if let Some((level, charging)) = card.battery {
        let row_y = rect.top() + pad + 32.0;
        painter.text(
            egui::pos2(rect.left() + pad, row_y),
            Align2::LEFT_CENTER,
            format!("{level}%"),
            theme::font_numeric(tokens::font::CAPTION_SIZE),
            theme.text_secondary,
        );
        let battery_rect = egui::Rect::from_min_size(
            egui::pos2(rect.left() + pad + 40.0, row_y - 7.0),
            Vec2::splat(14.0),
        );
        icons::paint(
            painter,
            battery_rect,
            battery_icon(level, charging),
            theme.text_secondary,
        );
        let signal_rect = egui::Rect::from_min_size(
            egui::pos2(rect.left() + pad + 62.0, row_y - 7.0),
            Vec2::splat(14.0),
        );
        icons::paint(painter, signal_rect, Icon::Pulse, theme.text_secondary);
    } else {
        painter.text(
            egui::pos2(rect.left() + pad, rect.top() + pad + 42.0),
            Align2::LEFT_CENTER,
            &card.subtitle,
            theme::font_mono(tokens::font::CAPTION_SIZE),
            theme.text_secondary,
        );
    }

    // Icona grande del tipo di dispositivo.
    let icon_center = egui::pos2(rect.center().x, rect.center().y + 16.0);
    let icon_size = (h * 0.40).min(w * 0.40);
    icons::paint(
        painter,
        egui::Rect::from_center_size(icon_center, Vec2::splat(icon_size)),
        card.icon,
        if hovered {
            theme.text_primary
        } else {
            theme.text_secondary
        },
    );

    // Dettaglio in basso a sinistra.
    painter.text(
        egui::pos2(rect.left() + pad, rect.bottom() - pad),
        Align2::LEFT_BOTTOM,
        crate::app::truncate_chars(&card.detail, ((w - pad * 2.0 - 48.0) / 7.0) as usize),
        theme::font_mono(tokens::font::CAPTION_SIZE),
        theme.text_muted,
    );

    // Badge in basso a destra.
    let badge = egui::Rect::from_min_size(
        egui::pos2(rect.right() - pad - 34.0, rect.bottom() - pad - 34.0),
        Vec2::splat(34.0),
    );
    painter.rect(
        badge,
        CornerRadius::same(tokens::RADIUS_CONTROL as u8),
        theme.canvas,
        Stroke::new(tokens::BORDER_W, theme.border_active),
        StrokeKind::Inside,
    );
    icons::paint(
        painter,
        egui::Rect::from_center_size(badge.center(), Vec2::splat(tokens::ICON_BUTTON)),
        card.icon,
        theme.text_primary,
    );

    if card.busy {
        painter.text(
            egui::pos2(rect.right() - pad, rect.top() + pad),
            Align2::RIGHT_TOP,
            "Connessione...",
            theme::font_mono(tokens::font::CAPTION_SIZE),
            theme.text_secondary,
        );
    } else if card.active {
        painter.text(
            egui::pos2(rect.right() - pad, rect.top() + pad),
            Align2::RIGHT_TOP,
            "In uso",
            theme::font_mono(tokens::font::CAPTION_SIZE),
            theme.accent,
        );
    }

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
