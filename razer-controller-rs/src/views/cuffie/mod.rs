//! Pagina "Audio e cuffie": stato, eventi del worker e struttura della pagina.

mod controlli;
mod dati;
mod pagina_audio;
mod pagina_cuffia;
#[cfg(test)]
mod prove;
mod worker;

use crate::ui::icons::{self, Icon};
use crate::ui::theme::{self, tokens, Theme};
use crate::ui::widgets::{
    button::{Button, Size},
    select::Select,
    text,
};
use dati::Dati;
use eframe::egui::{
    self, Align, Align2, CornerRadius, FontId, Layout, Pos2, Rect, Sense, Stroke, Ui, UiBuilder,
    Vec2,
};
use pagina_cuffia::{chiave_salvata, nome_capacita, StatoCuffia};
use std::path::PathBuf;
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant};
use worker::{sola_lettura, Canali, Evento, Richiesta};

/// Ogni quanto si rileggono batteria e stato, a pagina aperta.
const RILETTURA: Duration = Duration::from_secs(30);
/// Attesa massima del worker alla chiusura dell'app.
const ATTESA_CHIUSURA: Duration = Duration::from_millis(500);
const LARGHEZZA_MAX: f32 = 880.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sezione {
    Cuffia,
    Equalizzatore,
    Surround,
}

pub struct CuffieUi {
    canali: Option<Canali>,
    inviate: u64,
    confermate: u64,
    percorso: PathBuf,
    dati: Dati,
    caricati: bool,
    da_salvare: bool,
    cuffie: Vec<StatoCuffia>,
    /// La prima ricerca è terminata.
    rilevate: bool,
    selezionata: usize,
    /// `None` finché l'utente non sceglie.
    sezione: Option<Sezione>,
    audio: Option<audio::StatoAudio>,
    dispositivi: Result<Vec<audio::Dispositivo>, String>,
    applicazione_in_corso: bool,
    errore: Option<String>,
    parametrico: bool,
    nome_preset: String,
    curva: Option<(audio::Profilo, Vec<f64>)>,
    ultima_lettura: Instant,
}

impl CuffieUi {
    pub fn new() -> Self {
        Self::con_percorso(dati::percorso_predefinito())
    }

    /// Il file si legge solo alla prima apertura della pagina.
    fn con_percorso(percorso: PathBuf) -> Self {
        Self {
            canali: None,
            inviate: 0,
            confermate: 0,
            percorso,
            dati: Dati::default(),
            caricati: false,
            da_salvare: false,
            cuffie: Vec::new(),
            rilevate: false,
            selezionata: 0,
            sezione: None,
            audio: None,
            dispositivi: Ok(Vec::new()),
            applicazione_in_corso: false,
            errore: None,
            parametrico: false,
            nome_preset: String::new(),
            curva: None,
            ultima_lettura: Instant::now(),
        }
    }

    /// Cuffie collegate, come (chiave, nome), per la scheda del selettore.
    pub fn collegate(&self) -> impl Iterator<Item = (worker::Chiave, &str)> {
        self.cuffie
            .iter()
            .map(|s| (s.info.chiave, s.info.nome.as_str()))
    }

    /// Cerca le cuffie per il selettore; i valori si leggono aprendo la pagina.
    pub fn elenca(&mut self) {
        self.carica();
        self.avvia();
        self.invia(Richiesta::Elenca);
    }

    #[cfg(test)]
    pub fn finta(&mut self, chiave: worker::Chiave) {
        let driver = cuffie::dispositivi::tutti()
            .into_iter()
            .find(|d| d.vendor_id() == chiave.0 && d.product_ids().contains(&chiave.1))
            .expect("cuffia supportata");
        let info = worker::InfoCuffia::da(driver.as_ref(), chiave.1);
        self.cuffie = vec![StatoCuffia::new(info, &[])];
    }

    /// Chiamata quando si apre la pagina dal selettore.
    pub fn apri(&mut self) {
        self.carica();
        self.avvia();
        self.cerca();
    }

    fn avvia(&mut self) {
        if self.canali.is_none() {
            match worker::avvia() {
                Ok(canali) => {
                    self.canali = Some(canali);
                    self.inviate = 0;
                    self.confermate = 0;
                }
                Err(e) => {
                    self.errore = Some(format!("Impossibile avviare il controllo audio: {e}"))
                }
            }
        }
    }

    fn carica(&mut self) {
        if !self.caricati {
            self.dati = dati::leggi(&self.percorso);
            self.parametrico = !pagina_audio::e_grafico(&self.dati.profilo.bande);
            self.caricati = true;
        }
    }

    fn cerca(&mut self) {
        self.ultima_lettura = Instant::now();
        self.invia(Richiesta::Rileva);
        self.invia(Richiesta::Audio);
    }

    fn invia(&mut self, richiesta: Richiesta) {
        if let Some(canali) = &self.canali {
            if canali.tx.send(richiesta).is_ok() {
                self.inviate += 1;
            }
        }
    }

    fn occupato(&self) -> bool {
        self.canali.is_some() && self.confermate < self.inviate
    }

    /// Riceve gli eventi del worker; chiamata a ogni frame, anche a pagina
    /// chiusa. Ritorna `true` se serve ridisegnare spesso.
    pub fn aggiorna(&mut self) -> bool {
        while let Some(canali) = &self.canali {
            match canali.rx.try_recv() {
                Ok(evento) => self.ricevi(evento),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.canali = None;
                    self.applicazione_in_corso = false;
                    self.errore = Some(
                        "Il controllo audio si è interrotto: riapri la pagina per riavviarlo."
                            .into(),
                    );
                }
            }
        }
        self.occupato()
    }

    fn ricevi(&mut self, evento: Evento) {
        match evento {
            Evento::Cuffie(trovate) => {
                let scelta = self.cuffie.get(self.selezionata).map(|s| s.info.chiave);
                self.cuffie = trovate
                    .into_iter()
                    .map(|info| {
                        let memoria = self.dati.cuffie.get(&chiave_salvata(&info));
                        StatoCuffia::new(info, memoria.map(Vec::as_slice).unwrap_or_default())
                    })
                    .collect();
                self.selezionata = self
                    .cuffie
                    .iter()
                    .position(|s| Some(s.info.chiave) == scelta)
                    .unwrap_or(0);
                self.rilevate = true;
            }
            Evento::Letto(chiave, capacita, esito) => {
                if let Some(s) = self.cuffie.iter_mut().find(|s| s.info.chiave == chiave) {
                    s.letti.insert(capacita, esito);
                }
            }
            Evento::Scritto(chiave, comando, esito) => {
                let capacita = comando.capacita();
                let Some(s) = self.cuffie.iter_mut().find(|s| s.info.chiave == chiave) else {
                    return;
                };
                if s.bozza.get(&capacita) == Some(&comando) {
                    s.bozza.remove(&capacita);
                }
                match esito {
                    Ok(()) => {
                        if !sola_lettura(capacita) {
                            s.letti.remove(&capacita);
                        }
                        let cuffia = chiave_salvata(&s.info);
                        self.dati.ricorda(&cuffia, comando);
                        self.da_salvare = true;
                        self.salva();
                    }
                    Err(e) => {
                        self.errore = Some(format!(
                            "{}: impostazione non riuscita. {e}",
                            nome_capacita(capacita)
                        ));
                    }
                }
            }
            Evento::Audio(stato, dispositivi) => {
                self.audio = Some(stato);
                self.dispositivi = dispositivi;
            }
            Evento::Applicato(profilo, esito) => {
                self.applicazione_in_corso = false;
                match esito {
                    Ok(()) => {
                        self.dati.applicato = Some(profilo);
                        self.da_salvare = true;
                        self.salva();
                    }
                    Err(e) => {
                        self.errore = Some(format!("Applicazione dell'audio non riuscita: {e}"));
                    }
                }
            }
            Evento::Errore(e) => self.errore = Some(e),
            Evento::Inattivo(ricevute) => self.confermate = ricevute,
        }
    }

    fn salva(&mut self) {
        if self.da_salvare && self.caricati {
            self.da_salvare = false;
            if let Err(e) = dati::scrivi(&self.percorso, &self.dati) {
                self.errore = Some(format!("Salvataggio di audio.json non riuscito: {e}"));
            }
        }
    }

    /// Rilegge periodicamente lo stato della cuffia selezionata.
    fn rileggi(&mut self) {
        if self.ultima_lettura.elapsed() < RILETTURA || self.occupato() {
            return;
        }
        self.ultima_lettura = Instant::now();
        if let Some(s) = self.cuffie.get(self.selezionata) {
            let stato: Vec<_> = s
                .info
                .leggibili
                .iter()
                .copied()
                .filter(|c| sola_lettura(*c))
                .collect();
            if !stato.is_empty() {
                let chiave = s.info.chiave;
                self.invia(Richiesta::Leggi(chiave, stato));
            }
        }
    }

    fn sezione_attuale(&self) -> Sezione {
        match self.sezione {
            Some(Sezione::Cuffia) | None if !self.cuffie.is_empty() => Sezione::Cuffia,
            Some(Sezione::Surround) => Sezione::Surround,
            _ => Sezione::Equalizzatore,
        }
    }

    /// Disegna la pagina. Ritorna `true` per tornare al selettore.
    pub fn disegna(&mut self, ctx: &egui::Context) -> bool {
        self.rileggi();
        let theme = Theme::load(ctx);
        let schermo = ctx.screen_rect();
        let mut indietro = false;
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(theme.canvas))
            .show(ctx, |ui| {
                let laterale = Rect::from_min_size(
                    schermo.min,
                    Vec2::new(tokens::SIDEBAR_W, schermo.height()),
                );
                indietro = zona(ui, laterale, |ui| self.barra_laterale(ui, &theme));
                let contenuto =
                    Rect::from_min_max(Pos2::new(laterale.right(), schermo.top()), schermo.max);
                zona(ui, contenuto, |ui| self.contenuto(ui, &theme));
            });
        // Durante un trascinamento si aspetta il rilascio.
        if !ctx.input(|i| i.pointer.any_down()) {
            self.salva();
        }
        indietro
    }

    fn barra_laterale(&mut self, ui: &mut Ui, theme: &Theme) -> bool {
        let rect = ui.max_rect();
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, theme.panel);
        ui.painter().vline(
            rect.right() - tokens::BORDER_W * 0.5,
            rect.y_range(),
            Stroke::new(tokens::BORDER_W, theme.border_subtle),
        );
        ui.spacing_mut().item_spacing.y = tokens::NAV_ITEM_GAP;

        ui.add_space(tokens::SPACE_5);
        ui.horizontal(|ui| {
            ui.add_space(tokens::SPACE_5);
            let (logo, _) = ui.allocate_exact_size(Vec2::splat(tokens::LOGO_SIZE), Sense::hover());
            ui.painter().rect_filled(logo, 2, theme.accent);
            icons::paint(
                ui.painter(),
                Rect::from_center_size(logo.center(), Vec2::splat(tokens::ICON_INLINE)),
                Icon::Headphones,
                theme.text_on_accent,
            );
            ui.add_space(tokens::SPACE_3);
            let _ = text::h2(ui, "Audio e cuffie");
        });
        ui.add_space(tokens::SPACE_3);
        let mut indietro = false;
        ui.horizontal(|ui| {
            ui.add_space(tokens::SPACE_5);
            indietro = ui.add(Button::secondary("Dispositivi")).clicked();
        });
        ui.add_space(tokens::SPACE_5);

        let attuale = self.sezione_attuale();
        if !self.cuffie.is_empty() {
            gruppo(ui, "Cuffia");
            if voce(
                ui,
                theme,
                Icon::Headphones,
                "Impostazioni",
                attuale == Sezione::Cuffia,
            ) {
                self.sezione = Some(Sezione::Cuffia);
            }
            ui.add_space(tokens::SPACE_6);
        }
        gruppo(ui, "Qualsiasi cuffia");
        for (sezione, icona, nome) in [
            (Sezione::Equalizzatore, Icon::Pulse, "Equalizzatore"),
            (Sezione::Surround, Icon::Crosshair, "Surround 3D"),
        ] {
            if voce(ui, theme, icona, nome, attuale == sezione) {
                self.sezione = Some(sezione);
            }
        }

        ui.add_space(tokens::SPACE_6);
        ui.horizontal(|ui| {
            ui.add_space(tokens::SPACE_5);
            let cerca = Button::secondary("Cerca cuffie")
                .size(Size::Small)
                .enabled(!self.occupato());
            if ui.add(cerca).clicked() {
                self.cerca();
            }
        });
        indietro
    }

    fn contenuto(&mut self, ui: &mut Ui, theme: &Theme) {
        let area = ui.max_rect();
        let sezione = self.sezione_attuale();
        let testata = Rect::from_min_size(area.min, Vec2::new(area.width(), tokens::TOPBAR_H));
        zona(ui, testata, |ui| self.testata(ui, theme, sezione));
        ui.painter().hline(
            area.x_range(),
            testata.bottom() - tokens::BORDER_W * 0.5,
            Stroke::new(tokens::BORDER_W, theme.border_subtle),
        );

        let mut alto = testata.bottom();
        if let Some(errore) = self.errore.clone() {
            let righe = Rect::from_min_max(
                Pos2::new(area.left() + tokens::PAGE_PAD, alto + tokens::SPACE_2),
                Pos2::new(area.right() - tokens::PAGE_PAD, area.bottom()),
            );
            alto = zona(ui, righe, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .add(Button::secondary("Chiudi").size(Size::Small))
                        .clicked()
                    {
                        self.errore = None;
                    }
                    ui.add_space(tokens::SPACE_2);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(errore)
                                .font(theme::font_label())
                                .color(theme.error),
                        )
                        .wrap(),
                    );
                });
                ui.min_rect().bottom()
            }) + tokens::SPACE_2;
        }

        let con_barra = sezione != Sezione::Cuffia;
        let piede = if con_barra {
            tokens::PANEL_FOOTER_H
        } else {
            0.0
        };
        let corpo = Rect::from_min_max(
            Pos2::new(area.left(), alto),
            Pos2::new(area.right(), area.bottom() - piede),
        );
        zona(ui, corpo, |ui| {
            egui::ScrollArea::vertical()
                .id_salt(("audio", sezione as u8))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_space(tokens::SPACE_5);
                    ui.horizontal(|ui| {
                        ui.add_space(tokens::PAGE_PAD);
                        ui.vertical(|ui| {
                            let libera = corpo.width() - tokens::PAGE_PAD * 2.0;
                            ui.set_width(libera.min(LARGHEZZA_MAX));
                            if self.rilevate && self.cuffie.is_empty() {
                                nessuna_cuffia(ui, theme);
                            }
                            match sezione {
                                Sezione::Cuffia => self.pagina_cuffia(ui),
                                Sezione::Equalizzatore => self.pagina_equalizzatore(ui),
                                Sezione::Surround => self.pagina_surround(ui),
                            }
                            ui.add_space(tokens::SPACE_8);
                        });
                    });
                });
        });

        if con_barra {
            let barra = Rect::from_min_max(Pos2::new(area.left(), corpo.bottom()), area.max);
            ui.painter().hline(
                barra.x_range(),
                barra.top() + tokens::BORDER_W * 0.5,
                Stroke::new(tokens::BORDER_W, theme.border_subtle),
            );
            let interno = barra.shrink2(Vec2::new(tokens::PAGE_PAD, tokens::SPACE_2));
            let mut figlio = ui.new_child(
                UiBuilder::new()
                    .max_rect(interno)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            self.barra_applica(&mut figlio);
        }
    }

    fn testata(&mut self, ui: &mut Ui, theme: &Theme, sezione: Sezione) {
        let rect = ui.max_rect();
        let mut riga = ui.new_child(
            UiBuilder::new()
                .max_rect(rect.shrink2(Vec2::new(tokens::PAGE_PAD, 0.0)))
                .layout(Layout::left_to_right(Align::Center)),
        );
        let _ = text::h1(
            &mut riga,
            match sezione {
                Sezione::Cuffia => "Cuffia",
                Sezione::Equalizzatore => "Equalizzatore",
                Sezione::Surround => "Surround 3D",
            },
        );
        riga.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if sezione == Sezione::Cuffia && self.cuffie.len() > 1 {
                let nomi: Vec<String> = self
                    .cuffie
                    .iter()
                    .map(|s| crate::app::truncate_chars(&s.info.nome, 36))
                    .collect();
                let voci: Vec<(usize, &str)> = nomi
                    .iter()
                    .enumerate()
                    .map(|(i, n)| (i, n.as_str()))
                    .collect();
                let r = Select::new("cuffia_scelta", &voci, Some(self.selezionata))
                    .width(320.0)
                    .show(ui, theme);
                if let Some(i) = r.selected.filter(|_| r.changed) {
                    self.selezionata = i;
                }
                ui.add_space(tokens::SPACE_3);
            }
            if self.occupato() {
                let _ = text::hint(ui, "Comunicazione in corso…");
            } else if !self.rilevate && self.canali.is_some() {
                let _ = text::hint(ui, "Ricerca delle cuffie…");
            }
        });
    }

    /// Ferma i thread prima della chiusura dell'app.
    pub fn chiudi(&mut self) {
        self.salva();
        if let Some(canali) = self.canali.take() {
            drop(canali.tx);
            // Se il worker è bloccato in una chiamata lo si lascia finire da sé.
            let _ = canali.finito.recv_timeout(ATTESA_CHIUSURA);
        }
    }
}

fn nessuna_cuffia(ui: &mut Ui, theme: &Theme) {
    egui::Frame::NONE
        .stroke(Stroke::new(tokens::BORDER_W, theme.border_subtle))
        .inner_margin(tokens::CARD_PAD)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let _ = text::h2(ui, "Nessuna cuffia riconosciuta");
            let aiuto = if cfg!(target_os = "linux") {
                "Controlla che la cuffia (o il suo ricevitore USB) sia collegata e accesa e che le \
                 regole udev siano installate (99-mouse-control-center.rules), poi premi «Cerca \
                 cuffie»."
            } else {
                "Controlla che la cuffia (o il suo ricevitore USB) sia collegata e accesa e che il \
                 programma del produttore sia chiuso, poi premi «Cerca cuffie»."
            };
            let _ = text::caption(ui, aiuto);
            let _ = text::caption(
                ui,
                "Equalizzatore e surround di sistema funzionano comunque con qualsiasi cuffia.",
            );
        });
    ui.add_space(tokens::SECTION_GAP);
}

fn zona<R>(ui: &mut Ui, rect: Rect, aggiungi: impl FnOnce(&mut Ui) -> R) -> R {
    let mut figlio = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min)),
    );
    figlio.set_clip_rect(rect.intersect(ui.clip_rect()));
    aggiungi(&mut figlio)
}

fn gruppo(ui: &mut Ui, titolo: &str) {
    ui.horizontal(|ui| {
        ui.add_space(tokens::SPACE_5);
        let _ = text::overline(ui, titolo);
    });
    ui.add_space(tokens::SPACE_2);
}

/// Voce di navigazione, come nella barra laterale principale.
fn voce(ui: &mut Ui, theme: &Theme, icona: Icon, nome: &str, attiva: bool) -> bool {
    let (rect, risposta) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), tokens::NAV_H),
        Sense::click(),
    );
    let sopra = risposta.hovered();
    if attiva {
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, theme.surface);
        let barra = Rect::from_min_size(rect.min, Vec2::new(tokens::FOCUS_W, rect.height()));
        ui.painter()
            .rect_filled(barra, CornerRadius::ZERO, theme.accent);
    } else if sopra {
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, theme.elevated);
    }
    let colore = if attiva || sopra {
        theme.text_primary
    } else {
        theme.text_secondary
    };
    let x = rect.left() + tokens::SPACE_5;
    icons::paint(
        ui.painter(),
        Rect::from_center_size(
            Pos2::new(x + tokens::ICON_SIDEBAR * 0.5, rect.center().y),
            Vec2::splat(tokens::ICON_SIDEBAR),
        ),
        icona,
        colore,
    );
    ui.painter().text(
        Pos2::new(x + tokens::ICON_SIDEBAR + tokens::SPACE_3, rect.center().y),
        Align2::LEFT_CENTER,
        nome,
        FontId::new(tokens::font::LABEL_SIZE, theme::family_medium()),
        colore,
    );
    risposta
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}
