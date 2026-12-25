//! FIFINE HT6: report 0x55, con la sequenza LED dell'app SoundLink.

use super::*;
use crate::dispositivi::{Driver, Interfaccia};
use crate::hid::Hid;
use std::time::{Duration, Instant};

const STATO: u8 = 0x65;
const STATO_LED: u8 = 0x06;
const SONNO: u8 = 0x23;
const LED_ABILITA: u8 = 0x0c;
const LED_FERMA: u8 = 0x02;
const LED_MODO: u8 = 0x03;
const LED_TABELLA: u8 = 0x04;
const LED_SALVA: u8 = 0x05;
const LED_AVVIA: u8 = 0x01;

const CUFFIA_SPENTA: u8 = 0x0a;
const COLLEGAMENTO_PERSO: u8 = 0x1a;

const FISSO: u8 = 0x00;
const CICLO: u8 = 0x01;
const RESPIRO: u8 = 0x02;
const RITMO: u8 = 0x03;
const SPENTO: u8 = 0x04;

type Rgb = [u8; 3];

/// Report di 64 byte: `55 cmd dati...`.
fn comando(hid: &mut dyn Hid, cmd: u8, dati: &[u8]) -> Esito<()> {
    let mut t = riempi(64, &[0x55, cmd]);
    t[2..2 + dati.len()].copy_from_slice(dati);
    hid.scrivi(&t)
}

/// Legge finché `accetta` riconosce la risposta, saltando la telemetria.
fn risposta(hid: &mut dyn Hid, attesa_ms: u64, accetta: impl Fn(&[u8]) -> bool) -> Esito<[u8; 64]> {
    let scadenza = Instant::now() + Duration::from_millis(attesa_ms);
    loop {
        let resta = scadenza
            .saturating_duration_since(Instant::now())
            .as_millis() as i32;
        if resta <= 0 {
            return Err(Errore::Timeout);
        }
        let mut r = [0u8; 64];
        let n = hid.leggi(&mut r, resta)?;
        if r[0] == 0x55 && accetta(&r[..n.min(64)]) {
            return Ok(r);
        }
    }
}

/// Modalità e colore attuali.
fn stato_led(hid: &mut dyn Hid) -> Esito<(u8, Rgb)> {
    comando(hid, STATO_LED, &[0x00])?;
    let r = risposta(hid, 1000, |r| r.len() >= 2 && r[1] == STATO_LED)?;
    Ok((r[2], [r[3], r[4], r[5]]))
}

/// Tabella dei colori: sfumatura lineare verso il nero, quattro per pacchetto.
fn carica_tabella(hid: &mut dyn Hid, colore: Rgb, quanti: u16) -> Esito<()> {
    for base in (0..quanti).step_by(4) {
        let mut dati = base.to_le_bytes().to_vec();
        for i in base..base + 4 {
            let scala = 1.0 - f64::from(i) / 128.0;
            dati.extend(colore.map(|c| {
                if i < quanti {
                    (f64::from(c) * scala) as u8
                } else {
                    0
                }
            }));
        }
        comando(hid, LED_TABELLA, &dati)?;
        hid.attendi(10);
    }
    Ok(())
}

/// Le scritture LED sono accettate solo dentro questa sequenza.
fn scrivi_led(hid: &mut dyn Hid, colore: Rgb, modo: u8) -> Esito<()> {
    let quanti: u8 = match modo {
        CICLO => 0x7e,
        RESPIRO | RITMO => 0x80,
        _ => 0x08,
    };
    comando(hid, LED_ABILITA, &[0x01])?;
    hid.attendi(10);
    comando(hid, LED_FERMA, &[0x00])?;
    hid.attendi(10);
    comando(hid, LED_MODO, &[modo, quanti, 0x00, 0x0a, 0x00])?;
    hid.attendi(10);
    carica_tabella(hid, colore, quanti.into())?;
    comando(hid, LED_SALVA, &[0x00])?;
    hid.attendi(10);
    comando(hid, LED_AVVIA, &[0x00])
}

struct Ht6;

impl Driver for Ht6 {
    fn nome(&self) -> &'static str {
        "FIFINE HT6 Wireless"
    }
    fn vendor_id(&self) -> u16 {
        0x3142
    }
    fn product_ids(&self) -> &'static [u16] {
        &[0x00c3]
    }
    fn capacita(&self) -> &'static [Capacita] {
        use Capacita::*;
        &[Batteria, TempoInattivita, Luci, ColoreLuci]
    }
    fn interfaccia(&self, _capacita: Capacita) -> Interfaccia {
        itf(0xff90, 0x01, 0)
    }
    fn leggi(&self, hid: &mut dyn Hid, capacita: Capacita) -> Esito<Valore> {
        if capacita != Capacita::Batteria {
            return Err(Errore::NonSupportato);
        }
        comando(hid, STATO, &[0x01, 0x00])?;
        let r = risposta(hid, 5000, |r| {
            r.len() >= 4 && (r[1] == STATO || r[1] == CUFFIA_SPENTA || r[3] == COLLEGAMENTO_PERSO)
        })?;
        if r[1] == CUFFIA_SPENTA || r[3] == COLLEGAMENTO_PERSO {
            return Ok(non_disponibile());
        }
        Ok(batteria(r[2], r[3] == 0x03))
    }
    fn scrivi(&self, hid: &mut dyn Hid, richiesta: &Comando) -> Esito<()> {
        match *richiesta {
            Comando::TempoInattivita(m) => {
                let m = m.min(90);
                let v = if m == 0 { 0xff } else { m };
                comando(hid, SONNO, &[0x01, v])
            }
            Comando::Luci(false) => comando(hid, LED_ABILITA, &[0x00]),
            Comando::Luci(true) => {
                let attuale = stato_led(hid);
                // Già accese: si lascia l'effetto com'è.
                if attuale.as_ref().is_ok_and(|a| a.0 != SPENTO) {
                    return comando(hid, LED_ABILITA, &[0x01]);
                }
                let colore = match attuale {
                    Ok((_, c)) if c != [0; 3] => c,
                    _ => [0xff; 3],
                };
                scrivi_led(hid, colore, FISSO)
            }
            Comando::ColoreLuci { r, g, b } => {
                // Respiro e ritmo si mantengono; il resto diventa fisso.
                let modo = match stato_led(hid) {
                    Ok((m @ (RESPIRO | RITMO), _)) => m,
                    _ => FISSO,
                };
                scrivi_led(hid, [r, g, b], modo)
            }
            _ => Err(Errore::NonSupportato),
        }
    }
}

pub fn driver() -> Vec<Box<dyn Driver>> {
    vec![Box::new(Ht6)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hid::HidFinto;

    #[test]
    fn batteria_fifine() {
        let leggi = |r: &[u8]| Ht6.leggi(&mut HidFinto::con_risposte(&[r]), Capacita::Batteria);
        assert_eq!(leggi(&[0x55, 0x65, 0x50, 0x02]), Ok(batteria(80, false)));
        assert_eq!(leggi(&[0x55, 0x65, 0x50, 0x03]), Ok(batteria(80, true)));
        assert_eq!(leggi(&[0x55, 0x0a, 0, 0]), Ok(non_disponibile()));
        assert_eq!(leggi(&[0x55, 0x65, 0x50, 0x1a]), Ok(non_disponibile()));
    }

    #[test]
    fn colore_conserva_il_respiro() {
        let led = [0x55, 0x06, 0x02, 0xff, 0x69, 0xb4];
        let mut hid = HidFinto::con_risposte(&[&led]);
        Ht6.scrivi(
            &mut hid,
            &Comando::ColoreLuci {
                r: 128,
                g: 0,
                b: 64,
            },
        )
        .unwrap();
        let s = &hid.scritti;
        // stato, abilita, ferma, modo, 32 pacchetti, salva, avvia
        assert_eq!(s.len(), 4 + 32 + 2);
        assert_eq!(s[3], riempi(64, &[0x55, 0x03, 0x02, 0x80, 0, 0x0a, 0]));
        assert_eq!(s[4][..10], [0x55, 0x04, 0, 0, 128, 0, 64, 127, 0, 63]);
        assert_eq!(s[37], riempi(64, &[0x55, 0x01]));
    }

    #[test]
    fn inattivita_fifine() {
        let mut hid = HidFinto::default();
        Ht6.scrivi(&mut hid, &Comando::TempoInattivita(0)).unwrap();
        Ht6.scrivi(&mut hid, &Comando::TempoInattivita(200))
            .unwrap();
        assert_eq!(hid.scritti[0], riempi(64, &[0x55, 0x23, 1, 0xff]));
        assert_eq!(hid.scritti[1], riempi(64, &[0x55, 0x23, 1, 90]));
    }
}
