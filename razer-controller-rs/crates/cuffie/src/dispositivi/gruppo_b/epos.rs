//! EPOS H3PRO Hybrid. La Sennheiser GSP 370 usa una porta seriale e non è
//! esprimibile con l'interfaccia HID.

use super::*;
use crate::dispositivi::{Driver, Interfaccia};
use crate::hid::Hid;
use std::time::{Duration, Instant};

const DISPOSITIVO: u16 = 0x0001;
const CUFFIA: u16 = 0x0005;

type Comandi = (u16, u16);
const COLLEGATA: Comandi = (0x01, 0x09);
const BATTERIA: Comandi = (0x12, 0x03);
const SIDETONE_IMPOSTA: Comandi = (0x0a, 0x0b);
const SIDETONE_LEGGI: Comandi = (0x0a, 0x0c);
const RUMORE_IMPOSTA: Comandi = (0x0a, 0x11);

/// CRC-8, polinomio 0x07, valore iniziale 0xFF.
fn crc8(dati: &[u8]) -> u8 {
    dati.iter().fold(0xff, |crc, &b| {
        (0..8).fold(crc ^ b, |c, _| {
            (c << 1) ^ if c & 0x80 != 0 { 0x07 } else { 0 }
        })
    })
}

fn richiesta(destinazione: u16, comando: Comandi, valore: Option<u16>) -> Vec<u8> {
    let carico: Vec<u8> = [Some(comando.0), Some(comando.1), valore]
        .into_iter()
        .flatten()
        .flat_map(u16::to_le_bytes)
        .collect();
    let mut t = vec![0x01, 0xeb, 0xfe];
    for parola in [
        0x0001,
        0x0004,
        destinazione,
        carico.len() as u16,
        u16::from(crc8(&carico)),
    ] {
        t.extend(parola.to_le_bytes());
    }
    t.extend(carico);
    riempi(107, &t)
}

/// Trama valida: (destinazione, comando, valori).
fn interpreta(r: &[u8]) -> Option<(u16, Comandi, Vec<u16>)> {
    if r.len() < 13 || r[..3] != [0x01, 0xeb, 0xfe] {
        return None;
    }
    let parola = |i: usize| u16::from_le_bytes([r[i], r[i + 1]]);
    let n = usize::from(parola(9));
    if n < 4 || n % 2 != 0 || 13 + n > r.len() || parola(11) != u16::from(crc8(&r[13..13 + n])) {
        return None;
    }
    let valori = (17..13 + n).step_by(2).map(parola).collect();
    Some((parola(7), (parola(13), parola(15)), valori))
}

/// Invia e attende la risposta; `Ok(None)` se la cuffia è spenta.
fn invia(
    hid: &mut dyn Hid,
    destinazione: u16,
    comando: Comandi,
    valore: Option<u16>,
) -> Esito<Option<Vec<u16>>> {
    hid.scrivi(&richiesta(destinazione, comando, valore))?;
    let scadenza = Instant::now() + Duration::from_millis(5000);
    loop {
        let resta = scadenza
            .saturating_duration_since(Instant::now())
            .as_millis() as i32;
        if resta <= 0 {
            return Err(Errore::Timeout);
        }
        let mut r = [0u8; 107];
        let n = hid.leggi(&mut r, resta)?;
        // Salta notifiche e tasti multimediali.
        let Some((da, c, valori)) = interpreta(&r[..n.min(107)]) else {
            continue;
        };
        if c != comando {
            continue;
        }
        if destinazione == CUFFIA && da == DISPOSITIVO {
            return Ok(None);
        }
        if da == destinazione - 1 {
            return Ok(Some(valori));
        }
    }
}

struct H3Pro {
    cavo: bool,
}

impl H3Pro {
    /// Via ricevitore controlla prima che la cuffia sia collegata.
    fn destinazione(&self, hid: &mut dyn Hid) -> Esito<Option<u16>> {
        if self.cavo {
            return Ok(Some(DISPOSITIVO));
        }
        match invia(hid, DISPOSITIVO, COLLEGATA, None)?.as_deref() {
            Some([0]) => Ok(None),
            Some([_]) => Ok(Some(CUFFIA)),
            _ => Err(protocollo("risposta di collegamento inattesa")),
        }
    }

    fn chiedi(&self, hid: &mut dyn Hid, comando: Comandi, valore: Option<u16>) -> Esito<u16> {
        let destinazione = self.destinazione(hid)?.ok_or(Errore::Timeout)?;
        match invia(hid, destinazione, comando, valore)?.as_deref() {
            Some(&[v]) => Ok(v),
            Some(_) => Err(protocollo("risposta inattesa")),
            None => Err(Errore::Timeout),
        }
    }

    fn imposta(&self, hid: &mut dyn Hid, comando: Comandi, valore: u16) -> Esito<()> {
        match self.chiedi(hid, comando, Some(valore))? {
            0 => Ok(()),
            _ => Err(protocollo("comando fallito")),
        }
    }
}

impl Driver for H3Pro {
    fn nome(&self) -> &'static str {
        if self.cavo {
            "EPOS H3PRO Hybrid (cavo)"
        } else {
            "EPOS H3PRO Hybrid"
        }
    }
    fn vendor_id(&self) -> u16 {
        0x1395
    }
    fn product_ids(&self) -> &'static [u16] {
        if self.cavo {
            &[0x0101]
        } else {
            &[0x0303]
        }
    }
    fn capacita(&self) -> &'static [Capacita] {
        use Capacita::*;
        &[Sidetone, Batteria, FiltroRumore]
    }
    fn leggibili(&self) -> &'static [Capacita] {
        &[Capacita::Sidetone]
    }
    fn interfaccia(&self, _capacita: Capacita) -> Interfaccia {
        itf(0xffff, 0x0001, 3)
    }
    fn leggi(&self, hid: &mut dyn Hid, capacita: Capacita) -> Esito<Valore> {
        match capacita {
            Capacita::Batteria => {
                let Some(destinazione) = self.destinazione(hid)? else {
                    return Ok(non_disponibile());
                };
                match invia(hid, destinazione, BATTERIA, None)?.as_deref() {
                    None => Ok(non_disponibile()),
                    Some(&[l]) if l <= 100 => Ok(batteria(l as u8, false)),
                    Some(_) => Err(protocollo("risposta batteria inattesa")),
                }
            }
            Capacita::Sidetone => {
                let v = self.chiedi(hid, SIDETONE_LEGGI, None)?;
                if v > 255 {
                    return Err(protocollo("sidetone fuori intervallo"));
                }
                Ok(Valore::Numero((i32::from(v) * 128 + 127) / 255))
            }
            _ => Err(Errore::NonSupportato),
        }
    }
    fn scrivi(&self, hid: &mut dyn Hid, comando: &Comando) -> Esito<()> {
        match *comando {
            Comando::Sidetone(l) => {
                let v = (u16::from(entro_128(l)?) * 255 + 64) / 128;
                self.imposta(hid, SIDETONE_IMPOSTA, v)
            }
            Comando::FiltroRumore(l) => self.imposta(hid, RUMORE_IMPOSTA, massimo(l, 1)?.into()),
            _ => Err(Errore::NonSupportato),
        }
    }
}

pub fn driver() -> Vec<Box<dyn Driver>> {
    vec![
        Box::new(H3Pro { cavo: false }),
        Box::new(H3Pro { cavo: true }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hid::HidFinto;

    #[test]
    fn richieste_note() {
        let casi = [
            (
                richiesta(DISPOSITIVO, COLLEGATA, None),
                &[1, 0xeb, 0xfe, 1, 0, 4, 0, 1, 0, 4, 0, 0x7a, 0, 1, 0, 9, 0][..],
            ),
            (
                richiesta(DISPOSITIVO, SIDETONE_IMPOSTA, Some(0xff)),
                &[
                    1, 0xeb, 0xfe, 1, 0, 4, 0, 1, 0, 6, 0, 0xef, 0, 0x0a, 0, 0x0b, 0, 0xff, 0,
                ],
            ),
            (
                richiesta(DISPOSITIVO, RUMORE_IMPOSTA, Some(1)),
                &[
                    1, 0xeb, 0xfe, 1, 0, 4, 0, 1, 0, 6, 0, 0xd6, 0, 0x0a, 0, 0x11, 0, 1, 0,
                ],
            ),
        ];
        for (ottenuta, attesa) in casi {
            assert_eq!(ottenuta, riempi(107, attesa));
        }
    }

    #[test]
    fn batteria_e_spenta() {
        let cavo = H3Pro { cavo: true };
        let quaranta = [
            1, 0xeb, 0xfe, 1, 0, 4, 0, 0, 0, 6, 0, 0x5f, 0, 0x12, 0, 3, 0, 0x28, 0,
        ];
        let mut hid = HidFinto::con_risposte(&[&[5, 1], &quaranta]);
        assert_eq!(
            cavo.leggi(&mut hid, Capacita::Batteria),
            Ok(batteria(40, false))
        );

        let scollegata = [
            1, 0xeb, 0xfe, 1, 0, 4, 0, 0, 0, 6, 0, 0x20, 0, 1, 0, 9, 0, 0, 0,
        ];
        let mut hid = HidFinto::con_risposte(&[&scollegata]);
        assert_eq!(
            H3Pro { cavo: false }.leggi(&mut hid, Capacita::Batteria),
            Ok(non_disponibile())
        );
        assert_eq!(hid.scritti.len(), 1);
    }
}
