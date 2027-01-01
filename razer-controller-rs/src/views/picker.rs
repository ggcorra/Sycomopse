//! Selettore dispositivi (stile Logitech G HUB): schede di mouse e tastiere
//! collegati, più le pagine Audio e cuffie e Illuminazione, sempre presenti.

use crate::app::App;
use crate::device::nome_di_ricevitore;
use crate::foto::Genere;
use crate::ui::icons::{self, battery_icon, Icon};
use crate::ui::theme::{self, tokens, Theme};
use crate::ui::widgets::button::Button;
use eframe::egui::{
    self, Align, Align2, CornerRadius, FontId, Layout, RichText, ScrollArea, Sense, Stroke,
    StrokeKind, Ui, Vec2,
};

#[derive(Clone, Copy, Debug, PartialEq)]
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
    /// Nome da usare per cercare la foto; `None` se il modello non si conosce.
    modello: Option<String>,
    subtitle: String,
    detail: String,
    icon: Icon,
    tipo: Tipo,
    battery: Option<(u8, bool)>,
    active: bool,
    busy: bool,
}

/// Una scheda per dispositivo vero: un ricevitore compare come il mouse o la
/// tastiera che porta, e ogni dispositivo solo con il suo tipo.
fn schede(app: &App) -> Vec<Card> {
    let mut cards: Vec<Card> = Vec::new();

    for mouse in &app.mouse_cards {
        let connected = mouse.key == app.device_key && app.device_connected;
        let nome = if connected && !app.device_product.trim().is_empty() {
            app.device_product.trim()
        } else {
            mouse.name.trim()
        };
        let brand = mouse.brands.first().map_or("", String::as_str);
        let modello = (!nome.is_empty() && !nome_di_ricevitore(nome)).then(|| nome.to_string());
        cards.push(Card {
            key: mouse.key.clone(),
            name: modello
                .clone()
                .unwrap_or_else(|| format!("Mouse {brand}"))
                .trim()
                .to_uppercase(),
            modello,
            subtitle: con_marca("Mouse", brand),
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
        // Finché non si sa che cos'è, niente scheda: potrebbe essere un mouse.
        let Some(nature) = &app.nature else { break };
        if nature.get(&keyboard.key).is_some_and(|n| !n.tastiera) {
            continue;
        }
        let connected = app
            .kb_ui
            .as_ref()
            .is_some_and(|ui| ui.snapshot.key == keyboard.key);
        let connecting = app
            .kb_connecting
            .as_deref()
            .is_some_and(|key| key == keyboard.key);
        let marca = match keyboard.catalog.as_ref().map(|c| c.brand.trim()) {
            Some(brand) if !brand.is_empty() => brand,
            _ => keyboard.manufacturer.trim(),
        };
        let nome = keyboard.product_name.trim();
        let modello = (!nome.is_empty() && !nome_di_ricevitore(nome)).then(|| nome.to_string());
        let detail = match keyboard.transport_hint.as_str() {
            "bluetooth" => "Bluetooth",
            "2.4ghz" => "Wireless 2.4 GHz",
            _ => "USB",
        }
        .to_string();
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
            name: modello
                .clone()
                .unwrap_or_else(|| format!("Tastiera {marca}"))
                .trim()
                .to_uppercase(),
            modello,
            subtitle: con_marca("Tastiera", marca),
            detail,
            icon: Icon::Keyboard,
            tipo: Tipo::Tastiera,
            battery,
            active: connected && app.view == crate::app::ViewMode::Keyboard,
            busy: connecting,
        });
    }

    cards
}

fn con_marca(tipo: &str, marca: &str) -> String {
    if marca.is_empty() {
        tipo.to_string()
    } else {
        format!("{tipo} · {marca}")
    }
}

pub(crate) fn draw(app: &mut App, ctx: &egui::Context) {
    let theme = Theme::load(ctx);
    let mut cards = schede(app);
    let in_ricerca = app.kb_scanning || app.nature.is_none();
    let nessun_dispositivo = cards.is_empty() && !in_ricerca;
    for (tipo, nome, sottotitolo, dettaglio, icon) in [
        (
            Tipo::Cuffie,
            "AUDIO E CUFFIE",
            "Equalizzatore, surround, microfono",
            String::new(),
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
            modello: None,
            subtitle: sottotitolo.into(),
            detail: dettaglio,
            icon,
            tipo,
            battery: None,
            active: false,
            busy: false,
        });
    }

    // Con una cuffia riconosciuta la scheda è la sua, con nome e foto.
    let collegate: Vec<_> = app.cuffie.collegate().collect();
    if let (Some(&(chiave, nome)), Some(card)) = (
        collegate.first(),
        cards.iter_mut().find(|c| c.tipo == Tipo::Cuffie),
    ) {
        let modello = crate::foto_cuffie::cerca(chiave).map_or(nome, |(modello, _)| modello);
        card.name = modello.to_uppercase();
        card.key = format!("{:04x}:{:04x}", chiave.0, chiave.1);
        card.modello = Some(modello.to_string());
        card.subtitle = "Audio e cuffie".into();
        card.detail = match collegate.len() {
            1 => "Equalizzatore, surround, microfono".into(),
            n => format!("{n} cuffie collegate"),
        };
    }

    let foto: Vec<Option<egui::TextureHandle>> = cards
        .iter()
        .map(|card| {
            let genere = match card.tipo {
                Tipo::Mouse => Genere::Mouse,
                Tipo::Tastiera => Genere::Tastiera,
                Tipo::Cuffie => Genere::Cuffia,
                _ => return None,
            };
            app.foto
                .prendi(ctx, genere, &card.key, card.modello.as_deref()?)
        })
        .collect();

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
                    if in_ricerca {
                        ui.add_space(tokens::SPACE_3);
                        ui.label(
                            RichText::new("Ricerca dispositivi...")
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
                            for (row, foto) in cards.chunks(cols).zip(foto.chunks(cols)) {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = gap;
                                    for (card, foto) in row.iter().zip(foto) {
                                        if card_view(ui, &theme, card, foto.as_ref(), card_w, card_h)
                                            .clicked()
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

fn card_view(
    ui: &mut Ui,
    theme: &Theme,
    card: &Card,
    foto: Option<&egui::TextureHandle>,
    w: f32,
    h: f32,
) -> egui::Response {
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
    let name =
        crate::app::truncate_chars(&card.name, ((w - pad * 2.0) / 12.5) as usize).to_uppercase();
    painter.text(
        egui::pos2(rect.left() + pad, rect.top() + pad),
        Align2::LEFT_TOP,
        name,
        FontId::new(22.0, theme::family_semibold()),
        theme.text_primary,
    );

    painter.text(
        egui::pos2(rect.left() + pad, rect.top() + pad + 42.0),
        Align2::LEFT_CENTER,
        &card.subtitle,
        theme::font_mono(tokens::font::CAPTION_SIZE),
        theme.text_secondary,
    );

    // Batteria sotto il sottotitolo, solo se il dispositivo la riporta.
    if let Some((level, charging)) = card.battery {
        let row_y = rect.top() + pad + 64.0;
        icons::paint(
            painter,
            egui::Rect::from_min_size(
                egui::pos2(rect.left() + pad, row_y - 8.0),
                Vec2::splat(16.0),
            ),
            battery_icon(level, charging),
            theme.text_secondary,
        );
        painter.text(
            egui::pos2(rect.left() + pad + 22.0, row_y),
            Align2::LEFT_CENTER,
            format!("{level}%"),
            theme::font_numeric(tokens::font::CAPTION_SIZE),
            theme.text_secondary,
        );
    }

    // Foto del dispositivo, o l'icona del tipo se non c'è.
    let area = egui::Rect::from_min_max(
        egui::pos2(rect.left() + pad, rect.top() + pad + 78.0),
        egui::pos2(rect.right() - pad, rect.bottom() - pad - 40.0),
    );
    if let Some(foto) = foto {
        let size = foto.size_vec2();
        let scala = (area.width() / size.x).min(area.height() / size.y);
        painter.image(
            foto.id(),
            egui::Rect::from_center_size(area.center(), size * scala),
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
    } else {
        icons::paint(
            painter,
            egui::Rect::from_center_size(area.center(), Vec2::splat((h * 0.40).min(w * 0.40))),
            card.icon,
            if hovered {
                theme.text_primary
            } else {
                theme.text_secondary
            },
        );
    }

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{MouseCard, Natura, Nature};
    use crate::keyboard::KbCard;
    use crate::settings::Settings;

    const MOUSE: &str = "046d:c54d";
    const TASTIERA: &str = "3151:502c";

    /// Quello che le due librerie elencano sul PC della segnalazione.
    fn app() -> App {
        let dir = std::env::temp_dir().join(format!("sycomopse-picker-{}", std::process::id()));
        let mut app = App::build_state(Settings::load(dir.join("config.json")));
        let tastiera = |key: &str, nome: &str, marca: &str| KbCard {
            key: key.into(),
            product_name: nome.into(),
            manufacturer: marca.into(),
            transport_hint: "usb".into(),
            ..Default::default()
        };
        app.mouse_cards = vec![MouseCard {
            key: MOUSE.into(),
            name: "PRO X2 SUPERSTRIKE".into(),
            brands: vec!["Logitech".into()],
            vendor_id: 0x046d,
            product_id: 0xc54d,
        }];
        app.kb_cards = vec![
            tastiera(MOUSE, "USB Receiver", "Logitech"),
            tastiera(TASTIERA, "G84 HE", ""),
        ];
        app.kb_scanning = false;
        app
    }

    fn nature(mouse_con_tastiera: bool) -> Nature {
        let natura = |mouse, tastiera| Natura {
            mouse,
            tastiera,
            nome: None,
        };
        Nature::from([
            (MOUSE.to_string(), natura(true, mouse_con_tastiera)),
            (TASTIERA.to_string(), natura(false, true)),
        ])
    }

    fn elenco(app: &App) -> Vec<(Tipo, String)> {
        schede(app).into_iter().map(|c| (c.tipo, c.name)).collect()
    }

    #[test]
    fn una_scheda_per_dispositivo_e_mai_il_ricevitore() {
        let mut app = app();
        // Prima del riconoscimento non si mostra il ricevitore come tastiera.
        assert_eq!(elenco(&app).len(), 1);
        app.nature = Some(nature(false));
        let attese = [
            (Tipo::Mouse, "PRO X2 SUPERSTRIKE".to_string()),
            (Tipo::Tastiera, "G84 HE".to_string()),
        ];
        assert_eq!(elenco(&app), attese);

        // Il mouse dorme e il suo nome non si conosce ancora.
        app.mouse_cards[0].name = "USB Receiver".into();
        assert_eq!(elenco(&app)[0].1, "MOUSE LOGITECH");

        // Un ricevitore con anche una tastiera abbinata.
        app.nature = Some(nature(true));
        assert_eq!(
            elenco(&app)[1],
            (Tipo::Tastiera, "TASTIERA LOGITECH".into())
        );
    }

    /// `FOTO_DIR` contiene `mouse.png` e `tastiera.webp`; l'immagine finisce lì.
    #[test]
    #[ignore = "genera uno screenshot con le foto vere"]
    fn screenshot() {
        let dir = std::path::PathBuf::from(std::env::var("FOTO_DIR").expect("FOTO_DIR"));
        let mut app = app();
        app.nature = Some(nature(false));
        app.device_connected = true;
        app.device_connecting = false;
        app.device_key = MOUSE.into();
        app.device_product = "PRO X2 SUPERSTRIKE".into();
        app.dpi = 700;
        app.polling = 2000;
        app.battery = Some((46, 46, false));
        for (genere, key, nome, file) in [
            (Genere::Mouse, MOUSE, "PRO X2 SUPERSTRIKE", "mouse.png"),
            (Genere::Tastiera, TASTIERA, "G84 HE", "tastiera.webp"),
        ] {
            let foto = crate::openmouse::read_photo(&dir.join(file), file).expect("foto");
            app.foto.metti(genere, key, nome, &foto);
        }
        app.cuffie.finta((0x1038, 0x2202));
        let foto = crate::openmouse::read_photo(&dir.join("ARCTIS NOVA 7.png"), "c").expect("foto");
        app.foto
            .metti(Genere::Cuffia, "1038:2202", "ARCTIS NOVA 7", &foto);
        for (larghezza, nome) in [(1280.0, "picker.png"), (760.0, "picker-stretto.png")] {
            crate::shots::scatta((larghezza, 760.0), 0.0, &dir.join(nome), |ctx| {
                draw(&mut app, ctx)
            });
        }
    }
}
