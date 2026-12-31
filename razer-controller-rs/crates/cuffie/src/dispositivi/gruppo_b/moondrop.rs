//! Moondrop GM01 Pro: report 0x4B.

use super::*;
use crate::dispositivi::{Driver, Interfaccia};
use crate::hid::Hid;
use std::time::{Duration, Instant};

const COLLEGAMENTO: u8 = 0x31;
const BATTERIA: u8 = 0x27;
const LED: u8 = 0x28;
const AVVISI: u8 = 0x2b;

const LETTURA: u8 = 0x80;
const SCRITTURA: u8 = 0x01;

fn lunghezza(cmd: u8) -> u8 {
    match cmd {
        BATTERIA => 6,
        AVVISI => 3,
        _ => 1,
    }
}

fn invia(hid: &mut dyn Hid, tipo: u8, cmd: u8, dati: &[u8]) -> Esito<()> {
    // Almeno 50 ms tra un messaggio e l'altro.
    hid.attendi(50);
    let mut t = riempi(64, &[0x4b, tipo, cmd, dati.len() as u8]);
    t[4..4 + dati.len()].copy_from_slice(dati);
    hid.scrivi(&t)
}

fn ricevi(hid: &mut dyn Hid, cmd: u8) -> Esito<[u8; 64]> {
    let scadenza = Instant::now() + Duration::from_millis(5000);
    loop {
        let resta = scadenza
            .saturating_duration_since(Instant::now())
            .as_millis() as i32;
        if resta <= 0 {
            return Err(Errore::Timeout);
        }
        let mut r = [0u8; 64];
        if hid.leggi(&mut r, resta)? != 64 || r[..3] != [0x4b, LETTURA, cmd] {
            continue;
        }
        if r[3] != lunghezza(cmd) {
            return Err(protocollo("lunghezza dei dati inattesa"));
        }
        return Ok(r);
    }
}

/// Legge un'impostazione; `Ok(None)` se la cuffia non è collegata.
fn leggi_impostazione(hid: &mut dyn Hid, cmd: u8) -> Esito<Option<[u8; 64]>> {
    invia(hid, LETTURA, COLLEGAMENTO, &[])?;
    if ricevi(hid, COLLEGAMENTO)?[4] == 0 {
        return Ok(None);
    }
    invia(hid, LETTURA, cmd, &[])?;
    ricevi(hid, cmd).map(Some)
}

/// Scrive e rilegge per verificare.
fn scrivi_impostazione(hid: &mut dyn Hid, cmd: u8, dati: &[u8]) -> Esito<()> {
    invia(hid, LETTURA, COLLEGAMENTO, &[])?;
    if ricevi(hid, COLLEGAMENTO)?[4] == 0 {
        return Err(Errore::Timeout);
    }
    invia(hid, SCRITTURA, cmd, dati)?;
    let r = leggi_impostazione(hid, cmd)?.ok_or(Errore::Timeout)?;
    if &r[4..4 + dati.len()] != dati {
        return Err(protocollo("scrittura non riuscita"));
    }
    Ok(())
}

struct Gm01Pro;

impl Driver for Gm01Pro {
    fn nome(&self) -> &'static str {
        "Moondrop GM01 Pro"
    }
    fn vendor_id(&self) -> u16 {
        0x35d8
    }
    fn product_ids(&self) -> &'static [u16] {
        &[0x0133]
    }
    fn capacita(&self) -> &'static [Capacita] {
        use Capacita::*;
        &[Batteria, Luci, MessaggiVocali]
    }
    fn interfaccia(&self, _capacita: Capacita) -> Interfaccia {
        itf(0x000c, 0x0001, 3)
    }
    fn leggi(&self, hid: &mut dyn Hid, capacita: Capacita) -> Esito<Valore> {
        if capacita != Capacita::Batteria {
            return Err(Errore::NonSupportato);
        }
        // Lo stato di carica non è comunicato.
        match leggi_impostazione(hid, BATTERIA)? {
            None => Ok(non_disponibile()),
            Some(r) if r[9] <= 100 => Ok(batteria(r[9], false)),
            Some(_) => Err(protocollo("batteria oltre il 100%")),
        }
    }
    fn scrivi(&self, hid: &mut dyn Hid, comando: &Comando) -> Esito<()> {
        match *comando {
            Comando::Luci(accese) => scrivi_impostazione(hid, LED, &[accese.into()]),
            Comando::MessaggiVocali(attivi) => {
                // Si conservano volume e voce degli avvisi.
                let r = leggi_impostazione(hid, AVVISI)?.ok_or(Errore::Timeout)?;
                scrivi_impostazione(hid, AVVISI, &[attivi.into(), r[5], r[6]])
            }
            _ => Err(Errore::NonSupportato),
        }
    }
}

pub fn driver() -> Vec<Box<dyn Driver>> {
    vec![Box::new(Gm01Pro)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hid::HidFinto;

    fn r(dati: &[u8]) -> Vec<u8> {
        riempi(64, dati)
    }

    #[test]
    fn batteria_gm01() {
        let su = r(&[0x4b, 0x80, 0x31, 1, 1]);
        let livello = r(&[0x4b, 0x80, 0x27, 6, 0, 0, 0, 0, 1, 0x32]);
        let mut hid = HidFinto::con_risposte(&[&su, &livello]);
        assert_eq!(
            Gm01Pro.leggi(&mut hid, Capacita::Batteria),
            Ok(batteria(50, false))
        );
        assert_eq!(
            hid.scritti,
            [r(&[0x4b, 0x80, 0x31]), r(&[0x4b, 0x80, 0x27])]
        );

        let giu = r(&[0x4b, 0x80, 0x31, 1, 0]);
        let v = Gm01Pro.leggi(&mut HidFinto::con_risposte(&[&giu]), Capacita::Batteria);
        assert_eq!(v, Ok(non_disponibile()));
    }

    #[test]
    fn luci_gm01() {
        let su = r(&[0x4b, 0x80, 0x31, 1, 1]);
        let led = r(&[0x4b, 0x80, 0x28, 1, 1]);
        let mut hid = HidFinto::con_risposte(&[&su, &su, &led]);
        Gm01Pro.scrivi(&mut hid, &Comando::Luci(true)).unwrap();
        assert_eq!(hid.scritti[1], r(&[0x4b, 0x01, 0x28, 1, 1]));
        assert_eq!(hid.scritti.len(), 4);
    }
}
