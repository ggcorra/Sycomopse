//! Plantronics/Poly: protocollo delle impostazioni dei ricevitori BT600/BT700.

use super::*;
use crate::dispositivi::{Driver, Interfaccia};
use crate::hid::Hid;

const ATTESA_MS: i32 = 5000;

const DONGLE: u8 = 0x00;
const CUFFIA: u8 = 0x20;
const DA_CUFFIA: u8 = 0x02;

const CIAO: u8 = 0x01;
const LEGGI: u8 = 0x02;
const RISPOSTA: u8 = 0x03;
const IMPOSTA: u8 = 0x05;
const CIAO_OK: u8 = 0x08;

struct Poly {
    nome: &'static str,
    pid: &'static [u16],
    /// Dimensione del report di uscita 0x07.
    uscita: usize,
    /// Il BT600 vuole il report `06 01` prima dei saluti.
    sveglia: bool,
}

/// `07 01 01 10 LEN indirizzo 00 00 op gruppo voce [valore]`
fn trama(op: u8, gruppo: u8, voce: u8, valore: u8, indirizzo: u8) -> Vec<u8> {
    let lunghezza = if op == LEGGI { 0x06 } else { 0x07 };
    let mut t = riempi(
        64,
        &[
            0x07, 0x01, 0x01, 0x10, lunghezza, indirizzo, 0, 0, op, gruppo, voce,
        ],
    );
    if op == IMPOSTA {
        t[11] = valore;
    }
    t
}

/// Attende la risposta per (gruppo, voce); `Ok(None)` se la cuffia tace.
fn attendi_risposta(
    hid: &mut dyn Hid,
    op: Option<u8>,
    gruppo: u8,
    voce: u8,
    indirizzo: u8,
    minimo: usize,
) -> Esito<Option<[u8; 64]>> {
    // Restano in mezzo cataloghi ed eventi spontanei.
    let mut r = [0u8; 64];
    for _ in 0..64 {
        let letti = match hid.leggi(&mut r, ATTESA_MS) {
            Ok(n) => n,
            Err(Errore::Timeout) => return Ok(None),
            Err(e) => return Err(e),
        };
        if letti <= 10 {
            continue;
        }
        if r[..4] == [0x07, 0x01, 0x01, 0x10]
            && r[5] == indirizzo
            && r[9] == gruppo
            && r[10] == voce
            && op.is_none_or(|op| r[8] == op)
        {
            if letti < minimo {
                return Err(protocollo("risposta troncata"));
            }
            return Ok(Some(r));
        }
    }
    Err(protocollo("nessuna risposta per l'impostazione"))
}

impl Poly {
    fn invia(&self, hid: &mut dyn Hid, t: &[u8]) -> Esito<()> {
        hid.scrivi(&riempi(self.uscita, t))
    }

    /// Apre le sessioni col ricevitore e con la cuffia.
    fn apri(&self, hid: &mut dyn Hid) -> Esito<Option<()>> {
        if self.sveglia {
            hid.scrivi(&[0x06, 0x01])?;
        }
        for (indirizzo, da) in [(DONGLE, DONGLE), (CUFFIA, DA_CUFFIA)] {
            self.invia(hid, &trama(CIAO, 0x01, 0x02, 0, indirizzo))?;
            if attendi_risposta(hid, Some(CIAO_OK), 0x01, 0x02, da, 11)?.is_none() {
                return Ok(None);
            }
        }
        Ok(Some(()))
    }

    fn imposta(&self, hid: &mut dyn Hid, gruppo: u8, voce: u8, valore: u8) -> Esito<()> {
        self.apri(hid)?.ok_or(Errore::Timeout)?;
        self.invia(hid, &trama(IMPOSTA, gruppo, voce, valore, CUFFIA))?;
        attendi_risposta(hid, None, gruppo, voce, DA_CUFFIA, 11)?
            .map(|_| ())
            .ok_or(Errore::Timeout)
    }
}

impl Driver for Poly {
    fn nome(&self) -> &'static str {
        self.nome
    }
    fn vendor_id(&self) -> u16 {
        0x047f
    }
    fn product_ids(&self) -> &'static [u16] {
        self.pid
    }
    fn capacita(&self) -> &'static [Capacita] {
        use Capacita::*;
        &[Sidetone, Batteria, Luci, MessaggiVocali, LimitatoreVolume]
    }
    fn interfaccia(&self, _capacita: Capacita) -> Interfaccia {
        itf(0xffa2, 0x03, 3)
    }
    fn leggi(&self, hid: &mut dyn Hid, capacita: Capacita) -> Esito<Valore> {
        if capacita != Capacita::Batteria {
            return Err(Errore::NonSupportato);
        }
        if self.apri(hid)?.is_none() {
            return Ok(non_disponibile());
        }
        self.invia(hid, &trama(LEGGI, 0x0a, 0x1a, 0, CUFFIA))?;
        let Some(r) = attendi_risposta(hid, Some(RISPOSTA), 0x0a, 0x1a, DA_CUFFIA, 16)? else {
            return Ok(non_disponibile());
        };
        // livello, numero di livelli (zero compreso), in carica.
        let (livello, quanti) = (u32::from(r[11]), u32::from(r[12]));
        if quanti < 2 {
            return Err(protocollo("risposta batteria inattesa"));
        }
        let percento = (livello * 100 / (quanti - 1)).min(100) as u8;
        Ok(batteria(percento, r[13] != 0))
    }
    fn scrivi(&self, hid: &mut dyn Hid, comando: &Comando) -> Esito<()> {
        match *comando {
            Comando::Sidetone(l) => self.imposta(hid, 0x04, 0x10, discreto(entro_128(l)?, 3)),
            Comando::Luci(accese) => self.imposta(hid, 0x04, 0x09, accese.into()),
            Comando::MessaggiVocali(attivi) => self.imposta(hid, 0x04, 0x11, attivi.into()),
            // Limite di esposizione: 85 dB oppure nessuno.
            Comando::LimitatoreVolume(attivo) => self.imposta(hid, 0x0f, 0x0e, attivo.into()),
            _ => Err(Errore::NonSupportato),
        }
    }
}

pub fn driver() -> Vec<Box<dyn Driver>> {
    vec![
        Box::new(Poly {
            nome: "Plantronics Voyager 8200 UC (BT600)",
            pid: &[0x02ee],
            uscita: 64,
            sveglia: true,
        }),
        Box::new(Poly {
            nome: "Poly Voyager Focus 2 (BT700)",
            pid: &[0x02e6],
            uscita: 504,
            sveglia: false,
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hid::HidFinto;

    const CIAO_DONGLE: [u8; 11] = [7, 1, 1, 0x10, 6, 0, 0, 0, 8, 1, 2];
    const CIAO_CUFFIA: [u8; 11] = [7, 1, 1, 0x10, 6, 2, 0, 0, 8, 1, 2];

    #[test]
    fn sidetone_bt600() {
        let ack = [7, 1, 1, 0x10, 7, 2, 0, 0, 0x0a, 4, 0x10, 2];
        let mut hid = HidFinto::con_risposte(&[&CIAO_DONGLE, &CIAO_CUFFIA, &[0x9b, 1], &ack]);
        driver()[0]
            .scrivi(&mut hid, &Comando::Sidetone(128))
            .unwrap();
        assert_eq!(hid.scritti[0], [0x06, 0x01]);
        assert_eq!(
            hid.scritti[1],
            riempi(64, &[7, 1, 1, 0x10, 7, 0, 0, 0, 1, 1, 2])
        );
        assert_eq!(hid.scritti[2][5], 0x20);
        assert_eq!(
            hid.scritti[3],
            riempi(64, &[7, 1, 1, 0x10, 7, 0x20, 0, 0, 5, 4, 0x10, 2])
        );
    }

    #[test]
    fn batteria_bt700() {
        let risposta = |carica| {
            [
                7, 1, 1, 0x10, 0x0c, 2, 0, 0, 3, 0x0a, 0x1a, 7, 0x0b, carica, 2, 0xee, 1,
            ]
        };
        for carica in [0, 1] {
            let r = risposta(carica);
            let mut hid = HidFinto::con_risposte(&[&CIAO_DONGLE, &CIAO_CUFFIA, &r]);
            let v = driver()[1].leggi(&mut hid, Capacita::Batteria).unwrap();
            assert_eq!(v, batteria(70, carica == 1));
            assert_eq!(hid.scritti.len(), 3);
            assert!(hid.scritti.iter().all(|s| s.len() == 504));
            assert_eq!(hid.scritti[2][4], 0x06);
        }
        // La cuffia spenta non risponde al secondo saluto.
        let mut hid = HidFinto::con_risposte(&[&CIAO_DONGLE]);
        assert_eq!(
            driver()[1].leggi(&mut hid, Capacita::Batteria),
            Ok(non_disponibile())
        );
    }
}
