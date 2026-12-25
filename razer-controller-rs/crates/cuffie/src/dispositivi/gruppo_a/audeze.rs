//! Audeze Maxwell e Maxwell 2.
//!
//! I messaggi `05 <tipo> <lunghezza> <corpo>` sono spezzati in report da 62
//! byte; le risposte si leggono come input report 0x07.

use super::audeze_eq as eq;
use super::*;
use std::time::{Duration, Instant};
use Capacita::*;

pub fn driver() -> Vec<Box<dyn Driver>> {
    vec![Box::new(Maxwell { due: false }), Box::new(Maxwell { due: true })]
}

struct Maxwell {
    due: bool,
}

const RICHIESTA: u8 = 0x5a;
const RISPOSTA: u8 = 0x5b;
const RISULTATO: u8 = 0x5d;

const SCRIVI_CHIAVE: [u8; 2] = [0x00, 0x09];
const LEGGI_CHIAVE: [u8; 2] = [0x01, 0x09];
const SCRIVI_PARAMETRO: [u8; 2] = [0x82, 0x2c];
const LEGGI_PARAMETRO: [u8; 2] = [0x83, 0x2c];
const BATTERIA: [u8; 2] = [0xd6, 0x0c];
const APPLICA_EQ: [u8; 2] = [0x03, 0x0e];
const PREPARA_MEMORIA: [u8; 2] = [0x03, 0x0a];
const LEGGI_MEMORIA: [u8; 2] = [0x0c, 0x0a];
const SCRIVI_MEMORIA: [u8; 2] = [0x0d, 0x0a];

const K_PRESET: u8 = 0x00;
const K_VOCE: u8 = 0x20;
const K_MUTO: u8 = 0x22;
const K_FILTRO: u8 = 0x24;
const K_LIMITATORE: u8 = 0x28;
const K_SIDETONE: u8 = 0x2c;
const K_SIDETONE_MAX: u8 = 0x2d;
const P_SPEGNIMENTO: u8 = 0x01;
const P_SIDETONE: u8 = 0x07;
const P_CHATMIX: u8 = 0x0b;

/// Tempi di una richiesta.
#[derive(Clone, Copy)]
struct Opzioni {
    tentativi: u32,
    attesa: u64,
    intervallo: u64,
}

const LETTURA: Opzioni = Opzioni { tentativi: 3, attesa: 1250, intervallo: 0 };
const SCRITTURA: Opzioni = Opzioni { tentativi: 1, attesa: 1250, intervallo: 0 };
const EQ: Opzioni = Opzioni { tentativi: 1, attesa: 1500, intervallo: 20 };

fn e_messaggio(m: &[u8], tipo: u8, comando: [u8; 2]) -> bool {
    m.len() >= 6 && m[1] == tipo && m[4..6] == comando
}

fn ha_id(m: &[u8], posizione: usize, id: u16) -> bool {
    m.len() >= posizione + 2 && m[posizione..posizione + 2] == id.to_le_bytes()
}

/// Estrae il prossimo messaggio completo dal flusso dei frammenti.
fn estrai(flusso: &mut Vec<u8>) -> Option<Vec<u8>> {
    while !flusso.is_empty() {
        if flusso[0] != 0x05 {
            flusso.remove(0);
            continue;
        }
        if flusso.len() < 4 {
            break;
        }
        let n = 4 + usize::from(u16::from_le_bytes([flusso[2], flusso[3]]));
        if n > 1024 {
            flusso.remove(0);
            continue;
        }
        if flusso.len() < n {
            break;
        }
        return Some(flusso.drain(..n).collect());
    }
    None
}

fn attendi_messaggio(hid: &mut dyn Hid, accetta: &dyn Fn(&[u8]) -> bool, attesa: u64) -> Esito<Vec<u8>> {
    let scadenza = Instant::now() + Duration::from_millis(attesa);
    let mut flusso = Vec::new();
    loop {
        while let Some(m) = estrai(&mut flusso) {
            if accetta(&m) {
                return Ok(m);
            }
        }
        if Instant::now() >= scadenza {
            return Err(Errore::Timeout);
        }
        hid.attendi(50);
        let mut r = [0u8; 62];
        r[0] = 0x07;
        let letti = hid.leggi_input(&mut r)?.min(r.len());
        if letti >= 3 {
            let n = usize::from(r[1]);
            if 3 + n <= letti {
                flusso.extend_from_slice(&r[3..3 + n]);
            }
        }
    }
}

fn richiedi(hid: &mut dyn Hid, corpo: &[u8], opzioni: Opzioni, accetta: &dyn Fn(&[u8]) -> bool) -> Esito<Vec<u8>> {
    let mut messaggio = vec![0x05, RICHIESTA];
    messaggio.extend((corpo.len() as u16).to_le_bytes());
    messaggio.extend_from_slice(corpo);
    let mut esito = Err(Errore::Timeout);
    for _ in 0..opzioni.tentativi {
        for (i, pezzo) in messaggio.chunks(59).enumerate() {
            if i > 0 && opzioni.intervallo > 0 {
                hid.attendi(opzioni.intervallo);
            }
            let mut report = vec![0x06, pezzo.len() as u8, 0x80];
            report.extend_from_slice(pezzo);
            hid.scrivi(&riempi(&report, 62))?;
        }
        esito = attendi_messaggio(hid, accetta, opzioni.attesa);
        if esito != Err(Errore::Timeout) {
            break;
        }
    }
    esito
}

fn leggi_chiave(hid: &mut dyn Hid, chiave: u8) -> Esito<u8> {
    let c = LEGGI_CHIAVE;
    let r = richiedi(hid, &[c[0], c[1], chiave, 0], LETTURA, &|m| {
        e_messaggio(m, RISPOSTA, c) && ha_id(m, 6, chiave.into())
    })?;
    if r.len() <= 9 || r[8] != 0 {
        return protocollo(format!("il Maxwell ha rifiutato la lettura della chiave {chiave:#04x}"));
    }
    Ok(r[9])
}

fn scrivi_chiave(hid: &mut dyn Hid, chiave: u8, valore: u8) -> Esito<()> {
    let c = SCRIVI_CHIAVE;
    richiedi(hid, &[c[0], c[1], chiave, 0, valore], SCRITTURA, &|m| {
        e_messaggio(m, RISPOSTA, c) && ha_id(m, 6, chiave.into())
    })
    .map(|_| ())
}

fn leggi_parametro(hid: &mut dyn Hid, parametro: u8) -> Esito<u8> {
    let c = LEGGI_PARAMETRO;
    let r = richiedi(hid, &[c[0], c[1], parametro, 0], LETTURA, &|m| {
        e_messaggio(m, RISPOSTA, c) && ha_id(m, 7, parametro.into())
    })?;
    if r.len() <= 9 || r[6] != 0 {
        return protocollo(format!("il Maxwell ha rifiutato la lettura del parametro {parametro:#04x}"));
    }
    Ok(r[9])
}

fn scrivi_parametro(hid: &mut dyn Hid, parametro: u8, valore: &[u8]) -> Esito<()> {
    let c = SCRIVI_PARAMETRO;
    let mut corpo = vec![c[0], c[1], parametro, 0];
    corpo.extend_from_slice(valore);
    let r = richiedi(hid, &corpo, SCRITTURA, &|m| e_messaggio(m, RISPOSTA, c) && ha_id(m, 7, parametro.into()))?;
    if r[6] != 0 {
        return protocollo(format!("il Maxwell ha rifiutato la scrittura del parametro {parametro:#04x}"));
    }
    Ok(())
}

fn massimo_sidetone(hid: &mut dyn Hid) -> u8 {
    match leggi_chiave(hid, K_SIDETONE_MAX) {
        Ok(m) if m > 0 => m,
        _ => 31,
    }
}

fn leggi_dati(hid: &mut dyn Hid, chiave: u16, n: usize) -> Esito<Vec<u8>> {
    let c = LEGGI_MEMORIA;
    let mut corpo = c.to_vec();
    corpo.extend(chiave.to_le_bytes());
    corpo.extend(1000u16.to_le_bytes());
    let r = richiedi(hid, &corpo, EQ, &|m| e_messaggio(m, RISPOSTA, c) && (m.len() < 9 || ha_id(m, 7, chiave)))?;
    if r.len() != 11 + n || r[6] != 0 || !ha_id(&r, 9, n as u16) {
        return protocollo("slot equalizzatore del Maxwell non valido");
    }
    Ok(r[11..].to_vec())
}

/// Comando della memoria EQ: controlla lunghezza e (se richiesto) stato.
fn comando_eq(hid: &mut dyn Hid, corpo: &[u8], chiave: Option<u16>, controlla: bool) -> Esito<()> {
    let c = [corpo[0], corpo[1]];
    let attesa = if chiave.is_some() { 9 } else { 7 };
    let r = richiedi(hid, corpo, EQ, &|m| {
        e_messaggio(m, RISPOSTA, c) && chiave.is_none_or(|k| m.len() < 9 || ha_id(m, 7, k))
    })?;
    if r.len() != attesa || (controlla && r[6] != 0) {
        return protocollo("il Maxwell ha rifiutato l'EQ; l'aggiornamento può essere parziale");
    }
    Ok(())
}

fn salva_dati(hid: &mut dyn Hid, chiave: u16, dati: &[u8]) -> Esito<()> {
    let mut prepara = PREPARA_MEMORIA.to_vec();
    prepara.extend((dati.len() as u16).to_le_bytes());
    comando_eq(hid, &prepara, None, false)?;
    let mut corpo = SCRIVI_MEMORIA.to_vec();
    corpo.extend(chiave.to_le_bytes());
    corpo.extend_from_slice(dati);
    comando_eq(hid, &corpo, Some(chiave), true)
}

/// Modifica i guadagni del preset personalizzato selezionato.
fn equalizza(hid: &mut dyn Hid, guadagni: &[f32]) -> Esito<()> {
    if guadagni.len() != 10 || guadagni.iter().any(|g| !eq::guadagno_valido(f64::from(*g))) {
        return non_valido("servono dieci guadagni interi in dB da -12 a 12");
    }
    let preset = leggi_chiave(hid, K_PRESET)?;
    if !(7..=10).contains(&preset) {
        return non_valido("prima seleziona un preset personalizzato del Maxwell (6-9)");
    }
    let chiave_impostazioni = 0xef00 + u16::from(preset - 7);
    let chiave_coefficienti = 0xe42c + u16::from(preset - 7);

    let mut impostazioni = leggi_dati(hid, chiave_impostazioni, eq::LUNGHEZZA_IMPOSTAZIONI)?;
    let mut bande = eq::leggi_bande(&impostazioni)?;
    for (i, (banda, &g)) in bande.iter_mut().zip(guadagni).enumerate() {
        banda.guadagno = f64::from(g);
        eq::scrivi_guadagno(&mut impostazioni, i, banda.guadagno);
    }
    let coefficienti = eq::coefficienti(&bande)?;

    let mut applica = APPLICA_EQ.to_vec();
    applica.push(0);
    applica.extend_from_slice(&coefficienti);
    comando_eq(hid, &applica, None, true)?;
    salva_dati(hid, chiave_impostazioni, &impostazioni)?;
    salva_dati(hid, chiave_coefficienti, &coefficienti)?;

    for (chiave, atteso) in [(chiave_impostazioni, &impostazioni), (chiave_coefficienti, &coefficienti)] {
        if &leggi_dati(hid, chiave, atteso.len())? != atteso {
            return protocollo("la rilettura dell'EQ differisce; l'aggiornamento può essere parziale");
        }
    }
    Ok(())
}

impl Maxwell {
    fn batteria(hid: &mut dyn Hid) -> Esito<Valore> {
        let c = BATTERIA;
        let r = richiedi(hid, &[c[0], c[1], 0], LETTURA, &|m| {
            let livello = e_messaggio(m, RISULTATO, c) && m.len() > 8;
            let rifiuto = e_messaggio(m, RISPOSTA, c) && m.len() > 6 && m[6] != 0;
            livello || rifiuto
        });
        match r {
            Err(Errore::Timeout) => Ok(non_disponibile()),
            Err(e) => Err(e),
            Ok(r) if r[1] != RISULTATO => Ok(non_disponibile()),
            Ok(r) => Ok(batteria(r[8].into(), false)),
        }
    }

    fn sidetone(hid: &mut dyn Hid, livello: u8) -> Esito<()> {
        let livello = massimo(livello, 128)?;
        let max = massimo_sidetone(hid);
        let acceso = livello > 0;
        if (leggi_parametro(hid, P_SIDETONE)? != 0) != acceso {
            scrivi_parametro(hid, P_SIDETONE, &[u8::from(acceso)])?;
        }
        if acceso {
            let m = mappa(livello.into(), 0, 128, 0, max.into()).max(1) as u8;
            scrivi_chiave(hid, K_SIDETONE, m)?;
        }
        Ok(())
    }

    fn leggi_sidetone(hid: &mut dyn Hid) -> Esito<Valore> {
        let livello = leggi_chiave(hid, K_SIDETONE)?;
        let acceso = leggi_parametro(hid, P_SIDETONE)?;
        let max = massimo_sidetone(hid).max(livello);
        let v = if acceso == 0 || livello == 0 { 0 } else { mappa(livello.into(), 0, max.into(), 0, 128) };
        Ok(Valore::Numero(v))
    }

    fn inattivita(hid: &mut dyn Hid, minuti: u8) -> Esito<()> {
        const AMMESSI: [u16; 9] = [5, 10, 15, 30, 45, 60, 90, 120, 240];
        let mut secondi = 0;
        if minuti > 0 {
            secondi = AMMESSI.iter().find(|&&m| m >= u16::from(minuti)).copied().unwrap_or(360) * 60;
        }
        let acceso = u8::from(secondi > 0);
        let [basso, alto] = secondi.to_le_bytes();
        scrivi_parametro(hid, P_SPEGNIMENTO, &[acceso, 0, basso, alto, acceso, 0, basso, alto])
    }
}

impl Driver for Maxwell {
    fn nome(&self) -> &'static str {
        if self.due {
            "Audeze Maxwell 2"
        } else {
            "Audeze Maxwell"
        }
    }
    fn vendor_id(&self) -> u16 {
        0x3329
    }
    fn product_ids(&self) -> &'static [u16] {
        if self.due {
            &[0x4b29, 0x4b28, 0x4ba9]
        } else {
            &[0x4b19, 0x4b18, 0x4b1e]
        }
    }
    fn capacita(&self) -> &'static [Capacita] {
        const TUTTE: &[Capacita] = &[
            Sidetone,
            TempoInattivita,
            PresetEqualizzatore,
            Batteria,
            Chatmix,
            MessaggiVocali,
            FiltroRumore,
            MicrofonoMuto,
            LimitatoreVolume,
            Equalizzatore,
        ];
        // Il Maxwell 2 non ha limitatore ed equalizzatore.
        &TUTTE[..if self.due { 8 } else { 10 }]
    }
    fn leggibili(&self) -> &'static [Capacita] {
        if self.due {
            &[Sidetone, PresetEqualizzatore, FiltroRumore]
        } else {
            &[Sidetone]
        }
    }
    fn interfaccia(&self, _capacita: Capacita) -> Interfaccia {
        interfaccia(0xff13, 0x0001, if self.due { 5 } else { 0 })
    }
    fn info_equalizzatore(&self) -> Option<InfoEqualizzatore> {
        (!self.due).then(|| info_eq(10, 1.0, 12.0))
    }
    fn numero_preset(&self) -> u8 {
        10
    }
    fn livelli_filtro_rumore(&self) -> u8 {
        3
    }
    fn minuti_inattivita(&self) -> &'static [u8] {
        &[0, 5, 10, 15, 30, 45, 60, 90, 120, 240]
    }
    fn leggi(&self, hid: &mut dyn Hid, capacita: Capacita) -> Esito<Valore> {
        match capacita {
            Batteria => Self::batteria(hid),
            MicrofonoMuto => Ok(Valore::Attivo(leggi_chiave(hid, K_MUTO)? == 0)),
            Chatmix => {
                let grezzo = leggi_parametro(hid, P_CHATMIX)?;
                Ok(Valore::Numero(mappa(grezzo.into(), 0, 20, 0, 128)))
            }
            Sidetone => Self::leggi_sidetone(hid),
            PresetEqualizzatore if self.due => match leggi_chiave(hid, K_PRESET)? {
                p @ 1..=10 => Ok(Valore::Numero(i32::from(p) - 1)),
                p => protocollo(format!("preset sconosciuto: {p}")),
            },
            FiltroRumore if self.due => match leggi_chiave(hid, K_FILTRO)? {
                l @ 0..=2 => Ok(Valore::Numero(l.into())),
                l => protocollo(format!("livello del filtro sconosciuto: {l}")),
            },
            _ => Err(Errore::NonSupportato),
        }
    }
    fn scrivi(&self, hid: &mut dyn Hid, comando: &Comando) -> Esito<()> {
        if !self.capacita().contains(&comando.capacita()) {
            return Err(Errore::NonSupportato);
        }
        match comando {
            Comando::Sidetone(l) => Self::sidetone(hid, *l),
            Comando::TempoInattivita(m) => Self::inattivita(hid, *m),
            Comando::MessaggiVocali(on) => scrivi_chiave(hid, K_VOCE, if *on { 0x07 } else { 0x00 }),
            Comando::PresetEqualizzatore(p) => scrivi_chiave(hid, K_PRESET, massimo(*p, 9)? + 1),
            Comando::FiltroRumore(l) => scrivi_chiave(hid, K_FILTRO, massimo(*l, 2)?),
            Comando::LimitatoreVolume(on) => scrivi_chiave(hid, K_LIMITATORE, if *on { 0x88 } else { 0x8e }),
            Comando::Equalizzatore(v) => equalizza(hid, v),
            _ => Err(Errore::NonSupportato),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::prove::{atteso, Rispondi};
    use super::*;
    use crate::hid::HidFinto;

    /// Input report 0x07 che contiene un messaggio intero.
    fn report(tipo: u8, corpo: &[u8]) -> Vec<u8> {
        let mut m = vec![0x05, tipo];
        m.extend((corpo.len() as u16).to_le_bytes());
        m.extend_from_slice(corpo);
        let mut r = vec![0x07, m.len() as u8, 0x80];
        r.extend(m);
        atteso(&r, 62)
    }

    #[test]
    fn scritture() {
        let ok = report(RISPOSTA, &[0x00, 0x09, K_FILTRO, 0, 0]);
        let mut hid = HidFinto::con_risposte(&[&ok]);
        Maxwell { due: false }.scrivi(&mut hid, &Comando::FiltroRumore(2)).unwrap();
        assert_eq!(hid.scritti, [atteso(&[6, 9, 0x80, 5, 0x5a, 5, 0, 0x00, 0x09, 0x24, 0, 2], 62)]);

        // Stato a 6, parametro a 7.
        let ok = report(RISPOSTA, &[0x82, 0x2c, 0, 1, 0]);
        let mut hid = HidFinto::con_risposte(&[&ok]);
        Maxwell { due: true }.scrivi(&mut hid, &Comando::TempoInattivita(30)).unwrap();
        let inizio = [6, 16, 0x80, 5, 0x5a, 12, 0, 0x82, 0x2c, 1, 0, 1, 0, 0x08, 0x07, 1, 0, 0x08, 0x07];
        assert_eq!(hid.scritti, [atteso(&inizio, 62)]);
    }

    #[test]
    fn batteria_e_muto() {
        let livello = report(RISULTATO, &[0xd6, 0x0c, 0, 0, 87]);
        let mut hid = HidFinto::con_risposte(&[&livello]);
        assert_eq!(Maxwell { due: false }.leggi(&mut hid, Batteria), Ok(batteria(87, false)));
        assert_eq!(hid.scritti, [atteso(&[6, 7, 0x80, 5, 0x5a, 3, 0, 0xd6, 0x0c, 0], 62)]);
        let rifiuto = report(RISPOSTA, &[0xd6, 0x0c, 1]);
        let mut hid = HidFinto::con_risposte(&[&rifiuto]);
        assert_eq!(Maxwell { due: false }.leggi(&mut hid, Batteria), Ok(non_disponibile()));
        assert_eq!(Maxwell { due: false }.leggi(&mut HidFinto::default(), Batteria), Ok(non_disponibile()));
        let muto = report(RISPOSTA, &[0x01, 0x09, K_MUTO, 0, 0, 0]);
        let mut hid = HidFinto::con_risposte(&[&muto]);
        assert_eq!(Maxwell { due: true }.leggi(&mut hid, MicrofonoMuto), Ok(Valore::Attivo(true)));
    }

    #[test]
    fn equalizzatore_salva_e_rilegge() {
        let impostazioni = eq::impostazioni_di_prova();
        let mut memoria = std::collections::HashMap::<u16, Vec<u8>>::new();
        memoria.insert(0xef00, impostazioni);
        let mut flusso = Vec::new();
        let mut hid = Rispondi::new(move |d: &[u8]| {
            flusso.extend_from_slice(&d[3..3 + usize::from(d[1])]);
            let Some(m) = estrai(&mut flusso) else { return vec![] };
            let (c, resto) = ([m[4], m[5]], &m[6..]);
            let mut corpo = vec![c[0], c[1], 0];
            match c {
                LEGGI_CHIAVE => corpo = vec![c[0], c[1], resto[0], 0, 0, 7],
                LEGGI_MEMORIA => {
                    let dati = &memoria[&u16::from_le_bytes([resto[0], resto[1]])];
                    corpo.extend_from_slice(&resto[..2]);
                    corpo.extend((dati.len() as u16).to_le_bytes());
                    corpo.extend_from_slice(dati);
                }
                SCRIVI_MEMORIA => {
                    memoria.insert(u16::from_le_bytes([resto[0], resto[1]]), resto[2..].to_vec());
                    corpo.extend_from_slice(&resto[..2]);
                }
                _ => {}
            }
            let mut messaggio = vec![0x05, RISPOSTA];
            messaggio.extend((corpo.len() as u16).to_le_bytes());
            messaggio.extend(corpo);
            messaggio
                .chunks(59)
                .map(|p| {
                    let mut r = vec![0x07, p.len() as u8, 0x80];
                    r.extend_from_slice(p);
                    atteso(&r, 62)
                })
                .collect()
        });
        Maxwell { due: false }.scrivi(&mut hid, &Comando::Equalizzatore(vec![3.0; 10])).unwrap();
    }
}
