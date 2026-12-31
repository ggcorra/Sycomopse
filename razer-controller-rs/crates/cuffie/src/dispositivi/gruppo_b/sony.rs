//! Sony INZONE (H5, H9 II, Buds) e PULSE 3D.

use super::*;
use crate::dispositivi::{Driver, Interfaccia};
use crate::hid::Hid;
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::{Duration, Instant};

const VID: u16 = 0x054c;

// Identificatori di evento del protocollo HCI-su-HID.
const BATTERIA: u8 = 0x04;
const BILANCIAMENTO: u8 = 0x22;
const SIDETONE: u8 = 0x23;
const MICROFONO: u8 = 0x24;
const AMBIENTE: u8 = 0x41;
const TASTO_ANC: u8 = 0x42;
const ANC_AVVIO: u8 = 0x43;
const BT_AVVIO: u8 = 0x63;
const SPEGNIMENTO: u8 = 0x81;
const GUIDA_VOCALE: u8 = 0x84;
const MIC_INSERITO: u8 = 0x8f;

const LEGGI: u8 = 0x01;
const IMPOSTA: u8 = 0x02;

/// Comando HCI `0xFC00` con checksum, indirizzato dal PC alla cuffia.
fn comando_hci(evento: u8, tipo: u8, tid: u16, dati: &[u8]) -> Vec<u8> {
    let n = dati.len();
    let [tl, th] = tid.to_le_bytes();
    let mut t = riempi(
        64,
        &[
            0x02,
            12 + n as u8,
            0x01,
            0x00,
            0xfc,
            8 + n as u8,
            0x96,
            0xc3,
            0x41,
            evento,
            tipo,
            tl,
            th,
        ],
    );
    t[13..13 + n].copy_from_slice(dati);
    t[13 + n] = somma(&t[6..13 + n]);
    t
}

fn somma(dati: &[u8]) -> u8 {
    dati.iter().fold(0u8, |a, &b| a.wrapping_add(b))
}

/// Evento valido per il PC: (evento, tipo, tid, dati).
fn interpreta(r: &[u8; 64]) -> Option<(u8, u8, u16, &[u8])> {
    let n = usize::from(r[1]);
    if r[0] != 0x02
        || !(12..=62).contains(&n)
        || r[2] != 0x04
        || r[3] != 0xff
        || r[5] != 0x00
        || r[6..8] != [0x96, 0xc3]
        || r[8] >> 4 != 0x1
        || somma(&r[5..=n]) != r[n + 1]
    {
        return None;
    }
    let dati = if n > 12 { &r[13..=n] } else { &[] };
    Some((r[9], r[10], u16::from_le_bytes([r[11], r[12]]), dati))
}

#[derive(Clone, Copy, PartialEq)]
enum Modello {
    H5,
    H9II,
}

struct Inzone {
    modello: Modello,
    contatore: AtomicU16,
}

impl Inzone {
    fn nuovo(modello: Modello) -> Self {
        Self {
            modello,
            contatore: AtomicU16::new(0),
        }
    }

    fn scambio(&self, hid: &mut dyn Hid, evento: u8, tipo: u8, dati: &[u8]) -> Esito<Vec<u8>> {
        let mut tid = self
            .contatore
            .fetch_add(1, Ordering::Relaxed)
            .wrapping_add(1);
        // Il TID 1 è usato dalle notifiche spontanee del ricevitore.
        if tid <= 1 {
            tid = 2;
            self.contatore.store(2, Ordering::Relaxed);
        }
        hid.scrivi(&comando_hci(evento, tipo, tid, dati))?;
        let atteso = if tipo == IMPOSTA { 0x20 } else { 0x10 };
        for _ in 0..10 {
            let mut r = [0u8; 64];
            match hid.leggi(&mut r, 500) {
                Ok(_) => {}
                Err(Errore::Timeout) => continue,
                Err(e) => return Err(e),
            }
            if let Some((e, t, id, contenuto)) = interpreta(&r) {
                if e == evento && id == tid && (t == atteso || t == 0xa0) {
                    return Ok(contenuto.to_vec());
                }
            }
        }
        Err(Errore::Timeout)
    }

    fn imposta(&self, hid: &mut dyn Hid, evento: u8, dati: &[u8]) -> Esito<()> {
        self.scambio(hid, evento, IMPOSTA, dati).map(|_| ())
    }
}

/// Primo byte di una risposta di stato: 0xFF vuol dire cuffia spenta.
fn stato_binario(p: &[u8]) -> Esito<bool> {
    match p.first() {
        Some(0) => Ok(false),
        Some(1) => Ok(true),
        Some(0xff) => Err(Errore::Timeout),
        _ => Err(protocollo("stato inatteso")),
    }
}

impl Driver for Inzone {
    fn nome(&self) -> &'static str {
        match self.modello {
            Modello::H5 => "Sony INZONE H5",
            Modello::H9II => "Sony INZONE H9 II",
        }
    }
    fn vendor_id(&self) -> u16 {
        VID
    }
    fn product_ids(&self) -> &'static [u16] {
        match self.modello {
            Modello::H5 => &[0x0ebf],
            Modello::H9II => &[0x0fa8],
        }
    }
    fn capacita(&self) -> &'static [Capacita] {
        use Capacita::*;
        match self.modello {
            Modello::H5 => &[Batteria, Chatmix, Sidetone, VolumeMicrofono],
            Modello::H9II => &[
                Batteria,
                Chatmix,
                Sidetone,
                TempoInattivita,
                MessaggiVocali,
                BluetoothAllAccensione,
                Anc,
                AncAllAvvio,
                AncModalitaPulsante,
                MicrofonoCollegato,
                MicrofonoMuto,
            ],
        }
    }
    fn interfaccia(&self, _capacita: Capacita) -> Interfaccia {
        match self.modello {
            Modello::H5 => itf(0xff04, 0x0002, 0),
            Modello::H9II => itf(0xff04, 0x0001, 5),
        }
    }
    fn minuti_inattivita(&self) -> &'static [u8] {
        &[0, 5, 15, 30, 60, 180]
    }
    fn leggi(&self, hid: &mut dyn Hid, capacita: Capacita) -> Esito<Valore> {
        use Capacita as C;
        if !self.capacita().contains(&capacita) {
            return Err(Errore::NonSupportato);
        }
        match capacita {
            C::Batteria => {
                let p = self.scambio(hid, BATTERIA, LEGGI, &[])?;
                match *p.as_slice() {
                    [_, 0xff, ..] => Ok(non_disponibile()),
                    [carica, l, ..] if l <= 100 => Ok(batteria(l, carica != 0)),
                    _ => Err(protocollo("risposta batteria non valida")),
                }
            }
            C::Chatmix => {
                // 0 = solo gioco, 90 = solo chat.
                let p = self.scambio(hid, BILANCIAMENTO, LEGGI, &[])?;
                match p.first() {
                    Some(0xff) => Err(Errore::Timeout),
                    Some(&b) if b <= 90 => Ok(Valore::Numero(mappa(b.into(), 0, 90, 0, 128))),
                    _ => Err(protocollo("bilanciamento non valido")),
                }
            }
            C::MicrofonoCollegato => {
                // Il byte indica "rimosso", non "inserito".
                let p = self.scambio(hid, MIC_INSERITO, LEGGI, &[])?;
                Ok(Valore::Attivo(!stato_binario(&p)?))
            }
            C::MicrofonoMuto => {
                let p = self.scambio(hid, MICROFONO, LEGGI, &[])?;
                match p.first() {
                    Some(&v) if v <= 1 => Ok(Valore::Attivo(v == 1)),
                    _ => Err(protocollo("stato del microfono non valido")),
                }
            }
            _ => Err(Errore::NonSupportato),
        }
    }
    fn scrivi(&self, hid: &mut dyn Hid, comando: &Comando) -> Esito<()> {
        if !self.capacita().contains(&comando.capacita()) {
            return Err(Errore::NonSupportato);
        }
        match *comando {
            Comando::Sidetone(l) => {
                let v = mappa(entro_128(l)?.into(), 0, 128, 0, 50) as u8;
                self.imposta(hid, SIDETONE, &[v, 0xff])
            }
            Comando::VolumeMicrofono(l) => {
                let v = mappa(entro_128(l)?.into(), 0, 128, 0, 50) as u8;
                self.imposta(hid, MICROFONO, &[0x00, v, 0xff])
            }
            Comando::TempoInattivita(m) => {
                if !self.minuti_inattivita().contains(&m) {
                    return Err(non_valido("0, 5, 15, 30, 60 o 180 minuti"));
                }
                self.imposta(hid, SPEGNIMENTO, &[m, m])
            }
            Comando::MessaggiVocali(a) => self.imposta(hid, GUIDA_VOCALE, &[a.into()]),
            Comando::BluetoothAllAccensione(a) => self.imposta(hid, BT_AVVIO, &[a.into()]),
            Comando::Anc(modo) => {
                massimo(modo, 2)?;
                // Si cambia solo la modalità, conservando livello e focus voce.
                let attuale = self.scambio(hid, AMBIENTE, LEGGI, &[])?;
                let Some(&[_, a, b, c]) = attuale.first_chunk::<4>() else {
                    return Err(protocollo("impostazione ambiente troppo corta"));
                };
                self.imposta(hid, AMBIENTE, &[modo, a, b, c])
            }
            Comando::AncAllAvvio(modo) => self.imposta(hid, ANC_AVVIO, &[massimo(modo, 3)?]),
            Comando::AncModalitaPulsante {
                spenta,
                anc,
                ambiente,
            } => {
                if !(spenta || anc || ambiente) {
                    return Err(non_valido("almeno una modalità ANC"));
                }
                self.imposta(
                    hid,
                    TASTO_ANC,
                    &[spenta.into(), anc.into(), ambiente.into()],
                )
            }
            _ => Err(Errore::NonSupportato),
        }
    }
}

/// INZONE Buds: il ricevitore invia da solo i report di stato.
struct Buds;

impl Driver for Buds {
    fn nome(&self) -> &'static str {
        "Sony INZONE Buds"
    }
    fn vendor_id(&self) -> u16 {
        VID
    }
    fn product_ids(&self) -> &'static [u16] {
        &[0x0ec2]
    }
    fn capacita(&self) -> &'static [Capacita] {
        &[Capacita::Batteria]
    }
    fn leggi(&self, hid: &mut dyn Hid, capacita: Capacita) -> Esito<Valore> {
        if capacita != Capacita::Batteria {
            return Err(Errore::NonSupportato);
        }
        for _ in 0..45 {
            let mut r = [0u8; 64];
            match hid.leggi(&mut r, 5000) {
                Ok(_) => {}
                Err(Errore::Timeout) => continue,
                Err(e) => return Err(e),
            }
            if r[1] == 0x12 && r[2] == 0x04 {
                // Il minore tra auricolare destro e sinistro.
                return Ok(batteria(r[14].min(r[16]), false));
            }
        }
        Err(Errore::Timeout)
    }
}

/// PULSE 3D: notifica solo i cambiamenti con un report 0xB0 di 8 byte.
struct Pulse3d;

#[derive(Default)]
struct StatoPulse {
    visto: bool,
    livello: Option<u8>,
    carica: bool,
    collegata: bool,
}

impl StatoPulse {
    fn registra(&mut self, r: &[u8]) {
        if r.len() < 8 || r[0] != 0xb0 {
            return;
        }
        self.visto = true;
        self.collegata = r[4] & 0x08 != 0;
        match r[3] {
            0x80 => self.carica = true,
            l if l <= 100 => {
                self.carica = false;
                self.livello = Some(l);
            }
            _ => {}
        }
    }
}

impl Driver for Pulse3d {
    fn nome(&self) -> &'static str {
        "Sony PULSE 3D"
    }
    fn vendor_id(&self) -> u16 {
        VID
    }
    fn product_ids(&self) -> &'static [u16] {
        &[0x0d5e]
    }
    fn capacita(&self) -> &'static [Capacita] {
        &[Capacita::Batteria]
    }
    fn interfaccia(&self, _capacita: Capacita) -> Interfaccia {
        itf(0xff01, 0x0020, 3)
    }
    fn leggi(&self, hid: &mut dyn Hid, capacita: Capacita) -> Esito<Valore> {
        if capacita != Capacita::Batteria {
            return Err(Errore::NonSupportato);
        }
        let mut stato = StatoPulse::default();
        let mut r = [0u8; 64];
        // Prima i report già in coda.
        for _ in 0..64 {
            match hid.leggi(&mut r, 50) {
                Ok(n) => stato.registra(&r[..n.min(64)]),
                Err(Errore::Timeout) => break,
                Err(e) => return Err(e),
            }
        }
        let scadenza = Instant::now() + Duration::from_millis(5000);
        while !stato.visto {
            let resta = scadenza
                .saturating_duration_since(Instant::now())
                .as_millis() as i32;
            if resta <= 0 {
                return Err(Errore::Timeout);
            }
            let n = hid.leggi(&mut r, resta)?;
            stato.registra(&r[..n.min(64)]);
        }
        if !stato.collegata {
            return Ok(non_disponibile());
        }
        Ok(Valore::Batteria(crate::modello::Batteria {
            livello: stato.livello,
            stato: if stato.carica {
                StatoBatteria::InCarica
            } else {
                StatoBatteria::InUso
            },
        }))
    }
}

pub fn driver() -> Vec<Box<dyn Driver>> {
    vec![
        Box::new(Inzone::nuovo(Modello::H5)),
        Box::new(Inzone::nuovo(Modello::H9II)),
        Box::new(Buds),
        Box::new(Pulse3d),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hid::HidFinto;

    fn evento(id: u8, tipo: u8, tid: u16, dati: &[u8]) -> Vec<u8> {
        let n = 12 + dati.len();
        let [tl, th] = tid.to_le_bytes();
        let mut r = riempi(
            64,
            &[
                2, n as u8, 4, 0xff, 0, 0, 0x96, 0xc3, 0x14, id, tipo, tl, th,
            ],
        );
        r[13..13 + dati.len()].copy_from_slice(dati);
        r[n + 1] = somma(&r[5..=n]);
        r
    }

    #[test]
    fn inzone_comando_e_batteria() {
        let h5 = Inzone::nuovo(Modello::H5);
        let mut hid = HidFinto::default();
        hid.risposte.push_back(evento(4, 0x10, 2, &[0, 75]));
        assert_eq!(
            h5.leggi(&mut hid, Capacita::Batteria),
            Ok(batteria(75, false))
        );
        // checksum = 0x96+0xc3+0x41+0x04+0x01+0x02 = 0x1a1
        assert_eq!(
            hid.scritti[0],
            riempi(
                64,
                &[2, 12, 1, 0, 0xfc, 8, 0x96, 0xc3, 0x41, 4, 1, 2, 0, 0xa1]
            )
        );
        hid.risposte.push_back(evento(4, 0x10, 3, &[1, 40]));
        assert_eq!(
            h5.leggi(&mut hid, Capacita::Batteria),
            Ok(batteria(40, true))
        );
        hid.risposte.push_back(evento(4, 0x10, 4, &[0, 0xff]));
        assert_eq!(
            h5.leggi(&mut hid, Capacita::Batteria),
            Ok(non_disponibile())
        );
    }

    #[test]
    fn anc_conserva_il_livello() {
        let h9 = Inzone::nuovo(Modello::H9II);
        let mut hid = HidFinto::default();
        hid.risposte
            .push_back(evento(0x41, 0x10, 2, &[1, 0x14, 0xff, 0]));
        hid.risposte.push_back(evento(0x41, 0x20, 3, &[]));
        h9.scrivi(&mut hid, &Comando::Anc(2)).unwrap();
        assert_eq!(hid.scritti[1][13..17], [2, 0x14, 0xff, 0]);
    }

    #[test]
    fn pulse_3d() {
        let leggi = |r: &[&[u8]]| Pulse3d.leggi(&mut HidFinto::con_risposte(r), Capacita::Batteria);
        let a80 = [0xb0, 5, 0x0a, 0x50, 0xef, 0x11, 0x11, 0x64];
        let carica = [0xb0, 5, 0, 0x80, 0xed, 0x58, 0x11, 0x64];
        let spenta = [0xb0, 5, 0x14, 0x28, 0xe1, 0x5b, 0x11, 0x64];
        assert_eq!(leggi(&[&[1, 0, 0, 0, 0], &a80]), Ok(batteria(80, false)));
        assert_eq!(leggi(&[&a80, &carica]), Ok(batteria(80, true)));
        assert_eq!(leggi(&[&spenta]), Ok(non_disponibile()));
    }

    #[test]
    fn inzone_buds() {
        let mut r = [0u8; 64];
        r[..3].copy_from_slice(&[2, 0x12, 4]);
        r[14] = 90;
        r[16] = 80;
        assert_eq!(
            Buds.leggi(&mut HidFinto::con_risposte(&[&r]), Capacita::Batteria),
            Ok(batteria(80, false))
        );
    }
}
