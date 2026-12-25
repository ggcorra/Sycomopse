//! Logitech Centurion: G325, G522, G PRO X 3, G PRO X 2 e ASTRO A20 X.
//!
//! Gli indici delle funzioni si chiedono alla cuffia con Root.getFeature; qui
//! non c'è stato tra un'operazione e l'altra, quindi si richiedono ogni volta.

use super::*;
use crate::dispositivi::{Driver, Interfaccia};
use crate::hid::Hid;

const VID: u16 = 0x046d;
const ATTESA_MS: i32 = 5000;
const TENTATIVI: usize = 8;

const FN_BATTERIA: u16 = 0x0104;
const FN_SPEGNIMENTO: u16 = 0x0108;
const FN_EQ_PARAMETRICO: u16 = 0x020d;
const FN_LED_MUTO: u16 = 0x0601;
const FN_RIDUZIONE_RUMORE: u16 = 0x0602;
const FN_SIDETONE: u16 = 0x0604;
const FN_VOCE: u16 = 0x060b;
const FN_LIMITATORE: u16 = 0x060d;
const FN_GUADAGNO_MIC: u16 = 0x0611;
const FN_LUCI: u16 = 0x0621;
const FN_EQ_INTERNO: u16 = 0x0636;
const FN_BLUE_VOICE: u16 = 0x0900;
const FN_NOISE_GATE: u16 = 0x0902;

#[derive(Debug, PartialEq)]
enum Guasto {
    Spenta,
    /// La funzione non esiste su questa cuffia.
    Assente,
    Altro(Errore),
}

impl From<Errore> for Guasto {
    fn from(e: Errore) -> Self {
        Guasto::Altro(e)
    }
}

impl From<Guasto> for Errore {
    fn from(g: Guasto) -> Self {
        match g {
            Guasto::Spenta => Errore::Timeout,
            Guasto::Assente => Errore::NonSupportato,
            Guasto::Altro(e) => e,
        }
    }
}

type Risposta<T> = Result<T, Guasto>;

/// Una sequenza di richieste sulla stessa interfaccia aperta.
struct Sessione<'a> {
    hid: &'a mut dyn Hid,
    prefisso: &'static [u8],
    /// Rileva spegnimento della cuffia dietro il ricevitore.
    rileva: bool,
    ponte: Option<u8>,
}

impl<'a> Sessione<'a> {
    fn new(hid: &'a mut dyn Hid, prefisso: &'static [u8], rileva: bool) -> Self {
        Self {
            hid,
            prefisso,
            rileva,
            ponte: None,
        }
    }

    fn invia(&mut self, carico: &[u8], flag: u8) -> Risposta<()> {
        self.hid
            .scrivi(&trama(self.prefisso, carico, flag))
            .map_err(Guasto::Altro)
    }

    fn ricevi(&mut self) -> Risposta<Vec<u8>> {
        let mut buf = [0u8; 64];
        let n = self.hid.leggi(&mut buf, ATTESA_MS)?;
        Ok(estrai(self.prefisso, &buf[..n.min(64)])?)
    }

    /// Evento di collegamento del ricevitore: `Some(connessa)`.
    fn evento(&self, r: &[u8]) -> Option<bool> {
        let ponte = self.ponte.filter(|_| self.rileva)?;
        (r.len() >= 4 && r[0] == ponte && r[1] == 0x00).then(|| r[3] != 0)
    }

    /// Richiesta al ricevitore (senza ponte).
    fn diretta(
        &mut self,
        indice: u8,
        funzione: u8,
        dati: &[u8],
        esatta: bool,
    ) -> Risposta<Vec<u8>> {
        let sw = (funzione & 0xf0) | 0x01;
        let mut carico = vec![indice, sw];
        carico.extend_from_slice(dati);
        self.invia(&carico, 0)?;
        for _ in 0..TENTATIVI {
            let r = self.ricevi()?;
            if r.len() < 2 {
                continue;
            }
            match self.evento(&r) {
                Some(false) => return Err(Guasto::Spenta),
                Some(true) => continue,
                None => {}
            }
            if r[0] == indice && (!esatta || r[1] == sw) {
                return Ok(r[2..].to_vec());
            }
        }
        Err(Guasto::Altro(Errore::Timeout))
    }

    /// Richiesta alla cuffia attraverso il ponte del ricevitore.
    fn tramite_ponte(&mut self, sotto: u8, funzione: u8, dati: &[u8]) -> Risposta<Vec<u8>> {
        let ponte = self.ponte.ok_or(protocollo("ponte Centurion assente"))?;
        let mut messaggio = vec![0x00, sotto, (funzione & 0xf0) | 0x01];
        messaggio.extend_from_slice(dati);
        if messaggio.len() > 0x0fff {
            return Err(non_valido("messaggio Centurion troppo lungo").into());
        }
        let testa = [
            ponte,
            0x11,
            (messaggio.len() >> 8) as u8,
            messaggio.len() as u8,
        ];
        // Il primo frammento porta l'intestazione del ponte e fino a 56 byte.
        let taglio = messaggio.len().min(56);
        let (primo, resto) = messaggio.split_at(taglio);
        let mut frammenti = vec![[&testa[..], primo].concat()];
        frammenti.extend(resto.chunks(60).map(<[u8]>::to_vec));
        let totale = frammenti.len();
        for (i, f) in frammenti.iter().enumerate() {
            let altri = u8::from(i + 1 < totale);
            self.invia(f, ((i as u8) << 1) | altri)?;
        }

        let mut ricevuto = false;
        for _ in 0..TENTATIVI {
            let r = match self.ricevi() {
                Ok(r) => r,
                Err(Guasto::Altro(Errore::Timeout)) if ricevuto && self.rileva => {
                    return Err(self.verifica(Errore::Timeout.into()));
                }
                Err(e) => return Err(e),
            };
            if self.rileva && r.len() >= 4 && r[0] == 0xff && r[1] == ponte && r[2] == 0x11 {
                return Err(self.verifica(protocollo("il ponte ha rifiutato la richiesta").into()));
            }
            if r.len() < 2 || r[0] != ponte {
                continue;
            }
            match self.evento(&r) {
                Some(false) => return Err(Guasto::Spenta),
                Some(true) => continue,
                None => {}
            }
            if r[1] >> 4 != 1 {
                continue;
            }
            match r[1] & 0x0f {
                0x01 => ricevuto = true,
                0x00 => {
                    let nostra = r.len() >= 6
                        && r[4] == 0x00
                        && (r[5] == sotto || (r[5] == 0xff && r.get(6) == Some(&sotto)));
                    if !nostra {
                        continue;
                    }
                    if r.len() < 7 {
                        return Err(protocollo("risposta del ponte troppo corta").into());
                    }
                    if r[5] == 0xff {
                        return Err(protocollo("la cuffia ha rifiutato la richiesta").into());
                    }
                    return Ok(r[7..].to_vec());
                }
                _ => {}
            }
        }
        let scaduto = Guasto::Altro(Errore::Timeout);
        if ricevuto && self.rileva {
            return Err(self.verifica(scaduto));
        }
        Err(scaduto)
    }

    /// Dopo un errore chiede al ponte se la cuffia è collegata.
    fn verifica(&mut self, guasto: Guasto) -> Guasto {
        let Some(ponte) = self.ponte else {
            return guasto;
        };
        match self.diretta(ponte, 0x00, &[], true) {
            Ok(p) if p.len() >= 4 && p[2] == 0 && p[3] == 0 => Guasto::Spenta,
            Err(Guasto::Spenta) => Guasto::Spenta,
            _ => guasto,
        }
    }

    /// Cerca la funzione sulla cuffia e la chiama.
    fn funzione(&mut self, id: u16, funzione: u8, dati: &[u8]) -> Risposta<Vec<u8>> {
        if self.ponte.is_none() {
            let r = self.diretta(0x00, 0x00, &0x0003u16.to_be_bytes(), false)?;
            match r.first() {
                Some(&i) if i != 0 => self.ponte = Some(i),
                _ => return Err(protocollo("ponte Centurion non trovato").into()),
            }
        }
        let r = self.tramite_ponte(0x00, 0x00, &id.to_be_bytes())?;
        match r.first() {
            Some(&i) if i != 0 => self.tramite_ponte(i, funzione, dati),
            _ => Err(Guasto::Assente),
        }
    }
}

/// Trama di 64 byte: prefisso, lunghezza, flag, carico.
fn trama(prefisso: &[u8], carico: &[u8], flag: u8) -> Vec<u8> {
    let mut t = riempi(64, prefisso);
    let h = prefisso.len();
    t[h] = (carico.len() + 1) as u8;
    t[h + 1] = flag;
    for (dest, &b) in t[h + 2..].iter_mut().zip(carico) {
        *dest = b;
    }
    t
}

fn estrai(prefisso: &[u8], t: &[u8]) -> Esito<Vec<u8>> {
    let h = prefisso.len();
    if t.len() < h + 3 || !t.starts_with(prefisso) {
        return Err(protocollo("prefisso Centurion inatteso"));
    }
    let lunghezza = usize::from(t[h]);
    if lunghezza <= 1 || lunghezza + h + 1 > t.len() {
        return Err(protocollo("lunghezza Centurion non valida"));
    }
    Ok(t[h + 2..h + 1 + lunghezza].to_vec())
}

fn leggi_percentuale(p: &[u8]) -> Esito<Valore> {
    match p.first() {
        Some(&l) if l <= 100 => Ok(batteria(l, matches!(p.get(2), Some(1 | 2)))),
        _ => Err(protocollo("risposta batteria Centurion non valida")),
    }
}

/// Converte l'esito di una lettura della batteria, riconoscendo lo spegnimento.
fn esito_batteria(r: Risposta<Vec<u8>>) -> Esito<Valore> {
    match r {
        Ok(p) => leggi_percentuale(&p),
        Err(Guasto::Spenta) => Ok(non_disponibile()),
        Err(e) => Err(e.into()),
    }
}

fn primo_interruttore(p: &[u8]) -> Esito<u8> {
    match p.first() {
        Some(&v) if v <= 1 => Ok(v),
        _ => Err(protocollo("risposta on/off inattesa")),
    }
}

// --- Equalizzatore a 10 bande (G325, G522, G PRO X 3) ---

/// Frequenza in Hz, guadagno in dB, Q.
type Banda = (u16, f32, f32);
type Bande = [Banda; 10];

/// Q espresso in trentaduesimi, come sul filo.
const fn q(n: u16) -> f32 {
    n as f32 / 32.0
}
const QD: f32 = q(22);

const PIATTO: Bande = [
    (20, 0.0, QD),
    (50, 0.0, QD),
    (125, 0.0, QD),
    (250, 0.0, QD),
    (500, 0.0, QD),
    (1000, 0.0, QD),
    (2500, 0.0, QD),
    (5000, 0.0, QD),
    (10000, 0.0, QD),
    (20000, 0.0, QD),
];

const MEDIA: Bande = [
    (20, 4.0, QD),
    (50, 3.0, QD),
    (125, 2.0, QD),
    (250, -0.5, QD),
    (500, -0.5, QD),
    (1000, 1.0, QD),
    (2500, 2.0, QD),
    (5000, 1.5, QD),
    (10000, 0.5, QD),
    (20000, -0.5, QD),
];

const PRESET_G522: &[(&str, Bande)] = &[
    ("Default", PIATTO),
    (
        "Bass Boost",
        [
            (20, 3.0, QD),
            (50, 2.5, QD),
            (125, 1.75, QD),
            (250, 1.0, 1.0),
            (500, 0.0, QD),
            (1000, 0.0, QD),
            (2500, 0.0, QD),
            (5000, 0.0, QD),
            (10000, 0.0, QD),
            (20000, 0.0, QD),
        ],
    ),
    (
        "Gaming",
        [
            (20, 0.0, QD),
            (50, 0.0, QD),
            (250, 0.5, QD),
            (400, 0.5, QD),
            (800, 0.75, QD),
            (1500, 1.0, QD),
            (2500, 1.25, QD),
            (5000, 1.5, QD),
            (10000, 1.75, QD),
            (19000, 2.75, QD),
        ],
    ),
    (
        "Gaming - FPS",
        [
            (20, 0.0, QD),
            (50, 0.0, QD),
            (125, 0.0, QD),
            (400, -1.0, QD),
            (800, -1.0, QD),
            (1250, 3.75, 2.0),
            (2500, 4.5, 1.0),
            (5000, 1.75, QD),
            (10000, 1.5, QD),
            (19000, 1.5, QD),
        ],
    ),
    ("Media", MEDIA),
];

const PRESET_X3: &[(&str, Bande)] = &[
    ("Default", PIATTO),
    (
        "Bass Boost",
        [
            (20, 6.0, QD),
            (40, 2.5, QD),
            (80, 4.0, QD),
            (250, 0.0, QD),
            (500, 0.0, QD),
            (1000, 0.0, QD),
            (2500, 0.0, QD),
            (5000, 0.0, QD),
            (10000, 0.0, QD),
            (20000, 0.0, QD),
        ],
    ),
    (
        "Detailed",
        [
            (20, -6.0, q(3)),
            (50, -3.5, q(19)),
            (550, 5.0, q(64)),
            (750, -5.5, q(12)),
            (2450, 3.0, q(64)),
            (2500, 6.0, q(48)),
            (3100, -4.0, q(96)),
            (5000, -3.5, QD),
            (5850, -5.0, q(96)),
            (10000, 6.0, q(16)),
        ],
    ),
    ("Media", MEDIA),
    (
        "Neutral",
        [
            (20, -5.0, q(3)),
            (20, -5.0, q(3)),
            (38, 3.5, q(40)),
            (75, 3.0, q(32)),
            (180, -1.0, q(32)),
            (300, 1.0, q(32)),
            (700, -1.0, q(64)),
            (2400, -3.0, q(160)),
            (2475, 4.5, q(80)),
            (20000, 0.0, QD),
        ],
    ),
    (
        "Tournament",
        [
            (20, -6.0, q(3)),
            (20, -5.0, q(32)),
            (160, 3.0, q(64)),
            (250, -6.0, q(96)),
            (350, -6.0, q(64)),
            (1100, -6.0, q(32)),
            (2400, 2.0, q(96)),
            (3800, -6.0, q(80)),
            (4000, -6.0, q(128)),
            (5000, 5.0, q(160)),
        ],
    ),
];

/// `00 00 00` e poi 5 byte per banda: frequenza BE, Q×32, (dB×20+120) BE.
fn codifica_eq(bande: &Bande) -> Vec<u8> {
    let mut p = vec![0, 0, 0];
    for &(freq, guadagno, fattore) in bande {
        let q_grezzo = ((fattore * 32.0).round() as i32).clamp(1, 255);
        let g = ((guadagno / 0.05).round() as i32 + 120).clamp(0, 240);
        p.extend_from_slice(&freq.to_be_bytes());
        p.push(q_grezzo as u8);
        p.extend_from_slice(&(g as u16).to_be_bytes());
    }
    p
}

fn controlla_banda(&(_, guadagno, fattore): &Banda) -> Esito<()> {
    if !(-6.0..=6.0).contains(&guadagno) {
        return Err(non_valido("guadagno tra -6 e +6 dB"));
    }
    // Q controllato dopo l'arrotondamento a 1/32.
    if !fattore.is_finite() || !(1.0..=255.0).contains(&(fattore * 32.0).round()) {
        return Err(non_valido("Q tra 0.031 e 7.969"));
    }
    Ok(())
}

// --- Cuffie G325, G522, G PRO X 3 ---

#[derive(Clone, Copy, PartialEq)]
enum Modello {
    G325,
    G522,
    X3,
}

const PREFISSO: &[u8] = &[0x50, 0x23];

struct Cuffia(Modello);

impl Cuffia {
    fn preset_noti(&self) -> &'static [(&'static str, Bande)] {
        match self.0 {
            // I preset di G HUB per il G325 non sono noti.
            Modello::G325 => &[],
            Modello::G522 => PRESET_G522,
            Modello::X3 => PRESET_X3,
        }
    }

    fn filtro_rumore(&self, s: &mut Sessione, livello: u8) -> Esito<()> {
        massimo(livello, 1)?;
        if self.0 == Modello::G325 {
            s.funzione(FN_RIDUZIONE_RUMORE, 0x10, &[livello])?;
            return Ok(());
        }
        if livello == 1 {
            // Il gate è accettato solo con Blue VO!CE acceso.
            s.funzione(FN_BLUE_VOICE, 0x10, &[1])?;
        } else if primo_interruttore(&s.funzione(FN_NOISE_GATE, 0x10, &[])?)? == 0 {
            return Ok(());
        }
        s.funzione(FN_NOISE_GATE, 0x00, &[livello])?;
        Ok(())
    }
}

impl Driver for Cuffia {
    fn nome(&self) -> &'static str {
        match self.0 {
            Modello::G325 => "Logitech G325 LIGHTSPEED",
            Modello::G522 => "Logitech G522 LIGHTSPEED",
            Modello::X3 => "Logitech G PRO X 3 LIGHTSPEED",
        }
    }
    fn vendor_id(&self) -> u16 {
        VID
    }
    fn product_ids(&self) -> &'static [u16] {
        match self.0 {
            Modello::G325 => &[0x0b21],
            Modello::G522 => &[0x0b18],
            Modello::X3 => &[0x0b45],
        }
    }
    fn capacita(&self) -> &'static [Capacita] {
        use Capacita::*;
        match self.0 {
            Modello::G325 => &[
                Sidetone,
                Batteria,
                TempoInattivita,
                MessaggiVocali,
                Equalizzatore,
                EqualizzatoreParametrico,
                LuminositaLedMuto,
                LimitatoreVolume,
                FiltroRumore,
            ],
            Modello::G522 => &[
                Sidetone,
                Batteria,
                Luci,
                TempoInattivita,
                MessaggiVocali,
                PresetEqualizzatore,
                Equalizzatore,
                EqualizzatoreParametrico,
                LuminositaLedMuto,
            ],
            Modello::X3 => &[
                Batteria,
                TempoInattivita,
                Sidetone,
                MessaggiVocali,
                PresetEqualizzatore,
                Equalizzatore,
                EqualizzatoreParametrico,
                VolumeMicrofono,
                FiltroRumore,
            ],
        }
    }
    fn leggibili(&self) -> &'static [Capacita] {
        use Capacita::*;
        match self.0 {
            Modello::G522 => &[Sidetone],
            _ => &[Sidetone, FiltroRumore],
        }
    }
    fn interfaccia(&self, _capacita: Capacita) -> Interfaccia {
        itf(0xffa0, 0x1, 3)
    }
    fn info_equalizzatore(&self) -> Option<InfoEqualizzatore> {
        Some(InfoEqualizzatore {
            bande: 10,
            base: 0.0,
            passo: 0.05,
            min: -6.0,
            max: 6.0,
        })
    }
    fn info_parametrico(&self) -> Option<InfoParametrico> {
        Some(InfoParametrico {
            bande: 10,
            guadagno_base: 0.0,
            guadagno_passo: 0.05,
            guadagno_min: -6.0,
            guadagno_max: 6.0,
            q_min: 1.0 / 32.0,
            q_max: 255.0 / 32.0,
            freq_min: 20.0,
            freq_max: 20000.0,
            filtri: vec![TipoFiltro::Peaking],
        })
    }
    fn preset(&self) -> Vec<Preset> {
        self.preset_noti()
            .iter()
            .map(|(nome, bande)| Preset {
                nome: (*nome).into(),
                valori: bande.iter().map(|b| b.1).collect(),
            })
            .collect()
    }
    fn numero_preset(&self) -> u8 {
        self.preset_noti().len() as u8
    }
    fn leggi(&self, hid: &mut dyn Hid, capacita: Capacita) -> Esito<Valore> {
        let mut s = Sessione::new(hid, PREFISSO, true);
        match capacita {
            Capacita::Batteria => esito_batteria(s.funzione(FN_BATTERIA, 0x00, &[])),
            Capacita::Sidetone => {
                let p = s.funzione(FN_SIDETONE, 0x00, &[])?;
                match p.get(3) {
                    Some(&l) if l <= 9 => Ok(Valore::Numero(mappa(l.into(), 0, 9, 0, 128))),
                    _ => Err(protocollo("risposta sidetone inattesa")),
                }
            }
            Capacita::FiltroRumore if self.0 != Modello::G522 => {
                let p = if self.0 == Modello::G325 {
                    s.funzione(FN_RIDUZIONE_RUMORE, 0x00, &[])?
                } else {
                    s.funzione(FN_NOISE_GATE, 0x10, &[])?
                };
                Ok(Valore::Numero(primo_interruttore(&p)?.into()))
            }
            _ => Err(Errore::NonSupportato),
        }
    }
    fn scrivi(&self, hid: &mut dyn Hid, comando: &Comando) -> Esito<()> {
        if !self.capacita().contains(&comando.capacita()) {
            return Err(Errore::NonSupportato);
        }
        let mut s = Sessione::new(hid, PREFISSO, true);
        match comando {
            &Comando::Sidetone(l) => {
                let v = mappa(entro_128(l)?.into(), 0, 128, 0, 9) as u8;
                // Il G325 accetta solo il microfono 0.
                let mic = u8::from(self.0 != Modello::G325);
                s.funzione(FN_SIDETONE, 0x10, &[mic, 0xff, v])?;
            }
            &Comando::TempoInattivita(minuti) => {
                if self.0 == Modello::G325 {
                    s.funzione(FN_SPEGNIMENTO, 0x10, &[minuti])?;
                } else {
                    // Vanno riscritti anche i due timer delle luci.
                    let c = s.funzione(FN_SPEGNIMENTO, 0x00, &[])?;
                    if c.len() < 3 {
                        return Err(protocollo("risposta spegnimento inattesa"));
                    }
                    s.funzione(FN_SPEGNIMENTO, 0x10, &[minuti, c[1], c[2]])?;
                }
            }
            &Comando::MessaggiVocali(attivi) => {
                s.funzione(FN_VOCE, 0x50, &[0x00, attivi.into()])?;
            }
            &Comando::LuminositaLedMuto(v) => {
                s.funzione(FN_LED_MUTO, 0x20, &[u8::from(v != 0)])?;
            }
            &Comando::LimitatoreVolume(attivo) => {
                s.funzione(FN_LIMITATORE, 0x10, &[attivo.into()])?;
            }
            &Comando::FiltroRumore(l) => self.filtro_rumore(&mut s, l)?,
            &Comando::Luci(accese) => {
                // Acceso: effetto predefinito di G HUB; spento: nero fisso.
                let p: [u8; 10] = if accese {
                    [0x00, 0x00, 0x04, 0x00, 0xb8, 0xfc, 0xff, 0x00, 0xab, 0x64]
                } else {
                    [0; 10]
                };
                s.funzione(FN_LUCI, 0x30, &p)?;
            }
            Comando::VolumeMicrofono(v) => {
                // Guadagno in ingresso da -12 a +15 dB, byte con segno.
                let db = -12 + (i32::from(entro_128(*v)?) * 27 + 64) / 128;
                s.funzione(FN_GUADAGNO_MIC, 0x20, &[db as u8])?;
            }
            &Comando::PresetEqualizzatore(p) => {
                let (_, bande) = self
                    .preset_noti()
                    .get(usize::from(p))
                    .ok_or_else(|| non_valido("preset inesistente"))?;
                s.funzione(FN_EQ_PARAMETRICO, 0x20, &codifica_eq(bande))?;
            }
            Comando::Equalizzatore(guadagni) => {
                if guadagni.len() != 10 {
                    return Err(non_valido("servono 10 guadagni"));
                }
                let mut bande = PIATTO;
                for (b, &g) in bande.iter_mut().zip(guadagni) {
                    b.1 = g;
                    controlla_banda(b)?;
                }
                s.funzione(FN_EQ_PARAMETRICO, 0x20, &codifica_eq(&bande))?;
            }
            Comando::EqualizzatoreParametrico(richieste) => {
                if richieste.len() > 10 {
                    return Err(non_valido("al massimo 10 bande"));
                }
                // Le bande non indicate restano quelle del preset piatto.
                let mut bande = PIATTO;
                for (b, r) in bande.iter_mut().zip(richieste) {
                    if r.tipo != TipoFiltro::Peaking {
                        return Err(non_valido("solo filtri peaking"));
                    }
                    if !(20.0..=20000.0).contains(&r.frequenza) {
                        return Err(non_valido("frequenza tra 20 e 20000 Hz"));
                    }
                    *b = (r.frequenza.round() as u16, r.guadagno, r.q);
                    controlla_banda(b)?;
                }
                s.funzione(FN_EQ_PARAMETRICO, 0x20, &codifica_eq(&bande))?;
            }
            _ => return Err(Errore::NonSupportato),
        }
        Ok(())
    }
}

// --- G PRO X 2 LIGHTSPEED ---

/// Guadagni dei preset sulle bande 80, 240, 750, 2200 e 6600 Hz.
const PRESET_X2: [(&str, &[f32]); 5] = [
    ("Flat", &[0.0, 0.0, 0.0, 0.0, 0.0]),
    ("Bass Boost", &[4.0, 2.0, 0.0, 0.0, 0.0]),
    ("Team Chat", &[-1.0, 2.0, 1.0, 3.0, 3.0]),
    ("Shooter", &[-1.0, -1.0, 4.0, 3.0, 2.0]),
    ("MOBA", &[0.0, 1.0, 1.0, 2.0, 4.0]),
];

/// Banda dell'equalizzatore interno: frequenza, guadagno in dB, Q.
type BandaInterna = (u16, i8, u8);

/// Biquad peaking: b0, b1, b2, a1, a2 (già divisi per a0).
fn biquad(freq: f64, guadagno: f64, fattore: f64, campionamento: f64) -> [f64; 5] {
    let a = 10f64.powf(guadagno / 40.0);
    let w0 = 2.0 * std::f64::consts::PI * freq / campionamento;
    let alfa = w0.sin() / (2.0 * fattore);
    let a0 = 1.0 + alfa / a;
    let c = -2.0 * w0.cos() / a0;
    [
        (1.0 + alfa * a) / a0,
        c,
        (1.0 - alfa * a) / a0,
        c,
        (1.0 - alfa / a) / a0,
    ]
}

/// Virgola fissa a 32 bit con il byte basso azzerato, in due parole.
fn quantizza(coefficienti: &[f64; 5]) -> Vec<u16> {
    const SCALE: [f64; 5] = [
        2147483648.0,
        1073741824.0,
        2147483648.0,
        1073741824.0,
        2147483648.0,
    ];
    coefficienti
        .iter()
        .zip(SCALE)
        .flat_map(|(c, s)| {
            let v = ((c * s).round() as i64).clamp(-(1 << 31), (1 << 31) - 1) & !0xff;
            [(v >> 16) as u16, v as u16]
        })
        .collect()
}

fn sezione(bande: &[BandaInterna], campionamento: f64, tipo: u8) -> Vec<u8> {
    let grezzi: Vec<[f64; 5]> = bande
        .iter()
        .map(|&(f, g, fattore)| {
            biquad(
                f.into(),
                g.into(),
                f64::from(fattore).max(0.1),
                campionamento,
            )
        })
        .collect();
    let massimo_b0 = grezzi.iter().map(|c| c[0].abs()).fold(1.0, f64::max);
    let riscalatura = massimo_b0 * 1.19;

    let mut parole = vec![bande.len() as u16];
    for c in &grezzi {
        parole.extend(quantizza(&[
            c[0] / riscalatura,
            c[1] / riscalatura,
            c[2] / riscalatura,
            c[3],
            c[4],
        ]));
    }
    let r =
        ((riscalatura * 67108864.0).round() as i64).clamp(-(1 << 31), (1 << 31) - 1) & 0xffff_ff00;
    parole.extend([(r >> 16) as u16, r as u16]);

    let conteggio = (bande.len() * 10 + 3) as u16;
    let mut s = vec![tipo, 0x00];
    s.extend(conteggio.to_le_bytes());
    s.extend(parole.iter().flat_map(|p| p.to_le_bytes()));
    s
}

fn carico_eq_interno(slot: u8, bande: &[BandaInterna]) -> Vec<u8> {
    let mut p = vec![slot, bande.len() as u8];
    for &(f, g, fattore) in bande {
        p.extend(f.to_be_bytes());
        p.extend([g as u8, fattore]);
    }
    p.extend([0x05, 0x5a, 0xe3, 0x00]);
    p.extend([0x03, 0x0e, 0x00, 0x02, 0x00, 0x00, 0x00]);
    p.extend(sezione(bande, 48000.0, 0x01));
    p.extend(sezione(bande, 16000.0, 0x02));
    p
}

/// Richiesta batteria del vecchio protocollo a pacchetti `0x51`.
fn batteria_precedente(hid: &mut dyn Hid) -> Esito<Valore> {
    hid.scrivi(&riempi(
        64,
        &[0x51, 0x08, 0x00, 0x03, 0x1a, 0x00, 0x03, 0x00, 0x04, 0x0a],
    ))?;
    for _ in 0..4 {
        let mut r = [0u8; 64];
        hid.leggi(&mut r, ATTESA_MS)?;
        if r[0] != 0x51 {
            continue;
        }
        match r[1] {
            0x05 if r[6] == 0x00 => return Ok(non_disponibile()),
            0x0b if r[8] == 0x04 => {
                if r[10] > 100 {
                    return Err(protocollo("batteria oltre il 100%"));
                }
                return Ok(batteria(r[10], r[12] == 0x02));
            }
            _ => {}
        }
    }
    Err(protocollo("risposta batteria non ricevuta"))
}

struct ProX2;

impl ProX2 {
    fn equalizza(&self, s: &mut Sessione, guadagni: &[f32]) -> Esito<()> {
        if s.funzione(FN_EQ_INTERNO, 0x00, &[])?.len() < 5 {
            return Err(protocollo("descrizione equalizzatore troppo corta"));
        }
        let p = s.funzione(FN_EQ_INTERNO, 0x10, &[0x00])?;
        if p.len() < 2 {
            return Err(protocollo("parametri equalizzatore troppo corti"));
        }
        let bande: Vec<BandaInterna> = p[2..]
            .chunks_exact(4)
            .take(p[1].into())
            .map(|c| (u16::from_be_bytes([c[0], c[1]]), c[2] as i8, c[3]))
            .collect();
        if bande.is_empty() {
            return Err(protocollo("nessuna banda di equalizzazione"));
        }
        if guadagni.len() != bande.len() {
            return Err(non_valido("serve un guadagno per banda"));
        }
        let mut nuove = Vec::new();
        for (&(f, _, fattore), &g) in bande.iter().zip(guadagni) {
            if !(-12.0..=12.0).contains(&g) {
                return Err(non_valido("guadagno tra -12 e +12 dB"));
            }
            nuove.push((f, g as i8, fattore));
        }
        s.funzione(FN_EQ_INTERNO, 0x20, &carico_eq_interno(0, &nuove))?;
        Ok(())
    }
}

impl Driver for ProX2 {
    fn nome(&self) -> &'static str {
        "Logitech G PRO X 2 LIGHTSPEED"
    }
    fn vendor_id(&self) -> u16 {
        VID
    }
    fn product_ids(&self) -> &'static [u16] {
        &[0x0af7]
    }
    fn capacita(&self) -> &'static [Capacita] {
        use Capacita::*;
        &[
            Sidetone,
            Batteria,
            TempoInattivita,
            PresetEqualizzatore,
            Equalizzatore,
        ]
    }
    fn interfaccia(&self, _capacita: Capacita) -> Interfaccia {
        itf(0xffa0, 0x1, 3)
    }
    fn info_equalizzatore(&self) -> Option<InfoEqualizzatore> {
        // Valori fissi di HeadsetControl; il numero di bande è confermato
        // dalla cuffia al momento della scrittura.
        Some(InfoEqualizzatore {
            bande: 5,
            base: 0.0,
            passo: 1.0,
            min: -12.0,
            max: 12.0,
        })
    }
    fn preset(&self) -> Vec<Preset> {
        lista_preset(&PRESET_X2)
    }
    fn numero_preset(&self) -> u8 {
        PRESET_X2.len() as u8
    }
    fn leggi(&self, hid: &mut dyn Hid, capacita: Capacita) -> Esito<Valore> {
        if capacita != Capacita::Batteria {
            return Err(Errore::NonSupportato);
        }
        let r = Sessione::new(&mut *hid, &[0x51], true).funzione(FN_BATTERIA, 0x00, &[]);
        match r {
            Err(Guasto::Assente) => batteria_precedente(hid),
            r => esito_batteria(r),
        }
    }
    fn scrivi(&self, hid: &mut dyn Hid, comando: &Comando) -> Esito<()> {
        let mut s = Sessione::new(hid, &[0x51], true);
        match comando {
            &Comando::Sidetone(l) => {
                let v = mappa(entro_128(l)?.into(), 0, 128, 0, 100) as u8;
                // La lunghezza dello stato distingue le due versioni.
                let stato = s.funzione(FN_SIDETONE, 0x00, &[])?;
                let dati: &[u8] = if stato.len() >= 4 {
                    &[0x01, 0xff, v]
                } else {
                    &[0x01, v]
                };
                s.funzione(FN_SIDETONE, 0x10, dati)?;
                Ok(())
            }
            &Comando::TempoInattivita(minuti) => {
                s.funzione(FN_SPEGNIMENTO, 0x10, &[minuti])?;
                Ok(())
            }
            &Comando::PresetEqualizzatore(p) => {
                let (_, guadagni) = PRESET_X2
                    .get(usize::from(p))
                    .ok_or_else(|| non_valido("preset 0-4"))?;
                self.equalizza(&mut s, guadagni)
            }
            Comando::Equalizzatore(guadagni) => self.equalizza(&mut s, guadagni),
            _ => Err(Errore::NonSupportato),
        }
    }
}

// --- ASTRO A20 X ---

struct A20X {
    cavo: bool,
}

impl Driver for A20X {
    fn nome(&self) -> &'static str {
        if self.cavo {
            "Logitech ASTRO A20 X (USB)"
        } else {
            "Logitech ASTRO A20 X"
        }
    }
    fn vendor_id(&self) -> u16 {
        VID
    }
    fn product_ids(&self) -> &'static [u16] {
        if self.cavo {
            &[0x0b2e]
        } else {
            &[0x0b35]
        }
    }
    fn capacita(&self) -> &'static [Capacita] {
        &[Capacita::Batteria]
    }
    fn interfaccia(&self, _capacita: Capacita) -> Interfaccia {
        itf(0xffa0, 0x1, if self.cavo { 3 } else { 5 })
    }
    fn leggi(&self, hid: &mut dyn Hid, capacita: Capacita) -> Esito<Valore> {
        if capacita != Capacita::Batteria {
            return Err(Errore::NonSupportato);
        }
        let mut s = Sessione::new(hid, PREFISSO, !self.cavo);
        if !self.cavo {
            return esito_batteria(s.funzione(FN_BATTERIA, 0x00, &[]));
        }
        // Via cavo non c'è il ponte: la funzione risponde direttamente.
        let r = s.diretta(0x00, 0x00, &FN_BATTERIA.to_be_bytes(), true)?;
        match r.first() {
            Some(&i) if i != 0 => esito_batteria(s.diretta(i, 0x00, &[], true)),
            _ => Err(Errore::NonSupportato),
        }
    }
}

pub fn driver() -> Vec<Box<dyn Driver>> {
    vec![
        Box::new(Cuffia(Modello::G325)),
        Box::new(Cuffia(Modello::G522)),
        Box::new(Cuffia(Modello::X3)),
        Box::new(ProX2),
        Box::new(A20X { cavo: false }),
        Box::new(A20X { cavo: true }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hid::HidFinto;

    fn accoda(hid: &mut HidFinto, carico: &[u8]) {
        hid.risposte.push_back(trama(PREFISSO, carico, 0));
    }

    /// Conferma del ponte seguita dalla risposta della cuffia.
    fn accoda_ponte(hid: &mut HidFinto, sotto: u8, dati: &[u8]) {
        let mut carico = vec![3, 0x10, 0, (dati.len() + 3) as u8, 0, sotto, 0x01];
        carico.extend_from_slice(dati);
        accoda(hid, &[3, 0x11]);
        accoda(hid, &carico);
    }

    /// Ricerca: ponte all'indice 3, funzione all'indice dato.
    fn cerca(indice: u8) -> HidFinto {
        let mut hid = HidFinto::default();
        accoda(&mut hid, &[0, 1, 3, 0, 1]);
        accoda_ponte(&mut hid, 0, &[indice, 0, 3]);
        hid
    }

    fn inizio(atteso: &[u8]) -> Vec<u8> {
        riempi(64, atteso)
    }

    #[test]
    fn luci_e_sidetone_g522() {
        let d = Cuffia(Modello::G522);
        let mut hid = cerca(0x12);
        accoda_ponte(&mut hid, 0x12, &[]);
        d.scrivi(&mut hid, &Comando::Luci(true)).unwrap();
        assert_eq!(
            hid.scritti[2],
            inizio(&[
                0x50, 0x23, 0x12, 0, 3, 0x11, 0, 0x0d, 0, 0x12, 0x31, 0, 0, 4, 0, 0xb8, 0xfc, 0xff,
                0, 0xab, 0x64
            ])
        );

        let mut hid = cerca(0x0d);
        accoda_ponte(&mut hid, 0x0d, &[1, 1, 0x39, 4]);
        assert_eq!(
            d.leggi(&mut hid, Capacita::Sidetone),
            Ok(Valore::Numero(56))
        );
    }

    #[test]
    fn batteria_centurion() {
        let d = Cuffia(Modello::G522);
        for (p, atteso) in [
            ([87, 0, 0], batteria(87, false)),
            ([87, 0, 2], batteria(87, true)),
            ([87, 0, 1], batteria(87, true)),
        ] {
            let mut hid = cerca(2);
            accoda_ponte(&mut hid, 2, &p);
            assert_eq!(d.leggi(&mut hid, Capacita::Batteria), Ok(atteso));
        }
        // Il ricevitore segnala la cuffia scollegata.
        let mut hid = HidFinto::default();
        accoda(&mut hid, &[0, 1, 3, 0, 1]);
        accoda(&mut hid, &[3, 0, 0, 0]);
        assert_eq!(d.leggi(&mut hid, Capacita::Batteria), Ok(non_disponibile()));
    }

    #[test]
    fn gate_x3_accende_blue_voice() {
        let mut hid = cerca(0x06);
        accoda_ponte(&mut hid, 0x06, &[]);
        accoda_ponte(&mut hid, 0, &[0x0b, 0, 1]);
        accoda_ponte(&mut hid, 0x0b, &[]);
        Cuffia(Modello::X3)
            .scrivi(&mut hid, &Comando::FiltroRumore(1))
            .unwrap();
        assert_eq!(hid.scritti.len(), 5);
        assert_eq!(
            hid.scritti[2],
            inizio(&[0x50, 0x23, 9, 0, 3, 0x11, 0, 4, 0, 0x06, 0x11, 0x01])
        );
    }

    #[test]
    fn guadagno_microfono_x3() {
        for (v, byte) in [(0, 0xf4), (57, 0), (64, 2), (128, 0x0f)] {
            let mut hid = cerca(7);
            accoda_ponte(&mut hid, 7, &[]);
            Cuffia(Modello::X3)
                .scrivi(&mut hid, &Comando::VolumeMicrofono(v))
                .unwrap();
            assert_eq!(hid.scritti[2][11], byte);
        }
    }

    fn esadecimale(s: &str) -> Vec<u8> {
        s.split(' ')
            .map(|b| u8::from_str_radix(b, 16).unwrap())
            .collect()
    }

    /// Catture di G HUB riportate nei test di HeadsetControl.
    #[test]
    fn preset_come_g_hub() {
        let casi = [
            (PRESET_G522, [
                "00 00 00 00 14 16 00 78 00 32 16 00 78 00 7d 16 00 78 00 fa 16 00 78 01 f4 16 00 78 03 e8 16 00 78 09 c4 16 00 78 13 88 16 00 78 27 10 16 00 78 4e 20 16 00 78",
                "00 00 00 00 14 16 00 b4 00 32 16 00 aa 00 7d 16 00 9b 00 fa 20 00 8c 01 f4 16 00 78 03 e8 16 00 78 09 c4 16 00 78 13 88 16 00 78 27 10 16 00 78 4e 20 16 00 78",
                "00 00 00 00 14 16 00 78 00 32 16 00 78 00 fa 16 00 82 01 90 16 00 82 03 20 16 00 87 05 dc 16 00 8c 09 c4 16 00 91 13 88 16 00 96 27 10 16 00 9b 4a 38 16 00 af",
                "00 00 00 00 14 16 00 78 00 32 16 00 78 00 7d 16 00 78 01 90 16 00 64 03 20 16 00 64 04 e2 40 00 c3 09 c4 20 00 d2 13 88 16 00 9b 27 10 16 00 96 4a 38 16 00 96",
                "00 00 00 00 14 16 00 c8 00 32 16 00 b4 00 7d 16 00 a0 00 fa 16 00 6e 01 f4 16 00 6e 03 e8 16 00 8c 09 c4 16 00 a0 13 88 16 00 96 27 10 16 00 82 4e 20 16 00 6e",
            ].as_slice()),
            (PRESET_X3, [
                "00 00 00 00 14 16 00 78 00 32 16 00 78 00 7d 16 00 78 00 fa 16 00 78 01 f4 16 00 78 03 e8 16 00 78 09 c4 16 00 78 13 88 16 00 78 27 10 16 00 78 4e 20 16 00 78",
                "00 00 00 00 14 16 00 f0 00 28 16 00 aa 00 50 16 00 c8 00 fa 16 00 78 01 f4 16 00 78 03 e8 16 00 78 09 c4 16 00 78 13 88 16 00 78 27 10 16 00 78 4e 20 16 00 78",
                "00 00 00 00 14 03 00 00 00 32 13 00 32 02 26 40 00 dc 02 ee 0c 00 0a 09 92 40 00 b4 09 c4 30 00 f0 0c 1c 60 00 28 13 88 16 00 32 16 da 60 00 14 27 10 10 00 f0",
                "00 00 00 00 14 16 00 c8 00 32 16 00 b4 00 7d 16 00 a0 00 fa 16 00 6e 01 f4 16 00 6e 03 e8 16 00 8c 09 c4 16 00 a0 13 88 16 00 96 27 10 16 00 82 4e 20 16 00 6e",
                "00 00 00 00 14 03 00 14 00 14 03 00 14 00 26 28 00 be 00 4b 20 00 b4 00 b4 20 00 64 01 2c 20 00 8c 02 bc 40 00 64 09 60 a0 00 3c 09 ab 50 00 d2 4e 20 16 00 78",
                "00 00 00 00 14 03 00 00 00 14 20 00 14 00 a0 40 00 b4 00 fa 60 00 00 01 5e 40 00 00 04 4c 20 00 00 09 60 60 00 a0 0e d8 50 00 00 0f a0 80 00 00 13 88 a0 00 dc",
            ].as_slice()),
        ];
        for (preset, catture) in casi {
            assert_eq!(preset.len(), catture.len());
            for ((nome, bande), cattura) in preset.iter().zip(catture) {
                assert_eq!(codifica_eq(bande), esadecimale(cattura), "{nome}");
            }
        }
    }

    #[test]
    fn eq_interno_x2() {
        let parole = quantizza(&[0.0, -100.0 / 1073741824.0, 0.0, 0.0, 0.0]);
        assert_eq!((parole.len(), parole[2], parole[3]), (10, 0xffff, 0xff00));

        let bande = [
            (80, 4, 1),
            (240, 2, 1),
            (750, 0, 1),
            (2200, 0, 1),
            (6600, 0, 1),
        ];
        let p = carico_eq_interno(0, &bande);
        assert_eq!(p[..6], [0, 5, 0, 80, 4, 1]);
        // Testata 22 byte, poi 11 di coda e due sezioni da 4 + 53×2 byte.
        assert_eq!(p.len(), 22 + 11 + 2 * (4 + 53 * 2));
    }

    #[test]
    fn x2_batteria_precedente() {
        let mut hid = cerca(0);
        let mut r = [0u8; 64];
        r[..2].copy_from_slice(&[0x51, 0x0b]);
        r[8] = 4;
        r[10] = 94;
        r[12] = 2;
        // Stesse risposte di ricerca, ma con prefisso 0x51.
        hid.risposte = [
            trama(&[0x51], &[0, 1, 3, 0, 1], 0),
            trama(&[0x51], &[3, 0x11], 0),
            trama(&[0x51], &[3, 0x10, 0, 4, 0, 0, 1, 0], 0),
            r.to_vec(),
        ]
        .into();
        assert_eq!(
            ProX2.leggi(&mut hid, Capacita::Batteria),
            Ok(batteria(94, true))
        );
        assert_eq!(hid.scritti[2][..5], [0x51, 0x08, 0x00, 0x03, 0x1a]);
    }

    #[test]
    fn a20x_via_cavo() {
        let mut hid = HidFinto::default();
        accoda(&mut hid, &[0, 1, 2, 0, 0]);
        accoda(&mut hid, &[2, 1, 55, 0, 0]);
        assert_eq!(
            A20X { cavo: true }.leggi(&mut hid, Capacita::Batteria),
            Ok(batteria(55, false))
        );
        assert_eq!(hid.scritti[0], inizio(&[0x50, 0x23, 5, 0, 0, 1, 1, 4]));
    }
}
