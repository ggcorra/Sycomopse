//! Sezioni valide per qualsiasi cuffia: equalizzatore e surround di sistema.

use super::controlli::{
    bande_verticali, campo, cursore, curva, frequenze_curva, hz, intestazione, separatore,
};
use super::dati::PresetUtente;
use super::worker::Richiesta;
use super::CuffieUi;
use crate::ui::icons::Icon;
use crate::ui::theme::Theme;
use crate::ui::tokens;
use crate::ui::widgets::{
    badge::{self, Tone},
    button::{icon_button_sm, Button, Size},
    input,
    segmented::SegmentedControl,
    select::Select,
    text, toggle,
};
use crate::views::common;
use audio::{Banda, Profilo, TipoFiltro, PRESET};
use eframe::egui::{self, Ui};

const FILTRI: [(TipoFiltro, &str); 6] = [
    (TipoFiltro::Picco, "Picco"),
    (TipoFiltro::ScaffaleBasso, "Scaffale basso"),
    (TipoFiltro::ScaffaleAlto, "Scaffale alto"),
    (TipoFiltro::PassaBasso, "Passa basso"),
    (TipoFiltro::PassaAlto, "Passa alto"),
    (TipoFiltro::Notch, "Notch"),
];

/// Vero se le bande sono quelle dell'equalizzatore grafico a 10 bande.
pub fn e_grafico(bande: &[Banda]) -> bool {
    let riferimento = audio::grafico_10([0.0; 10]);
    bande.len() == riferimento.len()
        && bande
            .iter()
            .zip(&riferimento)
            .all(|(b, r)| b.frequenza == r.frequenza && b.q == r.q && b.tipo == r.tipo)
}

fn guadagni(bande: &[Banda]) -> Vec<f32> {
    bande.iter().map(|b| b.guadagno_db as f32).collect()
}

/// Riga "nome ............ interruttore".
fn interruttore(ui: &mut Ui, nome: &str, valore: &mut bool) -> bool {
    let mut cambiato = false;
    ui.horizontal(|ui| {
        let _ = text::label(ui, nome);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            cambiato = toggle::toggle(ui, valore).changed();
        });
    });
    cambiato
}

fn corto(testo: &str, max: usize) -> String {
    crate::app::truncate_chars(testo, max)
}

impl CuffieUi {
    /// Profilo da applicare: la bozza senza le parti spente.
    pub(super) fn da_applicare(&self) -> Profilo {
        let mut p = self.dati.profilo.clone();
        p.attivo = self.dati.eq_attivo || p.surround.attivo;
        if !self.dati.eq_attivo {
            p.bande.clear();
            p.preamp_db = 0.0;
            p.preamp_auto = true;
        }
        p
    }

    pub(super) fn non_applicato(&self) -> bool {
        let nuovo = self.da_applicare();
        match &self.dati.applicato {
            Some(a) if a.attivo || nuovo.attivo => *a != nuovo,
            Some(_) => false,
            None => nuovo.attivo,
        }
    }

    fn annulla_modifiche(&mut self) {
        let Some(a) = self.dati.applicato.clone() else {
            return;
        };
        self.dati.eq_attivo = a.attivo && !a.bande.is_empty();
        if self.dati.eq_attivo {
            self.dati.profilo.bande = a.bande;
            self.dati.profilo.preamp_db = a.preamp_db;
            self.dati.profilo.preamp_auto = a.preamp_auto;
            self.parametrico = !e_grafico(&self.dati.profilo.bande);
        }
        self.dati.profilo.surround = a.surround;
        self.dati.profilo.dispositivo = a.dispositivo;
        self.da_salvare = true;
    }

    /// Avviso quando il motore audio non si può usare.
    fn avviso_motore(&self, ui: &mut Ui) {
        match &self.audio {
            Some(a) if !a.disponibile => {
                let _ = badge::status(ui, "Motore audio non disponibile", Tone::Danger);
                common::status(ui, &a.messaggio, false);
                let _ = text::hint(ui, "Puoi preparare la bozza; «Applica» resta disattivato.");
                common::gap(ui);
            }
            _ => {}
        }
    }

    pub(super) fn pagina_equalizzatore(&mut self, ui: &mut Ui) {
        let theme = Theme::load(ui.ctx());
        self.avviso_motore(ui);
        let prima = (self.dati.profilo.clone(), self.dati.eq_attivo);

        if interruttore(ui, "Equalizzatore di sistema", &mut self.dati.eq_attivo) {
            self.da_salvare = true;
        }
        separatore(ui);
        self.scelta_uscita(ui, &theme);
        common::gap(ui);

        common::section(ui, "Preset");
        self.scelta_preset(ui, &theme);
        common::gap(ui);

        common::section(ui, "Curva della bozza");
        let frequenze = frequenze_curva();
        if self
            .curva
            .as_ref()
            .is_none_or(|(p, _)| *p != self.dati.profilo)
        {
            let db = self.dati.profilo.risposta_db(&frequenze);
            self.curva = Some((self.dati.profilo.clone(), db));
        }
        if let Some((_, db)) = &self.curva {
            curva(ui, &frequenze, db);
        }
        common::gap(ui);

        common::section(ui, "Bande");
        let voci = [(false, "Grafico a 10 bande"), (true, "Parametrico")];
        let r = SegmentedControl::new("modo_eq", &voci, Some(self.parametrico)).show(ui, &theme);
        self.parametrico = r.selected.unwrap_or(self.parametrico);
        ui.add_space(tokens::SPACE_3);
        if self.parametrico {
            self.bande_parametriche(ui, &theme);
        } else {
            self.bande_grafiche(ui);
        }
        common::gap(ui);

        common::section(ui, "Preamplificazione");
        let p = &mut self.dati.profilo;
        interruttore(ui, "Automatica (evita la distorsione)", &mut p.preamp_auto);
        let nome = if p.preamp_auto {
            "Limite massimo"
        } else {
            "Guadagno"
        };
        intestazione(
            ui,
            nome,
            &format!("applicata: {:+.1} dB", p.preamp_effettivo()),
        );
        if let Some(v) = cursore(ui, "preamp", Some(p.preamp_db as f32), -30.0, 12.0, 0.5) {
            p.preamp_db = f64::from(v);
        }

        if prima != (self.dati.profilo.clone(), self.dati.eq_attivo) {
            self.da_salvare = true;
        }
    }

    fn scelta_uscita(&mut self, ui: &mut Ui, theme: &Theme) {
        intestazione(ui, "Uscita audio", "");
        let uscite = match &self.dispositivi {
            Ok(uscite) => uscite.as_slice(),
            Err(e) => {
                common::status(ui, e, false);
                &[]
            }
        };
        let mut nomi = vec!["Predefinita del sistema".to_string()];
        let mut id: Vec<Option<String>> = vec![None];
        for d in uscite {
            let coda = if d.predefinito { " (predefinita)" } else { "" };
            nomi.push(format!("{}{coda}", corto(&d.nome, 48)));
            id.push(Some(d.id.clone()));
        }
        let scelta = &mut self.dati.profilo.dispositivo;
        if !id.contains(scelta) {
            let assente = scelta.clone().unwrap_or_default();
            nomi.push(format!("{} (non collegata)", corto(&assente, 40)));
            id.push(Some(assente));
        }
        let voci: Vec<(usize, &str)> = nomi
            .iter()
            .enumerate()
            .map(|(i, n)| (i, n.as_str()))
            .collect();
        let attuale = id.iter().position(|d| d == scelta);
        let r = Select::new("uscita_audio", &voci, attuale)
            .width(ui.available_width().min(440.0))
            .show(ui, theme);
        if r.changed {
            if let Some(d) = r.selected.and_then(|i| id.get(i)) {
                scelta.clone_from(d);
                self.da_salvare = true;
            }
        }
    }

    fn bande_del_preset(&self, nome: &str) -> Option<Vec<Banda>> {
        audio::preset(nome).or_else(|| {
            self.dati
                .preset
                .iter()
                .find(|p| p.nome == nome)
                .map(|p| p.bande.clone())
        })
    }

    fn scelta_preset(&mut self, ui: &mut Ui, theme: &Theme) {
        let nomi: Vec<String> = PRESET
            .iter()
            .map(|p| p.0.to_string())
            .chain(self.dati.preset.iter().map(|p| p.nome.clone()))
            .collect();
        let mostrati: Vec<String> = nomi.iter().map(|n| corto(n, 26)).collect();
        let voci: Vec<(usize, &str)> = mostrati
            .iter()
            .enumerate()
            .map(|(i, n)| (i, n.as_str()))
            .collect();
        // Il preset risulta scelto solo finché le bande coincidono.
        let attuale = nomi
            .iter()
            .position(|n| self.bande_del_preset(n).as_ref() == Some(&self.dati.profilo.bande));
        let mut elimina = false;
        ui.horizontal(|ui| {
            let r = Select::new("preset_sistema", &voci, attuale)
                .width(240.0)
                .show(ui, theme);
            if r.changed {
                if let Some(bande) = r
                    .selected
                    .and_then(|i| nomi.get(i))
                    .and_then(|n| self.bande_del_preset(n))
                {
                    self.parametrico = !e_grafico(&bande);
                    self.dati.profilo.bande = bande;
                    self.da_salvare = true;
                }
            }
            if attuale.is_some_and(|i| i >= PRESET.len()) {
                elimina = ui.add(Button::danger("Elimina preset")).clicked();
            }
        });
        if let Some(i) = attuale.filter(|_| elimina) {
            self.dati.preset.remove(i - PRESET.len());
            self.da_salvare = true;
        }
        ui.add_space(tokens::SPACE_2);
        ui.horizontal(|ui| {
            campo(ui, 240.0, |ui| {
                input::text_input(ui, &mut self.nome_preset, "Nome del nuovo preset", 240.0);
            });
            let salva =
                Button::secondary("Salva come preset").enabled(!self.nome_preset.trim().is_empty());
            if ui.add(salva).clicked() {
                self.salva_preset();
            }
        });
    }

    pub(super) fn salva_preset(&mut self) {
        let nome = self.nome_preset.trim().to_string();
        if nome.is_empty() {
            return;
        }
        if audio::preset(&nome).is_some() {
            self.errore = Some(format!(
                "«{nome}» è un preset incorporato: scegli un altro nome."
            ));
            return;
        }
        let bande = self.dati.profilo.bande.clone();
        match self.dati.preset.iter_mut().find(|p| p.nome == nome) {
            Some(p) => p.bande = bande,
            None => self.dati.preset.push(PresetUtente { nome, bande }),
        }
        self.nome_preset.clear();
        self.da_salvare = true;
    }

    fn bande_grafiche(&mut self, ui: &mut Ui) {
        let bande = &mut self.dati.profilo.bande;
        if !e_grafico(bande) {
            let _ = text::caption(
                ui,
                "Le bande attuali sono parametriche e non si possono mostrare come grafico.",
            );
            ui.add_space(tokens::SPACE_2);
            if ui
                .add(Button::secondary("Sostituisci con un grafico piatto"))
                .clicked()
            {
                *bande = audio::grafico_10([0.0; 10]);
            }
            return;
        }
        let etichette: Vec<String> = bande.iter().map(|b| hz(b.frequenza)).collect();
        let mut valori = guadagni(bande);
        if bande_verticali(ui, "eq_sistema", &mut valori, &etichette, -12.0, 12.0, 0.5) {
            for (b, v) in bande.iter_mut().zip(valori) {
                b.guadagno_db = f64::from(v);
            }
        }
        let _ = text::hint(
            ui,
            "Frequenze in Hz, guadagni in dB. Doppio clic su una banda: zero.",
        );
    }

    fn bande_parametriche(&mut self, ui: &mut Ui, theme: &Theme) {
        let bande = &mut self.dati.profilo.bande;
        let mut togli = None;
        for (i, b) in bande.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                let id = format!("tipo_banda_{i}");
                let r = Select::new(&id, &FILTRI, Some(b.tipo))
                    .width(160.0)
                    .show(ui, theme);
                b.tipo = r.selected.unwrap_or(b.tipo);
                campo(ui, 120.0, |ui| {
                    input::decimal_input(ui, &mut b.frequenza, 20.0..=20000.0, 0, 5.0, "Hz", 120.0);
                });
                campo(ui, 100.0, |ui| {
                    input::decimal_input(ui, &mut b.guadagno_db, -24.0..=24.0, 1, 0.1, "dB", 100.0);
                });
                campo(ui, 90.0, |ui| {
                    input::decimal_input(ui, &mut b.q, 0.1..=20.0, 2, 0.02, "Q", 90.0);
                });
                if icon_button_sm(ui, Icon::X, "Rimuovi banda", false).clicked() {
                    togli = Some(i);
                }
            });
        }
        if let Some(i) = togli {
            bande.remove(i);
        }
        ui.add_space(tokens::SPACE_2);
        let aggiungi = Button::secondary("Aggiungi banda")
            .size(Size::Small)
            .enabled(bande.len() < audio::modello::MAX_BANDE);
        if ui.add(aggiungi).clicked() {
            bande.push(Banda::default());
        }
    }

    pub(super) fn pagina_surround(&mut self, ui: &mut Ui) {
        self.avviso_motore(ui);
        let prima = self.dati.profilo.surround;
        let mut s = prima;

        interruttore(ui, "Surround 3D virtuale (7.1 per cuffie)", &mut s.attivo);
        separatore(ui);

        intestazione(ui, "Intensità", &format!("{}%", s.intensita));
        if let Some(v) = cursore(
            ui,
            "intensita",
            Some(f32::from(s.intensita)),
            0.0,
            100.0,
            1.0,
        ) {
            s.intensita = v as u8;
        }
        separatore(ui);
        intestazione(
            ui,
            "Ampiezza della stanza",
            &format!("{}%", s.ampiezza_stanza),
        );
        let stanza = Some(f32::from(s.ampiezza_stanza));
        if let Some(v) = cursore(ui, "stanza", stanza, 0.0, 100.0, 1.0) {
            s.ampiezza_stanza = v as u8;
        }
        separatore(ui);
        intestazione(
            ui,
            "Angolo dei diffusori laterali",
            &format!("{:.0}°", s.angolo_laterali),
        );
        let lati = Some(s.angolo_laterali as f32);
        if let Some(v) = cursore(ui, "laterali", lati, 90.0, 110.0, 1.0) {
            s.angolo_laterali = f64::from(v);
        }
        separatore(ui);
        intestazione(
            ui,
            "Angolo dei diffusori posteriori",
            &format!("{:.0}°", s.angolo_posteriori),
        );
        let dietro = Some(s.angolo_posteriori as f32);
        if let Some(v) = cursore(ui, "posteriori", dietro, 135.0, 150.0, 1.0) {
            s.angolo_posteriori = f64::from(v);
        }
        if s != prima {
            self.dati.profilo.surround = s;
            self.da_salvare = true;
        }
        common::gap(ui);

        common::section(ui, "Requisiti");
        match &self.audio {
            None => {
                let _ = text::caption(ui, "Verifica del motore audio in corso…");
            }
            Some(a) => {
                common::status(ui, &format!("{}: {}", a.motore, a.messaggio), a.disponibile);
                for nota in &a.note {
                    let _ = text::caption(ui, &format!("• {nota}"));
                }
            }
        }
        ui.add_space(tokens::SPACE_3);
        let _ = text::hint(
            ui,
            "Dolby Atmos e DTS sono tecnologie proprietarie e non sono incluse: \
             questo surround usa un nostro modello di ascolto (HRTF) sintetico.",
        );
        if cfg!(windows) {
            ui.add_space(tokens::SPACE_3);
            if ui
                .add(Button::secondary("Apri impostazioni audio di Windows"))
                .clicked()
            {
                self.invia(Richiesta::ImpostazioniAudio);
            }
        }
    }

    /// Barra fissa in basso con lo stato della bozza.
    pub(super) fn barra_applica(&mut self, ui: &mut Ui) {
        let disponibile = self.audio.as_ref().is_some_and(|a| a.disponibile);
        let nuovo = self.da_applicare();
        let sporco = self.non_applicato();
        let (testo, tono) = if self.applicazione_in_corso {
            ("Applicazione in corso…", Tone::Warning)
        } else if sporco {
            ("Modifiche non applicate", Tone::Warning)
        } else if self.audio.is_none() {
            ("Verifica del motore audio…", Tone::Neutral)
        } else if nuovo.attivo {
            ("Applicato", Tone::Success)
        } else {
            ("Elaborazione audio spenta", Tone::Neutral)
        };
        let _ = badge::status(ui, testo, tono);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let applica = Button::primary("Applica")
                .enabled(disponibile && !self.applicazione_in_corso && (sporco || nuovo.attivo));
            if ui.add(applica).clicked() {
                self.applicazione_in_corso = true;
                self.invia(Richiesta::Applica(nuovo));
            }
            if sporco
                && self.dati.applicato.is_some()
                && ui.add(Button::secondary("Annulla modifiche")).clicked()
            {
                self.annulla_modifiche();
            }
        });
    }
}
