//! Jabra: GN Protocol (GNP) su report 0x05, via cavo o tramite ricevitore Link.

use super::*;
use crate::dispositivi::{Driver, Interfaccia};
use crate::hid::Hid;
use std::sync::atomic::{AtomicU8, Ordering};

const ATTESA_MS: i32 = 5000;

const LEGGI: u8 = 0x01;
const IMPOSTA: u8 = 0x02;

const STATO: u8 = 0x12;
const BATTERIA: u8 = 0x02;
const OCCUPATO: u8 = 0x08;
const CONFIG: u8 = 0x13;
const INTELLITONE: u8 = 0x01;
const VOCE: u8 = 0x3a;
const SIDETONE: u8 = 0x7c;
const INATTIVITA: u8 = 0x90;

/// Guadagni del sidetone in dB, dal più basso.
const SIDETONE_DB: [i8; 6] = [-9, -6, -3, 0, 3, 6];

struct Jabra {
    nome: &'static str,
    pid: &'static [u16],
    /// 0x04 dietro un ricevitore, 0x08 per la cuffia via USB.
    indirizzo: u8,
    usage: u16,
    sequenza: AtomicU8,
}

impl Jabra {
    /// Invia e attende la risposta; `Ok(None)` se la cuffia è spenta.
    fn richiesta(
        &self,
        hid: &mut dyn Hid,
        tipo: u8,
        cmd: u8,
        sub: u8,
        dati: &[u8],
    ) -> Esito<Option<[u8; 64]>> {
        let seq = self.sequenza.fetch_add(1, Ordering::Relaxed);
        let lunghezza = (tipo << 6) | (6 + dati.len() as u8);
        let mut trama = riempi(64, &[0x05, self.indirizzo, 0x00, seq, lunghezza, cmd, sub]);
        trama[7..7 + dati.len()].copy_from_slice(dati);
        hid.scrivi(&trama)?;

        for _ in 0..16 {
            let mut r = [0u8; 64];
            match hid.leggi(&mut r, ATTESA_MS) {
                Ok(_) => {}
                Err(Errore::Timeout) => return Ok(None),
                Err(e) => return Err(e),
            }
            // Salta eventi spontanei e risposte di richieste precedenti.
            if r[0] != 0x05 || r[4] >> 6 != 0x03 || r[3] != seq {
                continue;
            }
            if r[5] == 0xfe {
                return match r[6] {
                    0xf3..=0xf5 => Ok(None),
                    0xf6 | 0xff => Err(Errore::NonSupportato),
                    _ => Err(protocollo("comando rifiutato (NACK)")),
                };
            }
            return Ok(Some(r));
        }
        Err(protocollo("nessuna risposta al comando"))
    }

    fn imposta(&self, hid: &mut dyn Hid, cmd: u8, sub: u8, dati: &[u8]) -> Esito<()> {
        let r = self
            .richiesta(hid, IMPOSTA, cmd, sub, dati)?
            .ok_or(Errore::Timeout)?;
        if r[5] != 0xff {
            return Err(protocollo("impostazione non confermata"));
        }
        Ok(())
    }

    /// Restituisce (muto, indice del guadagno).
    fn sidetone(&self, hid: &mut dyn Hid) -> Esito<(bool, u8)> {
        let r = self
            .richiesta(hid, LEGGI, CONFIG, SIDETONE, &[])?
            .ok_or(Errore::Timeout)?;
        if lunghezza_dati(&r) < 2 {
            return Err(protocollo("risposta sidetone inattesa"));
        }
        let indice = SIDETONE_DB
            .iter()
            .position(|&db| db == r[8] as i8)
            .ok_or_else(|| protocollo("valore di sidetone non valido"))?;
        Ok((r[7] == 0x01, indice as u8))
    }
}

fn lunghezza_dati(r: &[u8; 64]) -> usize {
    usize::from(r[4] & 0x3f).saturating_sub(6)
}

impl Driver for Jabra {
    fn nome(&self) -> &'static str {
        self.nome
    }
    fn vendor_id(&self) -> u16 {
        0x0b0e
    }
    fn product_ids(&self) -> &'static [u16] {
        self.pid
    }
    fn capacita(&self) -> &'static [Capacita] {
        use Capacita::*;
        &[
            Sidetone,
            Batteria,
            Luci,
            MessaggiVocali,
            TempoInattivita,
            LimitatoreVolume,
        ]
    }
    fn leggibili(&self) -> &'static [Capacita] {
        &[Capacita::Sidetone]
    }
    fn interfaccia(&self, _capacita: Capacita) -> Interfaccia {
        itf(0xff00, self.usage, 3)
    }
    fn minuti_inattivita(&self) -> &'static [u8] {
        // La cuffia conta a passi di 5 minuti.
        &[0, 5, 10, 15, 30, 45, 60, 75, 90]
    }
    fn leggi(&self, hid: &mut dyn Hid, capacita: Capacita) -> Esito<Valore> {
        match capacita {
            Capacita::Batteria => {
                let Some(r) = self.richiesta(hid, LEGGI, STATO, BATTERIA, &[])? else {
                    return Ok(non_disponibile());
                };
                if lunghezza_dati(&r) < 2 {
                    return Err(protocollo("risposta batteria inattesa"));
                }
                Ok(batteria(r[8].min(100), r[7] & 0x01 != 0))
            }
            Capacita::Sidetone => {
                let (muto, indice) = self.sidetone(hid)?;
                let livello = if muto { 0 } else { da_discreto(indice, 6) };
                Ok(Valore::Numero(livello.into()))
            }
            _ => Err(Errore::NonSupportato),
        }
    }
    fn scrivi(&self, hid: &mut dyn Hid, comando: &Comando) -> Esito<()> {
        match *comando {
            Comando::Sidetone(l) => {
                let l = entro_128(l)?;
                // Spegnendo si conserva il guadagno attuale.
                let (_, mut indice) = self.sidetone(hid)?;
                if l != 0 {
                    indice = discreto(l, 6);
                }
                let db = SIDETONE_DB[usize::from(indice)] as u8;
                self.imposta(hid, CONFIG, SIDETONE, &[u8::from(l == 0), db])
            }
            Comando::Luci(accese) => self.imposta(hid, STATO, OCCUPATO, &[accese.into(), 0x00]),
            Comando::MessaggiVocali(voce) => self.imposta(hid, CONFIG, VOCE, &[voce.into()]),
            Comando::TempoInattivita(minuti) => {
                let unita = ((u16::from(minuti) + 2) / 5) as u8;
                self.imposta(hid, CONFIG, INATTIVITA, &[unita])
            }
            Comando::LimitatoreVolume(attivo) => {
                let v = if attivo { 0x03 } else { 0x00 };
                self.imposta(hid, CONFIG, INTELLITONE, &[v])
            }
            _ => Err(Errore::NonSupportato),
        }
    }
}

pub fn driver() -> Vec<Box<dyn Driver>> {
    let jabra = |nome, pid, indirizzo, usage| {
        Box::new(Jabra {
            nome,
            pid,
            indirizzo,
            usage,
            sequenza: AtomicU8::new(0),
        }) as Box<dyn Driver>
    };
    vec![
        jabra(
            "Jabra Evolve2 65 Flex (USB)",
            &[0x2517, 0x2518, 0x2519],
            0x08,
            0x01,
        ),
        jabra(
            "Jabra Evolve3 75 (USB)",
            &[0x2546, 0x2547, 0x2548],
            0x08,
            0x05,
        ),
        jabra(
            "Jabra Link 380",
            &[0x24c7, 0x24c8, 0x24c9, 0x24ca],
            0x04,
            0x01,
        ),
        jabra(
            "Jabra Link 390",
            &[0x2e50, 0x2e51, 0x2e56, 0x2e57],
            0x04,
            0x05,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hid::HidFinto;

    fn link390() -> Box<dyn Driver> {
        driver().pop().unwrap()
    }

    #[test]
    fn batteria_jabra() {
        let leggi = |r: &[u8]| {
            let mut hid = HidFinto::con_risposte(&[r]);
            let v = link390().leggi(&mut hid, Capacita::Batteria).unwrap();
            assert_eq!(hid.scritti[0], riempi(64, &[5, 4, 0, 0, 0x46, 0x12, 0x02]));
            v
        };
        assert_eq!(
            leggi(&[5, 0, 4, 0, 0xc8, 0x12, 2, 0, 80]),
            batteria(80, false)
        );
        assert_eq!(
            leggi(&[5, 0, 4, 0, 0xc8, 0x12, 2, 1, 80]),
            batteria(80, true)
        );
        assert_eq!(leggi(&[5, 0, 1, 0, 0xc6, 0xfe, 0xf3]), non_disponibile());
    }

    #[test]
    fn sidetone_legge_poi_scrive() {
        let mut hid = HidFinto::con_risposte(&[
            &[5, 0, 4, 0, 0xc8, 0x13, 0x7c, 0, 0],
            &[5, 0, 4, 1, 0xc6, 0xff, 0],
        ]);
        link390().scrivi(&mut hid, &Comando::Sidetone(128)).unwrap();
        assert_eq!(
            hid.scritti[1],
            riempi(64, &[5, 4, 0, 1, 0x88, 0x13, 0x7c, 0, 6])
        );
    }

    #[test]
    fn inattivita_a_passi_di_cinque() {
        let mut hid = HidFinto::con_risposte(&[&[5, 0, 8, 0, 0xc6, 0xff, 0]]);
        driver()[0]
            .scrivi(&mut hid, &Comando::TempoInattivita(30))
            .unwrap();
        assert_eq!(
            hid.scritti[0],
            riempi(64, &[5, 8, 0, 0, 0x87, 0x13, 0x90, 6])
        );
    }
}
