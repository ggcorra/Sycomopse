//! Sezione della cuffia: un controllo per ogni funzione dichiarata dal driver.

use super::controlli::{bande_verticali, campo, cursore, hz, intestazione, separatore};
use super::worker::{InfoCuffia, Richiesta};
use super::CuffieUi;
use crate::ui::theme::Theme;
use crate::ui::tokens;
use crate::ui::widgets::{
    badge::{self, Tone},
    button::{Button, Size},
    input,
    segmented::SegmentedControl,
    select::Select,
    text, toggle,
};
use crate::views::common;
use cuffie::modello::*;
use eframe::egui::{self, Color32, CornerRadius, Sense, Ui, Vec2};
use std::collections::HashMap;

/// Valori e bozze di una cuffia collegata.
pub struct StatoCuffia {
    pub info: InfoCuffia,
    /// Ultima lettura dal dispositivo.
    pub letti: HashMap<Capacita, Result<Valore, String>>,
    /// Comandi inviati e non ancora confermati.
    pub bozza: HashMap<Capacita, Comando>,
    pub eq: Vec<f32>,
    pub parametrico: Vec<BandaParametrica>,
    /// Modalità del pulsante ANC non ancora inviate.
    pub pulsante_anc: [bool; 3],
}

pub fn chiave_salvata(info: &InfoCuffia) -> String {
    format!("{:04x}:{:04x}", info.chiave.0, info.chiave.1)
}

impl StatoCuffia {
    pub fn new(info: InfoCuffia, memoria: &[Comando]) -> Self {
        let mut eq = info
            .eq
            .as_ref()
            .map(|i| vec![i.base; i.bande])
            .unwrap_or_default();
        let mut parametrico = info
            .parametrico
            .as_ref()
            .map(bande_iniziali)
            .unwrap_or_default();
        let mut pulsante_anc = [false; 3];
        for comando in memoria {
            match comando {
                Comando::Equalizzatore(v) if v.len() == eq.len() => eq.clone_from(v),
                Comando::EqualizzatoreParametrico(v) if v.len() == parametrico.len() => {
                    parametrico.clone_from(v);
                }
                &Comando::AncModalitaPulsante {
                    spenta,
                    anc,
                    ambiente,
                } => pulsante_anc = [spenta, anc, ambiente],
                _ => {}
            }
        }
        StatoCuffia {
            info,
            letti: HashMap::new(),
            bozza: HashMap::new(),
            eq,
            parametrico,
            pulsante_anc,
        }
    }
}

/// Bande distribuite in scala logaritmica, tutte a guadagno di base.
fn bande_iniziali(info: &InfoParametrico) -> Vec<BandaParametrica> {
    let min = info.freq_min.max(31.0);
    let max = info.freq_max.min(16000.0).max(min);
    let tipo = if info.filtri.contains(&TipoFiltro::Peaking) {
        TipoFiltro::Peaking
    } else {
        info.filtri.first().copied().unwrap_or_default()
    };
    (0..info.bande)
        .map(|i| {
            let t = i as f32 / info.bande.saturating_sub(1).max(1) as f32;
            BandaParametrica {
                frequenza: (min * (max / min).powf(t)).round(),
                guadagno: info.guadagno_base,
                q: 1.41f32.clamp(info.q_min, info.q_max),
                tipo,
            }
        })
        .collect()
}

pub fn nome_capacita(c: Capacita) -> &'static str {
    use Capacita::*;
    match c {
        Sidetone => "Sidetone (ritorno della propria voce)",
        Batteria => "Batteria",
        SuonoNotifica => "Suono di notifica",
        Luci => "Luci",
        ColoreLuci => "Colore delle luci",
        TempoInattivita => "Spegnimento automatico (minuti)",
        Chatmix => "Bilanciamento gioco / chat",
        MessaggiVocali => "Messaggi vocali",
        RuotaPerMuto => "Ruota il braccetto per silenziare",
        PresetEqualizzatore => "Preset dell'equalizzatore",
        Equalizzatore => "Equalizzatore grafico",
        EqualizzatoreParametrico => "Equalizzatore parametrico",
        LuminositaLedMuto => "Luminosità del LED microfono muto",
        VolumeMicrofono => "Volume del microfono",
        LimitatoreVolume => "Limitatore di volume",
        BluetoothAllAccensione => "Bluetooth all'accensione",
        VolumeChiamataBluetooth => "Volume di gioco durante le chiamate Bluetooth",
        FiltroRumore => "Filtro del rumore del microfono",
        Anc => "Cancellazione del rumore",
        AncAllAvvio => "Cancellazione del rumore all'accensione",
        AncModalitaPulsante => "Modalità del pulsante ANC",
        MicrofonoCollegato => "Microfono collegato",
        MicrofonoMuto => "Microfono silenziato",
        VolumeCuffia => "Volume della cuffia",
    }
}

/// Valore numerico di un comando semplice (gli interruttori valgono 0 o 1).
fn numero(c: &Comando) -> Option<i32> {
    use Comando::*;
    Some(match *c {
        Sidetone(n)
        | SuonoNotifica(n)
        | TempoInattivita(n)
        | PresetEqualizzatore(n)
        | LuminositaLedMuto(n)
        | VolumeMicrofono(n)
        | VolumeChiamataBluetooth(n)
        | FiltroRumore(n)
        | Anc(n)
        | AncAllAvvio(n)
        | VolumeCuffia(n) => n.into(),
        Luci(b)
        | MessaggiVocali(b)
        | RuotaPerMuto(b)
        | LimitatoreVolume(b)
        | BluetoothAllAccensione(b) => b.into(),
        ColoreLuci { r, g, b } => i32::from_be_bytes([0, r, g, b]),
        Equalizzatore(_) | EqualizzatoreParametrico(_) | AncModalitaPulsante { .. } => return None,
    })
}

#[derive(Debug, PartialEq, Eq)]
pub enum Fonte {
    Inviato,
    Letto,
    Memoria,
}

/// Valore da mostrare: comando in volo, poi lettura, poi ultimo impostato.
pub fn valore(s: &StatoCuffia, memoria: &[Comando], c: Capacita) -> Option<(i32, Fonte)> {
    if let Some(v) = s.bozza.get(&c).and_then(numero) {
        return Some((v, Fonte::Inviato));
    }
    match s.letti.get(&c) {
        Some(Ok(Valore::Numero(n))) => return Some((*n, Fonte::Letto)),
        Some(Ok(Valore::Attivo(b))) => return Some(((*b).into(), Fonte::Letto)),
        _ => {}
    }
    memoria
        .iter()
        .find(|m| m.capacita() == c)
        .and_then(numero)
        .map(|v| (v, Fonte::Memoria))
}

fn descrizione(s: &StatoCuffia, memoria: &[Comando], c: Capacita) -> &'static str {
    if s.bozza.contains_key(&c) {
        return "invio in corso";
    }
    if matches!(s.letti.get(&c), Some(Ok(_))) {
        return "letto dalla cuffia";
    }
    let leggibile = s.info.leggibili.contains(&c);
    match (leggibile, memoria.iter().any(|m| m.capacita() == c)) {
        (false, true) => "valore non leggibile · mostro l'ultimo impostato",
        (false, false) => "valore non leggibile",
        (true, true) => "lettura non riuscita · mostro l'ultimo impostato",
        (true, false) => "non ancora letto",
    }
}

/// Riga di scelta tra valori discreti; ritorna quello cliccato.
fn scelta(
    ui: &mut Ui,
    theme: &Theme,
    c: Capacita,
    voci: &[(i32, &str)],
    v: Option<i32>,
) -> Option<u8> {
    let nome = format!("seg_{c:?}");
    let r = SegmentedControl::new(&nome, voci, v).show(ui, theme);
    r.selected.filter(|_| r.changed).map(|n| n as u8)
}

fn booleano(ui: &mut Ui, theme: &Theme, c: Capacita, v: Option<i32>) -> Option<bool> {
    scelta(ui, theme, c, &[(0, "Spento"), (1, "Acceso")], v).map(|n| n != 0)
}

fn livello(ui: &mut Ui, c: Capacita, v: Option<i32>) -> Option<u8> {
    let testo = v.map_or("—".to_string(), |v| format!("{v} / 128"));
    let _ = text::data(ui, &testo);
    cursore(
        ui,
        &format!("cur_{c:?}"),
        v.map(|v| v as f32),
        0.0,
        128.0,
        1.0,
    )
    .map(|v| v as u8)
}

const GRUPPI: [(&str, &[Capacita]); 5] = {
    use Capacita::*;
    [
        (
            "Microfono",
            &[
                Sidetone,
                VolumeMicrofono,
                FiltroRumore,
                RuotaPerMuto,
                LuminositaLedMuto,
            ],
        ),
        (
            "Ascolto",
            &[
                VolumeCuffia,
                LimitatoreVolume,
                Anc,
                AncAllAvvio,
                AncModalitaPulsante,
                MessaggiVocali,
                SuonoNotifica,
            ],
        ),
        (
            "Equalizzatore della cuffia",
            &[PresetEqualizzatore, Equalizzatore, EqualizzatoreParametrico],
        ),
        ("Luci e alimentazione", &[Luci, ColoreLuci, TempoInattivita]),
        (
            "Bluetooth",
            &[BluetoothAllAccensione, VolumeChiamataBluetooth],
        ),
    ]
};

/// Funzioni che hanno un controllo in pagina.
#[cfg(test)]
pub fn coperte() -> Vec<Capacita> {
    let mut tutte: Vec<_> = GRUPPI.iter().flat_map(|g| g.1.iter().copied()).collect();
    use Capacita::*;
    tutte.extend([Batteria, Chatmix, MicrofonoCollegato, MicrofonoMuto]);
    tutte
}

impl CuffieUi {
    pub(super) fn pagina_cuffia(&mut self, ui: &mut Ui) {
        let theme = Theme::load(ui.ctx());
        let Some(s) = self.cuffie.get_mut(self.selezionata) else {
            return;
        };
        let memoria = self
            .dati
            .cuffie
            .get(&chiave_salvata(&s.info))
            .map(Vec::as_slice)
            .unwrap_or_default();

        ui.horizontal(|ui| {
            let _ = text::h2(ui, &s.info.nome);
            ui.add_space(tokens::SPACE_3);
            badge::status(ui, "sperimentale", Tone::Warning).on_hover_text(
                "Il protocollo viene da HeadsetControl ed è stato provato solo in simulazione, \
                 non su questa cuffia. Se un comando non ha effetto, segnalalo.",
            );
        });
        let _ = text::hint(
            ui,
            "Sperimentale: comandi provati solo in simulazione, non su una cuffia vera.",
        );
        common::gap(ui);

        stato(ui, &theme, s);

        let mut invii = Vec::new();
        for (titolo, funzioni) in GRUPPI {
            if !funzioni.iter().any(|c| s.info.capacita.contains(c)) {
                continue;
            }
            common::section(ui, titolo);
            for &c in funzioni {
                if !s.info.capacita.contains(&c) {
                    continue;
                }
                intestazione(ui, nome_capacita(c), descrizione(s, memoria, c));
                ui.add_space(tokens::SPACE_1);
                if let Some(comando) = controllo(ui, &theme, s, memoria, c) {
                    invii.push(comando);
                }
                separatore(ui);
            }
            common::gap(ui);
        }

        let chiave = s.info.chiave;
        for comando in &invii {
            s.bozza.insert(comando.capacita(), comando.clone());
        }
        for comando in invii {
            self.invia(Richiesta::Scrivi(chiave, comando));
        }
    }
}

/// Letture di stato: batteria, chatmix, microfono.
fn stato(ui: &mut Ui, theme: &Theme, s: &StatoCuffia) {
    use Capacita::*;
    let presenti: Vec<_> = [Batteria, Chatmix, MicrofonoCollegato, MicrofonoMuto]
        .into_iter()
        .filter(|c| s.info.capacita.contains(c))
        .collect();
    if presenti.is_empty() {
        return;
    }
    common::section(ui, "Stato");
    for c in presenti {
        let mut barra = None;
        let testo = match s.letti.get(&c) {
            None => "in lettura…".to_string(),
            Some(Err(e)) => e.clone(),
            Some(Ok(Valore::Batteria(b))) => {
                barra = b.livello.map(|l| (f32::from(l) / 100.0, l <= 20));
                let livello = b.livello.map(|l| format!("{l}%"));
                match b.stato {
                    StatoBatteria::InUso => livello.unwrap_or_else(|| "non comunicata".into()),
                    StatoBatteria::InCarica => {
                        livello.map_or("in carica".into(), |l| format!("{l} · in carica"))
                    }
                    StatoBatteria::NonDisponibile => "cuffia spenta o non collegata".into(),
                }
            }
            Some(Ok(Valore::Numero(n))) => {
                barra = Some((*n as f32 / 128.0, false));
                match *n {
                    64 => "centro".into(),
                    n if n < 64 => format!("{n} / 128 · verso il gioco"),
                    n => format!("{n} / 128 · verso la chat"),
                }
            }
            Some(Ok(Valore::Attivo(b))) => if *b { "Sì" } else { "No" }.into(),
        };
        ui.horizontal(|ui| {
            let _ = text::label(ui, nome_capacita(c));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let _ = text::data(ui, &testo);
            });
        });
        if let Some((frazione, basso)) = barra {
            common::bar(
                ui,
                theme,
                frazione,
                if basso { theme.error } else { theme.accent },
            );
        }
        separatore(ui);
    }
    common::gap(ui);
}

/// Disegna il controllo di `c` e ritorna il comando da inviare, se richiesto.
fn controllo(
    ui: &mut Ui,
    theme: &Theme,
    s: &mut StatoCuffia,
    memoria: &[Comando],
    c: Capacita,
) -> Option<Comando> {
    use Capacita as C;
    let v = valore(s, memoria, c).map(|(v, _)| v);
    match c {
        C::Sidetone => livello(ui, c, v).map(Comando::Sidetone),
        C::VolumeMicrofono => livello(ui, c, v).map(Comando::VolumeMicrofono),
        C::VolumeCuffia => livello(ui, c, v).map(Comando::VolumeCuffia),
        C::Luci => booleano(ui, theme, c, v).map(Comando::Luci),
        C::MessaggiVocali => booleano(ui, theme, c, v).map(Comando::MessaggiVocali),
        C::RuotaPerMuto => booleano(ui, theme, c, v).map(Comando::RuotaPerMuto),
        C::LimitatoreVolume => booleano(ui, theme, c, v).map(Comando::LimitatoreVolume),
        C::BluetoothAllAccensione => booleano(ui, theme, c, v).map(Comando::BluetoothAllAccensione),
        C::VolumeChiamataBluetooth => {
            let voci = [(0, "Invariato"), (1, "Ridotto di 12 dB"), (2, "Silenziato")];
            scelta(ui, theme, c, &voci, v).map(Comando::VolumeChiamataBluetooth)
        }
        C::FiltroRumore => {
            let voci: &[(i32, &str)] = if s.info.livelli_rumore > 2 {
                &[(0, "Spento"), (1, "Basso"), (2, "Alto")]
            } else {
                &[(0, "Spento"), (1, "Acceso")]
            };
            scelta(ui, theme, c, voci, v).map(Comando::FiltroRumore)
        }
        C::Anc => {
            let voci = [(0, "Spenta"), (1, "ANC"), (2, "Ambiente")];
            scelta(ui, theme, c, &voci, v).map(Comando::Anc)
        }
        C::AncAllAvvio => {
            let voci = [
                (0, "Spenta"),
                (1, "ANC"),
                (2, "Ambiente"),
                (3, "Ultima usata"),
            ];
            scelta(ui, theme, c, &voci, v).map(Comando::AncAllAvvio)
        }
        C::LuminositaLedMuto => {
            let voci = [(0, "Spento"), (1, "Basso"), (2, "Medio"), (3, "Alto")];
            scelta(ui, theme, c, &voci, v).map(Comando::LuminositaLedMuto)
        }
        C::TempoInattivita => {
            let testi: Vec<(i32, String)> = s
                .info
                .minuti
                .iter()
                .map(|&m| {
                    let testo = if m == 0 { "Mai".into() } else { m.to_string() };
                    (m.into(), testo)
                })
                .collect();
            let voci: Vec<_> = testi.iter().map(|(m, t)| (*m, t.as_str())).collect();
            scelta(ui, theme, c, &voci, v).map(Comando::TempoInattivita)
        }
        C::SuonoNotifica => {
            let mut scelto = None;
            ui.horizontal(|ui| {
                for (id, nome) in [(0, "Riproduci suono 1"), (1, "Riproduci suono 2")] {
                    if ui.add(Button::secondary(nome).size(Size::Small)).clicked() {
                        scelto = Some(Comando::SuonoNotifica(id));
                    }
                }
            });
            scelto
        }
        C::ColoreLuci => colore(ui, v),
        C::PresetEqualizzatore => preset(ui, theme, s, v),
        C::Equalizzatore => grafico(ui, s),
        C::EqualizzatoreParametrico => parametrico(ui, theme, s),
        C::AncModalitaPulsante => pulsante_anc(ui, s),
        C::Batteria | C::Chatmix | C::MicrofonoCollegato | C::MicrofonoMuto => None,
    }
}

fn colore(ui: &mut Ui, v: Option<i32>) -> Option<Comando> {
    let theme = Theme::load(ui.ctx());
    let tavolozza: [[u8; 3]; 8] = [
        [255, 255, 255],
        [255, 0, 0],
        [255, 128, 0],
        [255, 255, 0],
        [0, 255, 0],
        [0, 255, 255],
        [0, 0, 255],
        [255, 0, 255],
    ];
    let attuale = v.map(|v| {
        let [_, r, g, b] = v.to_be_bytes();
        [r, g, b]
    });
    let mut scelto = None;
    ui.horizontal(|ui| {
        for rgb in tavolozza {
            let (rect, risposta) =
                ui.allocate_exact_size(Vec2::splat(tokens::BUTTON_SM_H), Sense::click());
            ui.painter().rect_filled(
                rect.shrink(tokens::SPACE_1),
                CornerRadius::ZERO,
                Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
            );
            if attuale == Some(rgb) || risposta.hovered() {
                ui.painter().rect_stroke(
                    rect,
                    CornerRadius::ZERO,
                    egui::Stroke::new(tokens::FOCUS_W, theme.accent),
                    egui::StrokeKind::Inside,
                );
            }
            if risposta.clicked() {
                scelto = Some(rgb);
            }
        }
        ui.add_space(tokens::SPACE_3);
        let _ = text::caption(ui, "Altro:");
        let mut libero = attuale.unwrap_or([128, 128, 128]);
        if ui.color_edit_button_srgb(&mut libero).changed() {
            scelto = Some(libero);
        }
    });
    scelto.map(|[r, g, b]| Comando::ColoreLuci { r, g, b })
}

fn preset(ui: &mut Ui, theme: &Theme, s: &StatoCuffia, v: Option<i32>) -> Option<Comando> {
    let n = s.info.numero_preset;
    let nomi: Vec<String> = (0..n)
        .map(|i| match s.info.preset.get(usize::from(i)) {
            Some(p) if s.info.preset.len() == usize::from(n) => p.nome.clone(),
            _ => format!("Preset {}", i + 1),
        })
        .collect();
    let voci: Vec<(i32, &str)> = nomi
        .iter()
        .enumerate()
        .map(|(i, nome)| (i as i32, nome.as_str()))
        .collect();
    let c = Capacita::PresetEqualizzatore;
    if n <= 5 {
        scelta(ui, theme, c, &voci, v).map(Comando::PresetEqualizzatore)
    } else {
        let r = Select::new("preset_cuffia", &voci, v)
            .width(220.0)
            .show(ui, theme);
        r.selected
            .filter(|_| r.changed)
            .map(|p| Comando::PresetEqualizzatore(p as u8))
    }
}

/// Bozza dell'equalizzatore grafico: si invia solo col pulsante.
fn grafico(ui: &mut Ui, s: &mut StatoCuffia) -> Option<Comando> {
    let theme = Theme::load(ui.ctx());
    let info = s.info.eq.clone()?;
    let _ = text::hint(
        ui,
        "Le barre sono una bozza: raggiungono la cuffia con «Invia alla cuffia». Doppio clic: zero.",
    );
    let etichette: Vec<String> = (1..=info.bande).map(|i| i.to_string()).collect();
    bande_verticali(
        ui,
        "eq_cuffia",
        &mut s.eq,
        &etichette,
        info.min,
        info.max,
        info.passo,
    );
    ui.add_space(tokens::SPACE_2);
    let mut comando = None;
    ui.horizontal(|ui| {
        if ui.add(Button::primary("Invia alla cuffia")).clicked() {
            comando = Some(Comando::Equalizzatore(s.eq.clone()));
        }
        if ui.add(Button::secondary("Azzera bozza")).clicked() {
            s.eq.fill(info.base);
        }
        let adatti: Vec<(usize, &str)> = s
            .info
            .preset
            .iter()
            .enumerate()
            .filter(|(_, p)| p.valori.len() == info.bande)
            .map(|(i, p)| (i, p.nome.as_str()))
            .collect();
        if !adatti.is_empty() {
            ui.add_space(tokens::SPACE_3);
            let _ = text::caption(ui, "Parti da:");
            let r = Select::new("carica_preset_cuffia", &adatti, None)
                .width(180.0)
                .show(ui, &theme);
            if let Some(p) = r.selected.and_then(|i| s.info.preset.get(i)) {
                s.eq.clone_from(&p.valori);
            }
        }
    });
    comando
}

fn nome_filtro(t: TipoFiltro) -> &'static str {
    match t {
        TipoFiltro::LowShelf => "Scaffale basso",
        TipoFiltro::LowPass => "Passa basso",
        TipoFiltro::Peaking => "Picco",
        TipoFiltro::HighPass => "Passa alto",
        TipoFiltro::HighShelf => "Scaffale alto",
        TipoFiltro::Notch => "Notch",
    }
}

fn parametrico(ui: &mut Ui, theme: &Theme, s: &mut StatoCuffia) -> Option<Comando> {
    let info = s.info.parametrico.clone()?;
    let filtri: Vec<(usize, &str)> = info
        .filtri
        .iter()
        .enumerate()
        .map(|(i, t)| (i, nome_filtro(*t)))
        .collect();
    let mut comando = None;
    let _ = text::hint(
        ui,
        &format!(
            "{} bande, {}-{} Hz. È una bozza: si invia col pulsante.",
            info.bande,
            hz(info.freq_min.into()),
            hz(info.freq_max.into())
        ),
    );
    ui.add_space(tokens::SPACE_2);
    for (i, banda) in s.parametrico.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.add_sized(
                [24.0, tokens::BUTTON_H],
                egui::Label::new(format!("{}", i + 1)),
            );
            let scelto = info.filtri.iter().position(|t| *t == banda.tipo);
            let id = format!("filtro_cuffia_{i}");
            let r = Select::new(&id, &filtri, scelto)
                .width(160.0)
                .show(ui, theme);
            if let Some(t) = r.selected.and_then(|n| info.filtri.get(n)) {
                banda.tipo = *t;
            }
            numero_decimale(
                ui,
                &mut banda.frequenza,
                info.freq_min,
                info.freq_max,
                0,
                "Hz",
                120.0,
            );
            numero_decimale(
                ui,
                &mut banda.guadagno,
                info.guadagno_min,
                info.guadagno_max,
                1,
                "dB",
                100.0,
            );
            numero_decimale(ui, &mut banda.q, info.q_min, info.q_max, 2, "Q", 90.0);
        });
    }
    ui.add_space(tokens::SPACE_2);
    if ui.add(Button::primary("Invia alla cuffia")).clicked() {
        comando = Some(Comando::EqualizzatoreParametrico(s.parametrico.clone()));
    }
    comando
}

fn numero_decimale(
    ui: &mut Ui,
    v: &mut f32,
    min: f32,
    max: f32,
    decimali: usize,
    unita: &str,
    larghezza: f32,
) {
    let mut x = f64::from(*v);
    let passo = if decimali == 0 { 5.0 } else { 0.1 };
    let intervallo = f64::from(min)..=f64::from(max);
    campo(ui, larghezza, |ui| {
        if input::decimal_input(ui, &mut x, intervallo, decimali, passo, unita, larghezza) {
            *v = x as f32;
        }
    });
}

fn pulsante_anc(ui: &mut Ui, s: &mut StatoCuffia) -> Option<Comando> {
    let mut comando = None;
    ui.horizontal(|ui| {
        for (nome, attivo) in ["Spenta", "ANC", "Ambiente"]
            .iter()
            .zip(s.pulsante_anc.iter_mut())
        {
            toggle::toggle(ui, attivo);
            let _ = text::caption(ui, nome);
            ui.add_space(tokens::SPACE_3);
        }
        let [spenta, anc, ambiente] = s.pulsante_anc;
        let invia = Button::secondary("Invia")
            .size(Size::Small)
            .enabled(spenta || anc || ambiente);
        if ui.add(invia).clicked() {
            comando = Some(Comando::AncModalitaPulsante {
                spenta,
                anc,
                ambiente,
            });
        }
    });
    comando
}
