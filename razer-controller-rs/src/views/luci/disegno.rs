//! Disegno della pagina Illuminazione.

use super::lavoro::{identificativi, Azione, AzioneProfilo, Comando};
use super::{modifiche_fisso, LuceEsterna, LuciUi, RispostaLuci, Sezione, Tipo};
use crate::impostazioni;
use crate::ui::theme::{self, tokens, Theme};
use crate::ui::widgets::{
    badge::{self, Tone},
    button::{Button, Size},
    input::{number_input, text_input},
    segmented::SegmentedControl,
    setting_row::setting_row,
    slider::Slider,
    text, toggle,
};
use crate::views::common::{gap, section};
use eframe::egui::{
    self, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use luci::modello::flag_modalita as flag;
use luci::{Colore, Dispositivo, Modalita, Zona};

/// Larghezza massima del contenuto.
const LARGHEZZA: f32 = 720.0;
/// Lato di una cella nella griglia dei LED.
const CELLA: f32 = 24.0;
const CELLA_MINIMA: f32 = 16.0;

const EFFETTI: [(Tipo, &str); 5] = [
    (Tipo::Fisso, "Fisso"),
    (Tipo::Respiro, "Respiro"),
    (Tipo::Arcobaleno, "Arcobaleno"),
    (Tipo::Onda, "Onda"),
    (Tipo::Ciclo, "Ciclo colori"),
];

pub(super) fn pagina(
    pagina: &mut LuciUi,
    ctx: &egui::Context,
    esterne: &[LuceEsterna],
) -> RispostaLuci {
    let theme = Theme::load(ctx);
    let mut risposta = RispostaLuci::default();
    let ids = identificativi(&pagina.foto.dispositivi);
    // Una sezione il cui dispositivo è sparito torna a "Tutte".
    let presente = match &pagina.sezione {
        Sezione::Tutte => true,
        Sezione::OpenRgb(id) => ids.contains(id),
        Sezione::Esterna(chiave) => esterne.iter().any(|e| &e.chiave == chiave),
    };
    if !presente {
        pagina.sezione = Sezione::Tutte;
    }

    egui::SidePanel::left("luci_sidebar")
        .exact_width(tokens::SIDEBAR_W)
        .resizable(false)
        .frame(egui::Frame::NONE.fill(theme.panel))
        .show(ctx, |ui| {
            risposta.indietro = barra_laterale(pagina, ui, &theme, &ids, esterne);
        });

    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(theme.canvas))
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .id_salt(("luci", format!("{:?}", pagina.sezione)))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_space(tokens::SPACE_6);
                    ui.horizontal(|ui| {
                        ui.add_space(tokens::PAGE_PAD);
                        ui.vertical(|ui| {
                            let larghezza =
                                (ui.available_width() - tokens::PAGE_PAD).min(LARGHEZZA);
                            ui.set_width(larghezza);
                            contenuto(pagina, ui, &theme, &ids, esterne, &mut risposta);
                            ui.add_space(tokens::SPACE_8);
                        });
                    });
                });
        });
    risposta
}

fn sperimentale(ui: &mut Ui, theme: &Theme) {
    let galley = ui.painter().layout_no_wrap(
        "sperimentale".to_owned(),
        theme::font_mono(tokens::font::OVERLINE_SIZE),
        theme.text_muted,
    );
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(galley.size().x + tokens::SPACE_2 * 2.0, tokens::BADGE_H),
        Sense::hover(),
    );
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(tokens::RADIUS_CONTROL as u8),
        Stroke::new(tokens::BORDER_W, theme.border_active),
        StrokeKind::Inside,
    );
    ui.painter().galley(
        rect.center() - galley.size() * 0.5,
        galley,
        theme.text_muted,
    );
}

/// Voce della barra laterale, troncata con i puntini se non ci sta.
fn voce(ui: &mut Ui, theme: &Theme, nome: &str, attiva: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), tokens::NAV_H),
        Sense::click(),
    );
    if attiva || response.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, theme.surface);
    }
    if attiva {
        let barra = Rect::from_min_size(rect.min, Vec2::new(tokens::FOCUS_W, rect.height()));
        ui.painter()
            .rect_filled(barra, CornerRadius::ZERO, theme.accent);
    }
    let colore = if attiva {
        theme.text_primary
    } else {
        theme.text_secondary
    };
    let mut job = egui::text::LayoutJob::simple_singleline(
        nome.to_owned(),
        FontId::new(tokens::font::LABEL_SIZE, theme::family_medium()),
        colore,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - tokens::SPACE_5 * 2.0);
    let galley = ui.fonts(|f| f.layout_job(job));
    ui.painter().galley(
        Pos2::new(
            rect.left() + tokens::SPACE_5,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        colore,
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(nome)
        .clicked()
}

fn titoletto(ui: &mut Ui, titolo: &str) {
    ui.add_space(tokens::SPACE_4);
    ui.horizontal(|ui| {
        ui.add_space(tokens::SPACE_5);
        let _ = text::overline(ui, titolo);
    });
    ui.add_space(tokens::SPACE_1);
}

fn barra_laterale(
    pagina: &mut LuciUi,
    ui: &mut Ui,
    theme: &Theme,
    ids: &[String],
    esterne: &[LuceEsterna],
) -> bool {
    let mut indietro = false;
    ui.spacing_mut().item_spacing.y = 0.0;
    ui.add_space(tokens::SPACE_5);
    ui.horizontal(|ui| {
        ui.add_space(tokens::SPACE_5);
        let _ = text::h2(ui, "Illuminazione");
    });
    ui.add_space(tokens::SPACE_2);
    ui.horizontal(|ui| {
        ui.add_space(tokens::SPACE_5);
        sperimentale(ui, theme);
    });
    ui.add_space(tokens::SPACE_3);
    ui.horizontal(|ui| {
        ui.add_space(tokens::SPACE_5);
        indietro = ui.add(Button::secondary("Dispositivi")).clicked();
    });
    ui.add_space(tokens::SPACE_4);

    egui::TopBottomPanel::bottom("luci_stato")
        .frame(egui::Frame::NONE.inner_margin(tokens::SPACE_5))
        .show_inside(ui, |ui| {
            let (testo, tono) = if pagina.foto.collegato {
                ("OpenRGB collegato", Tone::Success)
            } else if !pagina.foto.cercato {
                ("Ricerca di OpenRGB", Tone::Warning)
            } else {
                ("OpenRGB assente", Tone::Neutral)
            };
            let _ = badge::status(ui, testo, tono);
        });

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if voce(
                ui,
                theme,
                "Tutte le periferiche",
                pagina.sezione == Sezione::Tutte,
            ) {
                pagina.sezione = Sezione::Tutte;
            }
            if !ids.is_empty() {
                titoletto(ui, "OpenRGB");
                for (i, (d, id)) in pagina.foto.dispositivi.iter().zip(ids).enumerate() {
                    let sezione = Sezione::OpenRgb(id.clone());
                    let attiva = pagina.sezione == sezione;
                    if ui.push_id(i, |ui| voce(ui, theme, &d.nome, attiva)).inner {
                        pagina.sezione = sezione;
                    }
                }
            }
            if !esterne.is_empty() {
                titoletto(ui, "Gestite dall'app");
                for esterna in esterne {
                    let sezione = Sezione::Esterna(esterna.chiave.clone());
                    if voce(ui, theme, &esterna.nome, pagina.sezione == sezione) {
                        pagina.sezione = sezione;
                    }
                }
            }
        });
    indietro
}

fn intestazione(ui: &mut Ui, pagina: &LuciUi, titolo: &str, sottotitolo: &str) {
    ui.add(
        egui::Label::new(
            RichText::new(titolo)
                .font(theme::font_title())
                .color(Theme::load(ui.ctx()).text_primary),
        )
        .wrap(),
    );
    if !sottotitolo.is_empty() {
        let _ = text::caption(ui, sottotitolo);
    }
    if pagina.in_attesa > 0 {
        crate::views::common::status(ui, "In corso...", true);
    } else if let Some((testo, ok)) = &pagina.messaggio {
        crate::views::common::status(ui, testo, *ok);
    }
    gap(ui);
}

fn contenuto(
    pagina: &mut LuciUi,
    ui: &mut Ui,
    theme: &Theme,
    ids: &[String],
    esterne: &[LuceEsterna],
    risposta: &mut RispostaLuci,
) {
    match pagina.sezione.clone() {
        Sezione::Tutte => tutte(pagina, ui, theme, ids, esterne, risposta),
        Sezione::OpenRgb(id) => {
            let Some(posto) = ids.iter().position(|i| *i == id) else {
                return;
            };
            if pagina.bozza.dispositivo != id {
                pagina.bozza = super::Bozza {
                    dispositivo: id.clone(),
                    ..Default::default()
                };
            }
            // Copia: i comandi prendono in prestito `pagina` in modo esclusivo.
            let d = pagina.foto.dispositivi[posto].clone();
            dispositivo(pagina, ui, theme, &id, &d);
        }
        Sezione::Esterna(chiave) => {
            let Some(esterna) = esterne.iter().find(|e| e.chiave == chiave) else {
                return;
            };
            intestazione(
                ui,
                pagina,
                &esterna.nome,
                "Luci gestite direttamente dall'app",
            );
            let bozze = pagina.bozze_esterne.entry(chiave.clone()).or_default();
            if let Some((id, valore)) =
                impostazioni::pannello(ui, theme, &esterna.impostazioni, bozze, false)
            {
                risposta.modifiche.push((chiave, id, valore));
            }
        }
    }
}

fn spiegazione(pagina: &mut LuciUi, ui: &mut Ui, theme: &Theme) {
    egui::Frame::NONE
        .stroke(Stroke::new(tokens::BORDER_W, theme.border_subtle))
        .inner_margin(tokens::CARD_PAD)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let _ = text::h2(
                ui,
                if pagina.foto.installato {
                    "OpenRGB è installato ma non risponde"
                } else {
                    "OpenRGB non è disponibile"
                },
            );
            let _ = text::caption(
                ui,
                "OpenRGB è un programma libero e gratuito, da installare a parte (openrgb.org), \
                 che controlla le luci di schede madri, RAM, schede video, strisce e tastiere. \
                 Senza, restano utilizzabili le periferiche gestite dall'app.",
            );
            ui.add_space(tokens::SPACE_2);
            let _ = text::label(ui, "Windows");
            let _ = text::caption(
                ui,
                "Scarica OpenRGB da openrgb.org, aprilo (come amministratore per scheda madre \
                 e RAM) e nella scheda «SDK Server» premi «Start Server».",
            );
            ui.add_space(tokens::SPACE_2);
            let _ = text::label(ui, "Linux");
            let _ = text::caption(
                ui,
                "Installa il pacchetto, il Flatpak o l'AppImage, aggiungi le regole udev \
                 indicate sul sito e avvialo con il server attivo (openrgb --server).",
            );
            ui.add_space(tokens::SPACE_2);
            ui.label(
                RichText::new(
                    "Attenzione: non usarlo insieme al software luci del produttore (Razer \
                     Synapse, G HUB, Armoury Crate, iCUE...): si contendono i dispositivi.",
                )
                .font(theme::font_small())
                .color(theme.error),
            );
            ui.add_space(tokens::SPACE_3);
            ui.add_enabled_ui(pagina.in_attesa == 0, |ui| {
                ui.horizontal(|ui| {
                    if pagina.foto.installato && ui.add(Button::primary("Avvia OpenRGB")).clicked()
                    {
                        pagina.invia(Comando::AvviaServer);
                    }
                    if ui.add(Button::secondary("Riprova")).clicked() {
                        pagina.invia(Comando::Cerca);
                    }
                });
            });
        });
    gap(ui);
}

fn campione(ui: &mut Ui, colore: &mut Colore) {
    let mut rgb = [colore.r, colore.g, colore.b];
    impostazioni::campione_colore(ui, &Theme::load(ui.ctx()), &mut rgb);
    *colore = Colore::nuovo(rgb[0], rgb[1], rgb[2]);
}

/// Cursore in percentuale con etichetta. Ritorna il nuovo valore.
fn percentuale(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    etichetta: &str,
    valore: i32,
    min: i32,
) -> Option<i32> {
    let _ = text::label(ui, &format!("{etichetta}: {valore}%"));
    let risposta = Slider::new(id, valore, min, 100).unit("%").show(ui, theme);
    risposta.changed.then_some(risposta.value)
}

/// Riga con interruttore e nome di un dispositivo incluso nell'effetto.
fn incluso(pagina: &mut LuciUi, ui: &mut Ui, ident: &str, nome: &str, nota: &str) {
    ui.horizontal(|ui| {
        let mut dentro = !pagina.scelte.esclusi.contains(ident);
        if toggle::toggle(ui, &mut dentro).changed() {
            if dentro {
                pagina.scelte.esclusi.remove(ident);
            } else {
                pagina.scelte.esclusi.insert(ident.to_owned());
            }
        }
        ui.add(egui::Label::new(RichText::new(nome).font(theme::font_label())).truncate());
        if !nota.is_empty() {
            let _ = text::hint(ui, nota);
        }
    });
}

fn ident_esterna(chiave: &str) -> String {
    format!("app:{chiave}")
}

fn tutte(
    pagina: &mut LuciUi,
    ui: &mut Ui,
    theme: &Theme,
    ids: &[String],
    esterne: &[LuceEsterna],
    risposta: &mut RispostaLuci,
) {
    intestazione(
        ui,
        pagina,
        "Tutte le periferiche",
        "Un solo effetto, sincronizzato",
    );
    if let Some(problema) = &pagina.foto.problema {
        crate::views::common::status(ui, problema, false);
        ui.add_space(tokens::SPACE_2);
    }
    if !pagina.foto.collegato {
        if pagina.foto.cercato {
            spiegazione(pagina, ui, theme);
        } else {
            let _ = text::caption(ui, "Ricerca di OpenRGB...");
            gap(ui);
        }
    }

    let prima = pagina.scelte.clone();
    let fisso = pagina.scelte.tipo == Tipo::Fisso;
    let openrgb = pagina.foto.collegato && ids.iter().any(|id| !pagina.scelte.esclusi.contains(id));
    let incluse: Vec<&LuceEsterna> = esterne
        .iter()
        .filter(|e| !pagina.scelte.esclusi.contains(&ident_esterna(&e.chiave)))
        .collect();
    let colore = pagina.scelte.colore.scala(pagina.scelte.luminosita);
    let invio: Vec<_> = incluse
        .iter()
        .flat_map(|e| modifiche_fisso(e, colore))
        .collect();

    let mut avvia = false;
    ui.horizontal_wrapped(|ui| {
        if pagina.foto.in_corso {
            if ui.add(Button::danger("Ferma")).clicked() {
                pagina.invia(Comando::Ferma);
            }
            if fisso && !invio.is_empty() && ui.add(Button::secondary("Invia alle periferiche dell'app")).clicked() {
                risposta.modifiche.extend(invio.clone());
            }
            let (testo, tono) = if pagina.foto.collegato {
                ("Effetto attivo", Tone::Success)
            } else {
                ("In attesa di OpenRGB", Tone::Warning)
            };
            let _ = badge::status(ui, testo, tono);
        } else {
            let possibile = pagina.in_attesa == 0 && (openrgb || fisso && !invio.is_empty());
            avvia = ui
                .add(Button::primary("Avvia").enabled(possibile))
                .clicked();
            if !possibile && pagina.in_attesa == 0 {
                let _ = text::hint(
                    ui,
                    "Includi un dispositivo OpenRGB, oppure usa «Fisso» con una periferica dell'app.",
                );
            }
        }
    });
    if avvia {
        if openrgb {
            let impostazioni = pagina.scelte.impostazioni();
            let esclusi = pagina.scelte.esclusi.clone();
            pagina.invia(Comando::Avvia {
                impostazioni,
                esclusi,
            });
        }
        if fisso && !invio.is_empty() {
            if !openrgb {
                pagina.messaggio = Some(("Colore inviato.".into(), true));
            }
            risposta.modifiche.extend(invio);
        }
    }
    gap(ui);

    section(ui, "Effetto");
    let scelta =
        SegmentedControl::new("luci_effetto", &EFFETTI, Some(pagina.scelte.tipo)).show(ui, theme);
    if let Some(tipo) = scelta.selected {
        pagina.scelte.tipo = tipo;
    }
    ui.add_space(tokens::SPACE_2);
    match pagina.scelte.tipo {
        Tipo::Arcobaleno => {}
        Tipo::Ciclo => ciclo(ui, &mut pagina.scelte.ciclo),
        _ => setting_row(ui, "Colore", |ui| {
            campione(ui, &mut pagina.scelte.colore);
        }),
    }
    ui.add_space(tokens::SPACE_2);
    let luminosita = (pagina.scelte.luminosita * 100.0).round() as i32;
    if let Some(v) = percentuale(ui, theme, "luci_luminosita", "Luminosità", luminosita, 0) {
        pagina.scelte.luminosita = v as f32 / 100.0;
    }
    if pagina.scelte.tipo != Tipo::Fisso {
        // Da 0,02 a 2 cicli al secondo.
        let velocita = (pagina.scelte.velocita * 50.0).round() as i32;
        if let Some(v) = percentuale(ui, theme, "luci_velocita", "Velocità", velocita, 1) {
            pagina.scelte.velocita = v as f32 / 50.0;
        }
    }
    gap(ui);

    section(ui, "Dispositivi inclusi");
    if ids.is_empty() && esterne.is_empty() {
        let _ = text::caption(ui, "Nessun dispositivo disponibile.");
    }
    let nomi: Vec<String> = pagina
        .foto
        .dispositivi
        .iter()
        .map(|d| d.nome.clone())
        .collect();
    for (i, (id, nome)) in ids.iter().zip(&nomi).enumerate() {
        ui.push_id(i, |ui| incluso(pagina, ui, id, nome, ""));
    }
    for esterna in esterne {
        let ident = ident_esterna(&esterna.chiave);
        ui.push_id(&ident, |ui| {
            incluso(pagina, ui, &ident, &esterna.nome, "solo colore fisso")
        });
    }
    if !esterne.is_empty() {
        ui.add_space(tokens::SPACE_2);
        let _ = text::hint(
            ui,
            "Le periferiche dell'app non ricevono animazioni: gli effetti animati non valgono \
             per loro. Con «Fisso», Avvia scrive il colore nella loro prima zona colore.",
        );
    }

    // L'effetto in corso segue subito le modifiche; i dispositivi inclusi
    // richiedono invece di ricostruire le uscite.
    if pagina.foto.in_corso && pagina.scelte != prima {
        let impostazioni = pagina.scelte.impostazioni();
        if pagina.scelte.esclusi != prima.esclusi {
            let esclusi = pagina.scelte.esclusi.clone();
            pagina.invia(Comando::Avvia {
                impostazioni,
                esclusi,
            });
        } else {
            pagina.invia(Comando::Regola(impostazioni));
        }
    }
}

fn ciclo(ui: &mut Ui, colori: &mut Vec<Colore>) {
    let mut togli = None;
    ui.horizontal_wrapped(|ui| {
        for (i, colore) in colori.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                campione(ui, colore);
                if ui
                    .add(Button::secondary("×").size(Size::Small))
                    .on_hover_text("Togli il colore")
                    .clicked()
                {
                    togli = Some(i);
                }
            });
            ui.add_space(tokens::SPACE_3);
        }
        if colori.len() < 8 && ui.add(Button::secondary("Aggiungi colore")).clicked() {
            colori.push(Colore::nuovo(255, 255, 255));
        }
    });
    if let Some(i) = togli {
        colori.remove(i);
    }
    if colori.is_empty() {
        let _ = text::hint(ui, "Senza colori il ciclo usa l'arcobaleno.");
    }
}

fn dispositivo(pagina: &mut LuciUi, ui: &mut Ui, theme: &Theme, ident: &str, d: &Dispositivo) {
    let sottotitolo = format!("{} · {}", d.tipo.nome(), d.produttore);
    intestazione(ui, pagina, &d.nome, sottotitolo.trim_end_matches(" · "));
    if pagina.foto.in_corso && !pagina.scelte.esclusi.contains(ident) {
        let _ = text::hint(
            ui,
            "Un effetto globale è attivo: una modifica qui lo ferma.",
        );
        ui.add_space(tokens::SPACE_2);
    }
    let libero = pagina.in_attesa == 0;
    ui.add_enabled_ui(libero, |ui| {
        modalita(pagina, ui, theme, ident, d);
        gap(ui);
        zone(pagina, ui, ident, d);
        gap(ui);
        profili(pagina, ui);
    });
}

/// Posizione percentuale tra `min` e `max`; `min` può superare `max` (velocità
/// espresse come ritardo).
fn a_percento(valore: u32, min: u32, max: u32) -> i32 {
    let (valore, min, max) = (f64::from(valore), f64::from(min), f64::from(max));
    if min == max {
        return 100;
    }
    ((valore - min) / (max - min) * 100.0)
        .clamp(0.0, 100.0)
        .round() as i32
}

fn da_percento(percento: i32, min: u32, max: u32) -> u32 {
    let (min, max) = (f64::from(min), f64::from(max));
    (min + (max - min) * f64::from(percento) / 100.0).round() as u32
}

/// Completa i colori della modalità fino al minimo richiesto.
fn prepara(mut m: Modalita) -> Modalita {
    if m.modo_colore == 2 {
        let min = m.colori_min.clamp(1, 64) as usize;
        if m.colori.len() < min {
            m.colori.resize(min, Colore::nuovo(255, 0, 0));
        }
    }
    m
}

fn modalita(pagina: &mut LuciUi, ui: &mut Ui, theme: &Theme, ident: &str, d: &Dispositivo) {
    section(ui, "Modalità");
    let attiva = usize::try_from(d.modalita_attiva).unwrap_or(0);
    let (mut scelta, mut m) = pagina
        .bozza
        .modalita
        .clone()
        .or_else(|| Some((attiva, prepara(d.modalita.get(attiva)?.clone()))))
        .unwrap_or_default();
    if d.modalita.is_empty() {
        let _ = text::caption(ui, "Il dispositivo non dichiara modalità.");
        return;
    }
    let originale = m.clone();
    let mut cambiata = false;
    setting_row(ui, "Effetto del dispositivo", |ui| {
        egui::ComboBox::from_id_salt("luci_modalita")
            .width(220.0)
            .height(320.0)
            .selected_text(d.modalita.get(scelta).map_or("—", |m| m.nome.as_str()))
            .show_ui(ui, |ui| {
                for (i, voce) in d.modalita.iter().enumerate() {
                    if ui.selectable_label(i == scelta, &voce.nome).clicked() {
                        scelta = i;
                        m = prepara(voce.clone());
                        cambiata = true;
                    }
                }
            });
    });

    if m.ha(flag::VELOCITA) {
        let v = a_percento(m.velocita, m.velocita_min, m.velocita_max);
        if let Some(v) = percentuale(ui, theme, "modo_velocita", "Velocità", v, 0) {
            m.velocita = da_percento(v, m.velocita_min, m.velocita_max);
        }
    }
    if m.ha(flag::LUMINOSITA) {
        let v = a_percento(m.luminosita, m.luminosita_min, m.luminosita_max);
        if let Some(v) = percentuale(ui, theme, "modo_luminosita", "Luminosità", v, 0) {
            m.luminosita = da_percento(v, m.luminosita_min, m.luminosita_max);
        }
    }

    let mut direzioni: Vec<(u32, &str)> = Vec::new();
    if m.ha(flag::DIREZIONE_SD) {
        direzioni.extend([(0, "Sinistra"), (1, "Destra")]);
    }
    if m.ha(flag::DIREZIONE_AB) {
        direzioni.extend([(2, "Alto"), (3, "Basso")]);
    }
    if m.ha(flag::DIREZIONE_OV) {
        direzioni.extend([(4, "Orizzontale"), (5, "Verticale")]);
    }
    if !direzioni.is_empty() {
        let _ = text::label(ui, "Direzione");
        let r =
            SegmentedControl::new("modo_direzione", &direzioni, Some(m.direzione)).show(ui, theme);
        if let Some(v) = r.selected {
            m.direzione = v;
        }
    }

    let colori: Vec<(u32, &str)> = [
        (flag::COLORE_PER_LED, 1, "Per LED"),
        (flag::COLORE_DELLA_MODALITA, 2, "Colori scelti"),
        (flag::COLORE_CASUALE, 3, "Casuali"),
    ]
    .into_iter()
    .filter(|(bit, _, _)| m.ha(*bit))
    .map(|(_, valore, nome)| (valore, nome))
    .collect();
    if colori.len() > 1 {
        let _ = text::label(ui, "Colori");
        let r = SegmentedControl::new("modo_colore", &colori, Some(m.modo_colore)).show(ui, theme);
        if let Some(v) = r.selected {
            if v != m.modo_colore {
                m.modo_colore = v;
                m = prepara(m);
            }
        }
    }
    if m.modo_colore == 2 && m.ha(flag::COLORE_DELLA_MODALITA) {
        let (min, max) = (m.colori_min as usize, (m.colori_max as usize).min(64));
        ui.horizontal_wrapped(|ui| {
            for (i, colore) in m.colori.iter_mut().enumerate() {
                ui.push_id(i, |ui| campione(ui, colore));
            }
            if min < max {
                if m.colori.len() < max && ui.add(Button::secondary("Aggiungi colore")).clicked() {
                    m.colori.push(Colore::nuovo(255, 255, 255));
                }
                if m.colori.len() > min.max(1) && ui.add(Button::secondary("Togli")).clicked() {
                    m.colori.pop();
                }
            }
        });
    }

    if cambiata || m != originale {
        pagina.bozza.modalita = Some((scelta, m.clone()));
    }

    ui.add_space(tokens::SPACE_3);
    ui.horizontal(|ui| {
        let mut invia = None;
        if ui.add(Button::primary("Applica")).clicked() {
            invia = Some(false);
        }
        if m.ha(flag::SALVATAGGIO_MANUALE)
            && pagina.foto.versione >= 3
            && ui.add(Button::secondary("Salva sul dispositivo")).clicked()
        {
            invia = Some(true);
        }
        if let Some(salva) = invia {
            let azione = Azione::Modalita {
                numero: scelta as u32,
                modalita: m.clone(),
                salva,
            };
            pagina.invia(Comando::Dispositivo(ident.to_owned(), azione));
        }
    });
}

fn zone(pagina: &mut LuciUi, ui: &mut Ui, ident: &str, d: &Dispositivo) {
    section(ui, "Zone e LED");
    if d.zone.is_empty() {
        let _ = text::caption(ui, "Il dispositivo non dichiara zone.");
        return;
    }
    setting_row(ui, "Colore per i singoli LED (clicca un LED)", |ui| {
        impostazioni::campione_colore(ui, &Theme::load(ui.ctx()), &mut pagina.pennello);
    });
    let mut inizio = 0usize;
    for (z, zona) in d.zone.iter().enumerate() {
        let z = z as u32;
        ui.push_id(z, |ui| {
            ui.add_space(tokens::SPACE_3);
            let _ = text::label(ui, &format!("{} · {} LED", zona.nome, zona.num_led));
            let mut azione = None;
            ui.horizontal(|ui| {
                let colore = pagina.bozza.colore_zona.entry(z).or_insert([0, 128, 255]);
                impostazioni::campione_colore(ui, &Theme::load(ui.ctx()), colore);
                let [r, g, b] = *colore;
                if ui
                    .add(Button::secondary("Colora la zona").enabled(zona.num_led > 0))
                    .clicked()
                {
                    azione = Some(Azione::Zona {
                        zona: z,
                        colore: Colore::nuovo(r, g, b),
                    });
                }
                if zona.ridimensionabile() {
                    ui.add_space(tokens::SPACE_4);
                    let (min, max) = (i64::from(zona.led_min), i64::from(zona.led_max));
                    let attuale = i64::from(zona.num_led);
                    let mut n = *pagina.bozza.num_led.get(&z).unwrap_or(&attuale);
                    if number_input(ui, &mut n, min..=max.max(min), "LED", tokens::FIELD_W_DPI) {
                        pagina.bozza.num_led.insert(z, n);
                    }
                    if ui
                        .add(Button::secondary("Ridimensiona").enabled(n != attuale))
                        .clicked()
                    {
                        azione = Some(Azione::Ridimensiona {
                            zona: z,
                            num_led: n as u32,
                        });
                    }
                }
            });
            if let Some(led) = griglia(ui, d, zona, inizio) {
                let [r, g, b] = pagina.pennello;
                azione = Some(Azione::Led {
                    led: led as u32,
                    colore: Colore::nuovo(r, g, b),
                });
            }
            if let Some(azione) = azione {
                pagina.invia(Comando::Dispositivo(ident.to_owned(), azione));
            }
        });
        inizio = inizio.saturating_add(zona.num_led as usize);
    }
}

/// Celle della zona: (colonna, riga, LED nella zona). Le matrici seguono la
/// disposizione fisica, le strisce vanno a capo ogni `colonne` LED.
pub(super) fn celle(zona: &Zona, colonne: usize) -> Vec<(usize, usize, usize)> {
    let n = zona.num_led as usize;
    match zona.matrice.as_ref().filter(|m| m.larghezza > 0) {
        Some(m) => {
            let w = m.larghezza as usize;
            m.mappa
                .iter()
                .enumerate()
                .filter(|(_, &led)| (led as usize) < n)
                .map(|(i, &led)| (i % w, i / w, led as usize))
                .collect()
        }
        // Limite di sicurezza per i server che dichiarano numeri assurdi.
        None => (0..n.min(4096))
            .map(|i| (i % colonne.max(1), i / colonne.max(1), i))
            .collect(),
    }
}

/// Disegna i LED di una zona; ritorna l'indice (nel dispositivo) di quello
/// cliccato.
fn griglia(ui: &mut Ui, d: &Dispositivo, zona: &Zona, inizio: usize) -> Option<usize> {
    let theme = Theme::load(ui.ctx());
    let disponibile = ui.available_width();
    let matrice = zona.matrice.as_ref().filter(|m| m.larghezza > 0);
    let lato = match matrice {
        Some(m) => (disponibile / m.larghezza as f32)
            .floor()
            .clamp(CELLA_MINIMA, CELLA),
        None => CELLA,
    };
    let celle = celle(zona, (disponibile / lato) as usize);
    if celle.is_empty() {
        return None;
    }
    let colonne = celle.iter().map(|c| c.0 + 1).max().unwrap_or(1);
    let righe = celle.iter().map(|c| c.1 + 1).max().unwrap_or(1);
    let mut cliccato = None;
    egui::ScrollArea::horizontal()
        .id_salt("griglia")
        .show(ui, |ui| {
            let (rect, response) = ui.allocate_exact_size(
                Vec2::new(colonne as f32 * lato, righe as f32 * lato),
                Sense::click(),
            );
            let sopra = response.hover_pos();
            let mut nome = None;
            for (x, y, led) in celle {
                let cella = Rect::from_min_size(
                    rect.min + Vec2::new(x as f32 * lato, y as f32 * lato),
                    Vec2::splat(lato),
                )
                .shrink(2.0);
                let c = d.colori.get(inizio + led).copied().unwrap_or(Colore::NERO);
                let evidente = sopra.is_some_and(|p| cella.contains(p));
                ui.painter().rect(
                    cella,
                    CornerRadius::same(tokens::RADIUS_CONTROL as u8),
                    egui::Color32::from_rgb(c.r, c.g, c.b),
                    Stroke::new(
                        tokens::BORDER_W,
                        if evidente {
                            theme.accent
                        } else {
                            theme.border_active
                        },
                    ),
                    StrokeKind::Inside,
                );
                if evidente {
                    nome = d.led.get(inizio + led).map(|l| l.nome.clone());
                    if response.clicked() {
                        cliccato = Some(inizio + led);
                    }
                }
            }
            if let Some(nome) = nome {
                response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text_at_pointer(nome);
            }
        });
    cliccato
}

fn profili(pagina: &mut LuciUi, ui: &mut Ui) {
    section(ui, "Profili di OpenRGB");
    let Some(profili) = pagina.foto.profili.clone() else {
        let _ = text::caption(ui, "Questa versione di OpenRGB non gestisce i profili.");
        return;
    };
    let _ = text::hint(ui, "Un profilo riguarda tutti i dispositivi di OpenRGB.");
    let mut esegui = None;
    for (i, nome) in profili.iter().enumerate() {
        ui.push_id(i, |ui| {
            setting_row(ui, nome, |ui| {
                if ui.add(Button::danger("Elimina")).clicked() {
                    pagina.conferma = Some((AzioneProfilo::Elimina, nome.clone()));
                }
                if ui.add(Button::secondary("Carica")).clicked() {
                    pagina.conferma = Some((AzioneProfilo::Carica, nome.clone()));
                }
            });
        });
    }
    ui.add_space(tokens::SPACE_2);
    ui.horizontal(|ui| {
        text_input(ui, &mut pagina.nome_profilo, "Nome del profilo", 240.0);
        ui.add_space(tokens::SPACE_2);
        let nome = pagina.nome_profilo.trim().to_owned();
        if ui
            .add(Button::secondary("Salva profilo").enabled(!nome.is_empty()))
            .clicked()
        {
            if profili.contains(&nome) {
                pagina.conferma = Some((AzioneProfilo::Salva, nome));
            } else {
                esegui = Some((AzioneProfilo::Salva, nome));
            }
        }
    });
    if let Some((azione, nome)) = pagina.conferma.clone() {
        ui.add_space(tokens::SPACE_2);
        let domanda = match azione {
            AzioneProfilo::Carica => format!("Caricare «{nome}»? Sostituisce le luci attuali."),
            AzioneProfilo::Salva => format!("Sovrascrivere il profilo «{nome}»?"),
            AzioneProfilo::Elimina => format!("Eliminare il profilo «{nome}»?"),
        };
        let _ = text::label(ui, &domanda);
        ui.horizontal(|ui| {
            if ui.add(Button::danger("Conferma")).clicked() {
                pagina.conferma = None;
                esegui = Some((azione, nome));
            }
            if ui.add(Button::secondary("Annulla")).clicked() {
                pagina.conferma = None;
            }
        });
    }
    if let Some((azione, nome)) = esegui {
        pagina.invia(Comando::Profilo(azione, nome));
    }
}
