//! ATK Neptune N9 V2 Ultra: report 0x55.

use super::*;
use crate::dispositivi::{Driver, Interfaccia};
use crate::hid::Hid;
use std::time::{Duration, Instant};

const SIDETONE: u8 = 0x07;
const PRESET: u8 = 0x21;
const SPEGNIMENTO: u8 = 0x23;

fn scrittura(cmd: u8, dati: &[u8]) -> Vec<u8> {
    let mut t = riempi(64, &[0x55, cmd, 0x01]);
    t[3..3 + dati.len()].copy_from_slice(dati);
    t
}

/// `55 65 batteria carica preset ...`
fn stato(hid: &mut dyn Hid) -> Esito<[u8; 64]> {
    hid.scrivi(&riempi(64, &[0x55, 0x65, 0x01]))?;
    let scadenza = Instant::now() + Duration::from_millis(5000);
    loop {
        let resta = scadenza
            .saturating_duration_since(Instant::now())
            .as_millis() as i32;
        if resta <= 0 {
            return Err(Errore::Timeout);
        }
        let mut r = [0u8; 64];
        let n = hid.leggi(&mut r, resta)?;
        // Il resto è telemetria non richiesta.
        if n >= 5 && r[..2] == [0x55, 0x65] && matches!(r[3], 0x02 | 0x03) {
            return Ok(r);
        }
    }
}

struct Neptune;

impl Driver for Neptune {
    fn nome(&self) -> &'static str {
        "ATK Neptune N9 V2 Ultra"
    }
    fn vendor_id(&self) -> u16 {
        0x373b
    }
    fn product_ids(&self) -> &'static [u16] {
        &[0x12d6]
    }
    fn capacita(&self) -> &'static [Capacita] {
        use Capacita::*;
        &[Batteria, Sidetone, TempoInattivita, PresetEqualizzatore]
    }
    fn leggibili(&self) -> &'static [Capacita] {
        &[Capacita::PresetEqualizzatore]
    }
    fn interfaccia(&self, _capacita: Capacita) -> Interfaccia {
        itf(0xff90, 0x01, 0)
    }
    fn preset(&self) -> Vec<Preset> {
        lista_preset(&[("Music", &[]), ("Game", &[]), ("Custom", &[])])
    }
    fn numero_preset(&self) -> u8 {
        3
    }
    fn minuti_inattivita(&self) -> &'static [u8] {
        &[0, 15, 20, 30, 60]
    }
    fn leggi(&self, hid: &mut dyn Hid, capacita: Capacita) -> Esito<Valore> {
        match capacita {
            Capacita::Batteria => {
                // A cuffia spenta il ricevitore non risponde.
                let r = stato(hid)?;
                if r[2] > 100 {
                    return Err(protocollo("batteria oltre il 100%"));
                }
                Ok(batteria(r[2], r[3] == 0x03))
            }
            Capacita::PresetEqualizzatore => match stato(hid)?[4] {
                p @ 0..=2 => Ok(Valore::Numero(p.into())),
                _ => Err(protocollo("preset sconosciuto")),
            },
            _ => Err(Errore::NonSupportato),
        }
    }
    fn scrivi(&self, hid: &mut dyn Hid, comando: &Comando) -> Esito<()> {
        let t = match *comando {
            Comando::Sidetone(l) => {
                let l = u16::from(entro_128(l)?);
                // Spento più quattro livelli.
                let v = if l == 0 { 0 } else { 1 + (l - 1) * 4 / 128 };
                scrittura(SIDETONE, &[u8::from(l != 0), v as u8])
            }
            Comando::TempoInattivita(m) => {
                // Si arrotonda al passo successivo, al massimo 60.
                let codice = match m {
                    0 => 0xff,
                    1..=15 => 0x01,
                    16..=20 => 0x02,
                    21..=30 => 0x04,
                    _ => 0x09,
                };
                scrittura(SPEGNIMENTO, &[codice])
            }
            Comando::PresetEqualizzatore(p) => scrittura(PRESET, &[massimo(p, 2)?]),
            _ => return Err(Errore::NonSupportato),
        };
        hid.scrivi(&t)
    }
}

pub fn driver() -> Vec<Box<dyn Driver>> {
    vec![Box::new(Neptune)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hid::HidFinto;

    #[test]
    fn stato_atk() {
        let leggi = |r: &[&[u8]], c| Neptune.leggi(&mut HidFinto::con_risposte(r), c);
        assert_eq!(
            leggi(&[&[0x55, 0x65, 0x5a, 2, 1]], Capacita::Batteria),
            Ok(batteria(90, false))
        );
        assert_eq!(
            leggi(
                &[
                    &[0x55, 0x65, 0x37, 2],
                    &[0x55, 0x65, 0x37, 5, 0],
                    &[0x55, 0x65, 0x64, 3, 1]
                ],
                Capacita::Batteria
            ),
            Ok(batteria(100, true))
        );
        assert_eq!(
            leggi(&[&[0x55, 0x65, 0x64, 2, 2]], Capacita::PresetEqualizzatore),
            Ok(Valore::Numero(2))
        );
        assert_eq!(leggi(&[], Capacita::Batteria), Err(Errore::Timeout));
    }

    #[test]
    fn scritture_atk() {
        let mut hid = HidFinto::default();
        for c in [
            Comando::Sidetone(128),
            Comando::TempoInattivita(25),
            Comando::PresetEqualizzatore(1),
        ] {
            Neptune.scrivi(&mut hid, &c).unwrap();
        }
        assert_eq!(
            hid.scritti,
            [
                riempi(64, &[0x55, 0x07, 1, 1, 4]),
                riempi(64, &[0x55, 0x23, 1, 0x04]),
                riempi(64, &[0x55, 0x21, 1, 1]),
            ]
        );
    }
}
