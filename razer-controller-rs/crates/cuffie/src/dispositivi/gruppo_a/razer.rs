//! Razer BlackShark V2 Pro (PlayStation): sola batteria.
//!
//! Il dongle va portato in modalità "remota" per chiedere la tensione e poi
//! riportato in "locale". A differenza dell'originale non ci sono cache tra
//! una chiamata e l'altra né il blocco tra processi.

use super::*;
use std::time::{Duration, Instant};
use Capacita::*;

pub fn driver() -> Vec<Box<dyn Driver>> {
    vec![Box::new(BlackShark { seme: None })]
}

struct BlackShark {
    /// Primo numero di sequenza; `None` = casuale.
    seme: Option<u8>,
}

const TRAMA_OTA: u8 = 0x06;
const TRAMA_LINK: u8 = 0x0e;
const TRAMA_CUSTOM: u8 = 0x08;
const LOCALE: u8 = 0x00;
const REMOTA: u8 = 0x01;
const IND_BATTERIA: u8 = 0x21;
const IND_CARICA: u8 = 0x2a;
const ATTESA_RISPOSTA: u64 = 1500;

fn crc16(dati: &[u8]) -> u16 {
    dati.iter().fold(0u16, |mut crc, &byte| {
        crc ^= u16::from(byte) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 { (crc << 1) ^ 0x1021 } else { crc << 1 };
        }
        crc
    })
}

fn trama(payload: &[u8]) -> Vec<u8> {
    let payload = &payload[..payload.len().min(59)];
    let mut t = vec![0x02, 0x80, payload.len() as u8, 0, 0];
    t.extend_from_slice(payload);
    t.resize(64, 0);
    let [basso, alto] = crc16(&t).to_le_bytes();
    (t[3], t[4]) = (basso, alto);
    t
}

/// Parte valida di un report letto (lunghezza dichiarata nel secondo byte).
fn valido(r: &[u8], letti: usize) -> &[u8] {
    &r[..letti.min(2 + usize::from(r[1])).min(r.len())]
}

fn dal_dongle(r: &[u8]) -> bool {
    r.len() > 4 && r[0] == 0x02 && r[2] == 0x50 && r[3] == 0x49
}

fn custom(r: &[u8]) -> bool {
    r.len() == 16 && r[4] == TRAMA_CUSTOM && r[10] == 0x04 && r[11] == 0 && matches!(r[13], 1 | 2) && r[14] == 1
}

struct Sessione<'a> {
    hid: &'a mut dyn Hid,
    sequenza: u8,
    percentuale: Option<u8>,
    carica: Option<u8>,
}

impl Sessione<'_> {
    /// Annota le notifiche di batteria e carica.
    fn annota(&mut self, r: &[u8]) {
        if !custom(r) {
            return;
        }
        match (r[12], r[15]) {
            (IND_BATTERIA, v @ 0..=100) => self.percentuale = Some(v),
            (IND_CARICA, v @ 0..=2) => self.carica = Some(v),
            (IND_CARICA, 3) => self.carica = None,
            _ => {}
        }
    }

    fn comando(&mut self, tipo: u8, corpo: &[u8], attesa_ms: u64, id_custom: Option<u8>) -> Esito<Vec<u8>> {
        self.sequenza = self.sequenza % 127 + 1;
        let sequenza = self.sequenza;
        let mut payload = vec![0x50, 0x41, tipo, sequenza, corpo.len() as u8];
        if tipo == TRAMA_OTA {
            payload.push((corpo.len() >> 8) as u8);
        }
        payload.extend_from_slice(corpo);
        let invio = trama(&payload);

        let mut conferma = [0u8; 64];
        for ritardo in [0, 20, 60] {
            if ritardo > 0 {
                self.hid.attendi(ritardo);
            }
            self.hid.scrivi(&invio)?;
            conferma = [0; 64];
            conferma[0] = 0x02;
            self.hid.leggi_input(&mut conferma)?;
            if conferma[1] == 0x4f {
                break;
            }
        }
        if conferma[1] != 0x4f {
            return protocollo(format!("il dongle ha rifiutato il comando {tipo:#04x}"));
        }

        let scadenza = Instant::now() + Duration::from_millis(attesa_ms);
        loop {
            let resta = scadenza.saturating_duration_since(Instant::now()).as_millis() as i32;
            if resta == 0 {
                return Err(Errore::Timeout);
            }
            let (r, letti) = ricevi(self.hid, 64, resta)?;
            let r = valido(&r, letti);
            if !dal_dongle(r) {
                continue;
            }
            let nostra = r.len() > 14 && r[4] == 0x01 && r[12] == tipo && r[13] == 0x80 | sequenza;
            if nostra && id_custom.is_none() {
                return Ok(r[14..].to_vec());
            }
            self.annota(r);
            if id_custom.is_some_and(|id| custom(r) && r[12] == id && r[13] == 1) {
                return Ok(r[12..].to_vec());
            }
        }
    }

    fn link(&mut self, id: u8) -> Esito<u8> {
        let mut r = self.comando(TRAMA_LINK, &[id], 300, None);
        if r == Err(Errore::Timeout) {
            r = self.comando(TRAMA_LINK, &[id], ATTESA_RISPOSTA, None);
        }
        let r = r?;
        if r.len() < 13 || r[0] != 0 || r[1] != 0x50 || r[2] != 0x49 || r[11] != id {
            return protocollo("risposta inattesa dal dongle");
        }
        Ok(r[12])
    }

    fn modo(&mut self) -> Esito<u8> {
        self.link(0xe0)
    }

    fn imposta_modo(&mut self, modo: u8) -> bool {
        match self.comando(TRAMA_LINK, &[0xe1, modo], ATTESA_RISPOSTA, None) {
            Ok(r) if r.first() == Some(&0) => {}
            _ => return false,
        }
        self.hid.attendi(300);
        let lettura = [0x25, 0x34, 0x12, 0x5a, 0x5a, 0x01, 0, 0, 0, 0xf0, 0, 0, 0];
        self.comando(TRAMA_OTA, &lettura, 2500, None).is_ok()
    }

    fn torna_locale(&mut self) -> bool {
        let mut locale = self.modo() == Ok(LOCALE);
        for _ in 0..3 {
            if locale {
                break;
            }
            self.imposta_modo(LOCALE);
            locale = self.modo() == Ok(LOCALE);
        }
        locale
    }

    /// Un altro programma sta usando la modalità remota?
    fn sessione_altrui(&mut self) -> bool {
        let scadenza = Instant::now() + Duration::from_millis(400);
        loop {
            let resta = scadenza.saturating_duration_since(Instant::now()).as_millis() as i32;
            if resta == 0 {
                return false;
            }
            let Ok((r, letti)) = ricevi(self.hid, 64, resta) else {
                return false;
            };
            let r = valido(&r, letti);
            if !dal_dongle(r) || r.len() <= 14 {
                continue;
            }
            self.annota(r);
            let risposta = r[4] == 0x01 && (r[12] == TRAMA_OTA || r[12] == TRAMA_LINK);
            if risposta || (custom(r) && r[13] == 1) {
                return true;
            }
        }
    }

    /// Tensione della batteria in mV.
    fn tensione(&mut self) -> Esito<u16> {
        let mut ultimo = Errore::Timeout;
        for _ in 0..3 {
            match self.comando(TRAMA_OTA, &[0x31], ATTESA_RISPOSTA, None) {
                Err(e) => ultimo = e,
                Ok(r) if r.len() < 3 || r[0] != 0 => {
                    ultimo = Errore::Protocollo("richiesta batteria rifiutata".into());
                }
                Ok(r) => {
                    let mv = u16::from_le_bytes([r[1], r[2]]);
                    if (2500..=4500).contains(&mv) {
                        return Ok(mv);
                    }
                    ultimo = Errore::Protocollo(format!("tensione implausibile: {mv} mV"));
                }
            }
        }
        Err(ultimo)
    }

    fn tensione_in_remota(&mut self) -> Esito<u16> {
        let modo = self.modo()?;
        if modo != LOCALE && modo != REMOTA {
            return protocollo(format!("dongle in modalità sconosciuta {modo:#04x}"));
        }
        if modo == REMOTA && self.sessione_altrui() {
            return protocollo("il dongle è in uso da un altro programma");
        }
        let mut tensione = protocollo("il dongle non è passato in modalità remota");
        if modo == REMOTA || (self.imposta_modo(REMOTA) && self.modo() == Ok(REMOTA)) {
            tensione = self.tensione();
            if tensione.is_ok() {
                for id in [IND_CARICA, IND_BATTERIA] {
                    for _ in 0..2 {
                        if self.comando(TRAMA_CUSTOM, &[id, 0, 0], 500, Some(id)).is_ok() {
                            break;
                        }
                    }
                }
            }
        }
        if !self.torna_locale() {
            return protocollo("impossibile riportare il dongle in modalità locale");
        }
        tensione
    }
}

/// Curva di scarica: (percentuale, mV).
const CURVA: [(i32, i32); 11] = [
    (0, 3304),
    (10, 3683),
    (20, 3734),
    (30, 3766),
    (40, 3782),
    (50, 3809),
    (60, 3869),
    (70, 3929),
    (80, 3982),
    (90, 4074),
    (100, 4150),
];

fn percentuale(mv: u16) -> i32 {
    let mv = i32::from(mv);
    if mv <= CURVA[0].1 {
        return 0;
    }
    CURVA.windows(2).find(|c| mv <= c[1].1).map_or(100, |c| mappa(mv, c[0].1, c[1].1, c[0].0, c[1].0))
}

impl Driver for BlackShark {
    fn nome(&self) -> &'static str {
        "Razer BlackShark V2 Pro (PlayStation)"
    }
    fn vendor_id(&self) -> u16 {
        0x1532
    }
    fn product_ids(&self) -> &'static [u16] {
        &[0x1014]
    }
    fn capacita(&self) -> &'static [Capacita] {
        &[Batteria]
    }
    fn interfaccia(&self, _capacita: Capacita) -> Interfaccia {
        interfaccia(0xff00, 0x0001, 3)
    }
    fn leggi(&self, hid: &mut dyn Hid, capacita: Capacita) -> Esito<Valore> {
        if capacita != Batteria {
            return Err(Errore::NonSupportato);
        }
        let seme = self.seme.unwrap_or_else(|| {
            let ora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
            ora.map_or(0, |d| (d.subsec_nanos() % 127) as u8)
        });
        let mut s = Sessione { hid, sequenza: seme, percentuale: None, carica: None };
        // Svuota la coda, tenendo le notifiche.
        for _ in 0..256 {
            let Ok((r, letti)) = ricevi(s.hid, 64, 0) else {
                break;
            };
            let r = valido(&r, letti);
            if dal_dongle(r) {
                s.annota(r);
            }
        }
        if s.link(0xe6)? & 0x08 == 0 {
            // Cuffia scollegata: ripristina il modo locale se era rimasto remoto.
            if s.modo() == Ok(REMOTA) && !s.sessione_altrui() {
                s.torna_locale();
            }
            return Ok(non_disponibile());
        }
        let tensione = s.tensione_in_remota();
        let livello = match (s.percentuale, tensione) {
            (Some(p), _) => p.into(),
            (None, Ok(mv)) => percentuale(mv),
            (None, Err(e)) => return Err(e),
        };
        Ok(batteria(livello, s.carica == Some(1)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hid::HidFinto;
    use std::collections::VecDeque;

    /// Dongle simulato: risponde a ogni trama ricevuta.
    struct Dongle {
        hid: HidFinto,
        collegata: bool,
        modo: u8,
        indicazioni: bool,
        coda: VecDeque<Vec<u8>>,
    }

    fn risposta(tipo: u8, sequenza: u8, dati: &[u8]) -> Vec<u8> {
        let mut r = vec![0x02, 0, 0x50, 0x49, 0x01, 0, 0, 0, 0, 0, 0, 0, tipo, 0x80 | sequenza];
        r.extend_from_slice(dati);
        r[1] = (r.len() - 2) as u8;
        r
    }

    impl Hid for Dongle {
        fn scrivi(&mut self, d: &[u8]) -> Esito<()> {
            self.hid.scrivi(d)?;
            let (tipo, sequenza) = (d[7], d[8]);
            match tipo {
                TRAMA_LINK => {
                    let id = d[10];
                    let mut dati = vec![0, 0x50, 0x49, 0, 0, 0, 0, 0, 0, 0, 0, id, 0];
                    match id {
                        0xe6 => dati[12] = if self.collegata { 0x08 } else { 0 },
                        0xe0 => dati[12] = self.modo,
                        _ => self.modo = d[11],
                    }
                    self.coda.push_back(risposta(tipo, sequenza, &dati));
                }
                TRAMA_OTA if d[11] == 0x31 => {
                    let [b, a] = 3809u16.to_le_bytes();
                    self.coda.push_back(risposta(tipo, sequenza, &[0, b, a]));
                }
                TRAMA_CUSTOM if self.indicazioni => {
                    let id = d[10];
                    let v = if id == IND_CARICA { 1 } else { 64 };
                    self.coda.push_back(vec![0x02, 14, 0x50, 0x49, 8, 0, 0, 0, 0, 0, 4, 0, id, 1, 1, v]);
                }
                TRAMA_CUSTOM => {}
                _ => self.coda.push_back(risposta(tipo, sequenza, &[0])),
            }
            Ok(())
        }
        fn leggi(&mut self, buffer: &mut [u8], _: i32) -> Esito<usize> {
            let r = self.coda.pop_front().ok_or(Errore::Timeout)?;
            buffer[..r.len()].copy_from_slice(&r);
            Ok(r.len())
        }
        fn invia_feature(&mut self, d: &[u8]) -> Esito<()> {
            self.hid.invia_feature(d)
        }
        fn leggi_feature(&mut self, b: &mut [u8]) -> Esito<usize> {
            self.hid.leggi_feature(b)
        }
        fn leggi_input(&mut self, b: &mut [u8]) -> Esito<usize> {
            b[1] = 0x4f;
            Ok(b.len())
        }
        fn attendi(&mut self, _: u64) {}
    }

    fn leggi(collegata: bool, indicazioni: bool) -> (Valore, Dongle) {
        let mut d = Dongle { hid: Default::default(), collegata, modo: LOCALE, indicazioni, coda: VecDeque::new() };
        let v = BlackShark { seme: Some(0) }.leggi(&mut d, Batteria).unwrap();
        (v, d)
    }

    #[test]
    fn batteria_da_notifiche_o_tensione() {
        let (v, d) = leggi(true, true);
        assert_eq!(v, batteria(64, true));
        assert_eq!(d.modo, LOCALE);
        let (v, _) = leggi(true, false);
        assert_eq!(v, batteria(50, false));
    }

    #[test]
    fn cuffia_scollegata_e_prima_trama() {
        let (v, d) = leggi(false, false);
        assert_eq!(v, non_disponibile());
        let prima = &d.hid.scritti[0];
        assert_eq!(prima.len(), 64);
        assert_eq!(prima[..3], [0x02, 0x80, 6]);
        assert_eq!(prima[5..11], [0x50, 0x41, 0x0e, 1, 1, 0xe6]);
        let mut senza_crc = prima.clone();
        (senza_crc[3], senza_crc[4]) = (0, 0);
        assert_eq!(u16::from_le_bytes([prima[3], prima[4]]), crc16(&senza_crc));
        // CRC-16/XMODEM.
        assert_eq!(crc16(b"123456789"), 0x31c3);
    }
}
