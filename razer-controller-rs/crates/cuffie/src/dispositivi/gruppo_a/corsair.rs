//! Corsair: Void/HS "classiche", ricevitori V2 e Virtuoso (protocollo Bragi).

use super::*;
use Capacita::*;

const CORSAIR: u16 = 0x1b1c;

pub fn driver() -> Vec<Box<dyn Driver>> {
    vec![
        Box::new(Void { hs70: false }),
        Box::new(Void { hs70: true }),
        Box::new(VoidV2),
        Box::new(Virtuoso(Variante::XtWireless)),
        Box::new(Virtuoso(Variante::XtCavo)),
        Box::new(Virtuoso(Variante::Se)),
    ]
}

/// Void, HS60, HS70 e affini. Le HS70 accendono le luci in modo diverso.
struct Void {
    hs70: bool,
}

impl Void {
    /// Report 0x64 con batteria e microfono; `None` se la cuffia è spenta.
    fn stato(hid: &mut dyn Hid) -> Esito<Option<[u8; 5]>> {
        hid.scrivi(&[0xc9, 0x64])?;
        for _ in 0..5 {
            let mut r = [0u8; 5];
            let letti = hid.leggi(&mut r, TIMEOUT)?;
            if letti >= 5 && r[0] == 0x64 {
                return match r[4] {
                    0 => Ok(None),
                    1 | 2 | 4 | 5 => Ok(Some(r)),
                    altro => protocollo(format!("stato batteria sconosciuto: {altro}")),
                };
            }
        }
        Err(Errore::Timeout)
    }

    fn luci(&self, hid: &mut dyn Hid, on: bool) -> Esito<()> {
        if self.hs70 {
            return hid.scrivi(&[0xc8, u8::from(!on), 0x00]);
        }
        hid.scrivi(&[0xc9, 0x65])?;
        let mut serve_modo_hardware = true;
        for _ in 0..3 {
            let mut r = [0u8; 8];
            let letti = match hid.leggi(&mut r, 200) {
                Ok(n) => n,
                Err(Errore::Timeout) => break,
                Err(e) => return Err(e),
            };
            if letti >= 1 && r[0] == 0x65 {
                serve_modo_hardware = !(letti >= 2 && r[1] == 0x00);
                break;
            }
        }
        if serve_modo_hardware {
            hid.scrivi(&[0xc8, 0x00, 0x00])?;
            hid.attendi(400);
        }
        // Registro delle uscite del controller LED LP55231.
        let maschera = if on { 0xff } else { 0x30 };
        hid.scrivi(&riempi(&[0xcb, 0x01, 0x05, maschera], 20))
    }
}

impl Driver for Void {
    fn nome(&self) -> &'static str {
        if self.hs70 {
            "Corsair HS70 Wireless"
        } else {
            "Corsair Headset Device"
        }
    }
    fn vendor_id(&self) -> u16 {
        CORSAIR
    }
    fn product_ids(&self) -> &'static [u16] {
        if self.hs70 {
            &[0x0a38, 0x0a4f]
        } else {
            &[
                0x1b1c, 0x1b27, 0x0a14, 0x0a16, 0x0a17, 0x0a1d, 0x0a1a, 0x1b2a, 0x1b23, 0x1b29, 0x0a55, 0x0a51, 0x0a52,
                0x0a2b, 0x0a75, 0x0a56,
            ]
        }
    }
    fn capacita(&self) -> &'static [Capacita] {
        &[Sidetone, Batteria, SuonoNotifica, Luci, MicrofonoMuto]
    }
    fn interfaccia(&self, capacita: Capacita) -> Interfaccia {
        match capacita {
            Sidetone => interfaccia(0xff00, 0x0001, 0),
            _ => interfaccia(0xffc5, 0x0001, 3),
        }
    }
    fn leggi(&self, hid: &mut dyn Hid, capacita: Capacita) -> Esito<Valore> {
        match capacita {
            Batteria => Ok(match Self::stato(hid)? {
                None => non_disponibile(),
                Some(r) => batteria((r[2] & 0x7f).into(), r[4] == 4 || r[4] == 5),
            }),
            // Il microfono alzato (bit 7) disattiva l'audio.
            MicrofonoMuto => match Self::stato(hid)? {
                None => Err(Errore::Timeout),
                Some(r) => Ok(Valore::Attivo(r[2] & 0x80 != 0)),
            },
            _ => Err(Errore::NonSupportato),
        }
    }
    fn scrivi(&self, hid: &mut dyn Hid, comando: &Comando) -> Esito<()> {
        match *comando {
            Comando::Sidetone(l) => {
                let m = mappa(massimo(l, 128)?.into(), 0, 128, 200, 255) as u8;
                hid.invia_feature(&riempi(&[0xff, 0x0b, 0x00, 0xff, 0x04, 0x0e, 0xff, 0x05, 0x01, 0x04, 0x00, m], 64))
            }
            Comando::SuonoNotifica(id) => hid.scrivi(&[0xca, 0x02, massimo(id, 1)?]),
            Comando::Luci(on) => self.luci(hid, on),
            _ => Err(Errore::NonSupportato),
        }
    }
}

/// Void Wireless V2, Virtuoso Max e HS80 Max.
struct VoidV2;

const RICEVITORE: u8 = 0x08;
const CUFFIA: u8 = 0x09;

fn v2(hid: &mut dyn Hid, dati: &[u8]) -> Esito<()> {
    hid.scrivi(&riempi(dati, 65))
}

/// Scarta i report in coda.
fn svuota(hid: &mut dyn Hid) -> Esito<()> {
    for _ in 0..1000 {
        match ricevi(hid, 64, 5) {
            Ok(_) => hid.attendi(5),
            Err(Errore::Timeout) => break,
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

impl VoidV2 {
    /// Sveglia la cuffia; `false` se non è collegata al ricevitore.
    fn sveglia(hid: &mut dyn Hid) -> bool {
        let prova = |hid: &mut dyn Hid| -> Esito<usize> {
            v2(hid, &[0x00, 0x02, RICEVITORE, 0x02, 0x13])?;
            v2(hid, &[0x00, 0x02, RICEVITORE, 0x02, 0x12])?;
            svuota(hid)?;
            v2(hid, &[0x00, 0x02, CUFFIA, 0x02, 0x12])?;
            Ok(ricevi(hid, 64, TIMEOUT)?.1)
        };
        prova(hid).is_ok_and(|n| n > 0)
    }

    /// Come `sveglia`, ma porta anche in modalità software.
    fn inizializza(hid: &mut dyn Hid) -> Esito<()> {
        let prova = |hid: &mut dyn Hid| -> Esito<usize> {
            v2(hid, &[0x00, 0x02, RICEVITORE, 0x02, 0x13])?;
            v2(hid, &[0x00, 0x02, RICEVITORE, 0x01, 0x03, 0x00, 0x02])?;
            v2(hid, &[0x00, 0x02, RICEVITORE, 0x02, 0x12])?;
            v2(hid, &[0x00, 0x02, CUFFIA, 0x01, 0x03, 0x00, 0x02])?;
            svuota(hid)?;
            v2(hid, &[0x00, 0x02, CUFFIA, 0x02, 0x12])?;
            Ok(ricevi(hid, 64, TIMEOUT)?.1)
        };
        match prova(hid) {
            Ok(n) if n > 0 => Ok(()),
            _ => Err(Errore::Timeout),
        }
    }

    fn muto(hid: &mut dyn Hid) -> Esito<bool> {
        v2(hid, &[0x00, 0x02, CUFFIA, 0x02, 0xa6])?;
        Ok(ricevi(hid, 64, TIMEOUT)?.0[4] == 0x01)
    }

    fn in_carica(hid: &mut dyn Hid) -> bool {
        // Prima si scartano le risposte in ritardo.
        let mut tardive = 0;
        loop {
            match ricevi(hid, 64, 5) {
                Err(Errore::Timeout) => break,
                Ok(_) if tardive < 16 => tardive += 1,
                _ => return false,
            }
        }
        if v2(hid, &[0x00, 0x02, CUFFIA, 0x02, 0x10]).is_err() {
            return false;
        }
        let mut carica = false;
        let mut attesa = 500;
        for _ in 0..16 {
            let (r, letti) = match ricevi(hid, 64, attesa) {
                Ok(v) => v,
                Err(e) => return carica && e == Errore::Timeout,
            };
            attesa = 50;
            if letti < 6 || r[..4] != [0x01, 0x01, 0x02, 0x00] || r[5] != 0 {
                continue;
            }
            match r[4] {
                0x02 => return false,
                0x01 => carica = true,
                _ => {}
            }
        }
        false
    }

    fn batteria(hid: &mut dyn Hid) -> Esito<Valore> {
        if !Self::sveglia(hid) {
            return Ok(non_disponibile());
        }
        svuota(hid)?;
        let mut grezzo = 0;
        // Una richiesta più tre tentativi se il valore non è plausibile.
        for _ in 0..4 {
            v2(hid, &[0x00, 0x02, CUFFIA, 0x02, 0x0f])?;
            let (r, letti) = ricevi(hid, 64, TIMEOUT)?;
            grezzo = if letti < 6 { 0 } else { u16::from_le_bytes([r[4], r[5]]) };
            if (10..=1000).contains(&grezzo) {
                break;
            }
        }
        if !(10..=1000).contains(&grezzo) {
            return Ok(non_disponibile());
        }
        Ok(batteria((grezzo / 10).into(), Self::in_carica(hid)))
    }
}

/// Arrotonda al multiplo di 10 più vicino (`round_to_multiples`).
fn a_decine(n: u16) -> u16 {
    (n + 5) / 10 * 10
}

impl Driver for VoidV2 {
    fn nome(&self) -> &'static str {
        "Corsair Wireless V2 Headset Device"
    }
    fn vendor_id(&self) -> u16 {
        CORSAIR
    }
    fn product_ids(&self) -> &'static [u16] {
        &[0x2a08, 0x2a02, 0x0a97]
    }
    fn capacita(&self) -> &'static [Capacita] {
        &[Sidetone, Batteria, TempoInattivita, MicrofonoMuto]
    }
    fn interfaccia(&self, _capacita: Capacita) -> Interfaccia {
        interfaccia(0, 0, 4)
    }
    fn leggi(&self, hid: &mut dyn Hid, capacita: Capacita) -> Esito<Valore> {
        match capacita {
            Batteria => Self::batteria(hid),
            MicrofonoMuto => {
                if !Self::sveglia(hid) {
                    return Err(Errore::Timeout);
                }
                svuota(hid)?;
                Ok(Valore::Attivo(Self::muto(hid)?))
            }
            _ => Err(Errore::NonSupportato),
        }
    }
    fn scrivi(&self, hid: &mut dyn Hid, comando: &Comando) -> Esito<()> {
        match *comando {
            Comando::Sidetone(l) => {
                let v = a_decine(mappa(massimo(l, 128)?.into(), 0, 128, 0, 1000) as u16);
                let [basso, alto] = v.to_le_bytes();
                Self::inizializza(hid)?;
                let spento = u8::from(l == 0);
                v2(hid, &[0x00, 0x02, CUFFIA, 0x01, 0xd1, 0x00, spento])?;
                v2(hid, &[0x00, 0x02, CUFFIA, 0x01, 0x46, 0x00, spento])?;
                v2(hid, &[0x00, 0x02, CUFFIA, 0x01, 0x47, 0x00, basso, alto])
            }
            Comando::TempoInattivita(m) => {
                let minuti = m.min(90);
                Self::inizializza(hid)?;
                v2(hid, &[0x00, 0x02, CUFFIA, 0x01, 0x0d, 0x00, u8::from(minuti > 0)])?;
                if minuti > 0 {
                    let mut d = vec![0x00, 0x02, CUFFIA, 0x01, 0x0e, 0x00];
                    d.extend((u32::from(minuti) * 60_000).to_le_bytes());
                    v2(hid, &d)?;
                }
                Ok(())
            }
            _ => Err(Errore::NonSupportato),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Variante {
    XtWireless,
    XtCavo,
    /// SE, con ricevitore o via cavo: solo batteria, spegnimento e luci.
    Se,
}

struct Virtuoso(Variante);

const SE_STESSO: u8 = 0x08;
const BRAGI_SCRIVI: u8 = 0x01;
const BRAGI_LEGGI: u8 = 0x02;

/// Una transazione Bragi; `Errore::Timeout` = cuffia non collegata.
fn transazione(hid: &mut dyn Hid, richiesta: &[u8], attesa: i32) -> Esito<Vec<u8>> {
    let (destinazione, comando) = (richiesta[1], richiesta[2]);
    for _ in 0..32 {
        match ricevi(hid, 64, 0) {
            Ok(_) => {}
            Err(Errore::Timeout) => break,
            Err(e) => return Err(e),
        }
    }
    hid.scrivi(&riempi(richiesta, 64))?;
    let mittente = u8::from(destinazione != SE_STESSO);
    for _ in 0..8 {
        let (r, _) = ricevi(hid, 64, attesa)?;
        if r[0] == 0x01 && r[1] == mittente && r[2] == comando {
            return Ok(r);
        }
    }
    protocollo("nessuna risposta al comando")
}

/// `Ok(None)`: proprietà non supportata dal firmware.
fn leggi_proprieta(hid: &mut dyn Hid, dest: u8, proprieta: u8, attesa: i32) -> Esito<Option<u32>> {
    let r = transazione(hid, &[0x02, dest, BRAGI_LEGGI, proprieta], attesa)?;
    match r[3] {
        0x00 => Ok(Some(u32::from_le_bytes([r[4], r[5], r[6], r[7]]))),
        0x05 => Ok(None),
        stato => protocollo(format!("lettura fallita con stato {stato:#04x}")),
    }
}

fn scrivi_proprieta(hid: &mut dyn Hid, dest: u8, proprieta: u8, valore: u32) -> Esito<()> {
    let mut richiesta = vec![0x02, dest, BRAGI_SCRIVI, proprieta, 0x00];
    richiesta.extend(valore.to_le_bytes());
    let r = transazione(hid, &richiesta, TIMEOUT)?;
    if r[3] != 0 {
        return protocollo(format!("scrittura rifiutata con stato {:#04x}", r[3]));
    }
    Ok(())
}

impl Virtuoso {
    /// Trova a chi parlare leggendo la batteria; restituisce anche il livello.
    fn destinazione(&self, hid: &mut dyn Hid) -> Esito<(u8, u32)> {
        let ordine = if self.0 == Variante::XtCavo { [SE_STESSO, CUFFIA] } else { [CUFFIA, SE_STESSO] };
        let mut errore_protocollo = None;
        for candidato in ordine {
            match leggi_proprieta(hid, candidato, 0x0f, 300) {
                Ok(Some(livello)) => return Ok((candidato, livello)),
                Ok(None) | Err(Errore::Timeout) => {}
                Err(e @ Errore::Protocollo(_)) => errore_protocollo = errore_protocollo.or(Some(e)),
                Err(e) => return Err(e),
            }
        }
        Err(errore_protocollo.unwrap_or(Errore::Timeout))
    }

    /// Esegue le scritture in modalità software e poi torna a quella hardware.
    fn in_software(&self, hid: &mut dyn Hid, scritture: &[(u8, u32)]) -> Esito<()> {
        let (dest, _) = self.destinazione(hid)?;
        scrivi_proprieta(hid, dest, 0x03, 2)?;
        let esito = scritture.iter().try_for_each(|&(p, v)| scrivi_proprieta(hid, dest, p, v));
        let _ = scrivi_proprieta(hid, dest, 0x03, 1);
        esito
    }
}

impl Driver for Virtuoso {
    fn nome(&self) -> &'static str {
        "Corsair Virtuoso XT/SE"
    }
    fn vendor_id(&self) -> u16 {
        CORSAIR
    }
    fn product_ids(&self) -> &'static [u16] {
        match self.0 {
            Variante::XtWireless => &[0x0a64],
            Variante::XtCavo => &[0x0a62],
            Variante::Se => &[0x0a3e, 0x0a3d],
        }
    }
    fn capacita(&self) -> &'static [Capacita] {
        match self.0 {
            Variante::Se => &[Batteria, TempoInattivita, Luci],
            _ => &[Batteria, TempoInattivita, Luci, Sidetone],
        }
    }
    fn interfaccia(&self, _capacita: Capacita) -> Interfaccia {
        interfaccia(0xff42, 0x0001, 3)
    }
    fn leggi(&self, hid: &mut dyn Hid, capacita: Capacita) -> Esito<Valore> {
        if capacita != Batteria {
            return Err(Errore::NonSupportato);
        }
        let (dest, livello) = match self.destinazione(hid) {
            Err(Errore::Timeout) => return Ok(non_disponibile()),
            altro => altro?,
        };
        if livello > 1000 {
            return protocollo(format!("livello batteria fuori intervallo: {livello}"));
        }
        let carica = leggi_proprieta(hid, dest, 0x10, TIMEOUT) == Ok(Some(1));
        Ok(batteria((livello / 10) as i32, carica))
    }
    fn scrivi(&self, hid: &mut dyn Hid, comando: &Comando) -> Esito<()> {
        if !self.capacita().contains(&comando.capacita()) {
            return Err(Errore::NonSupportato);
        }
        match *comando {
            Comando::Sidetone(l) => {
                let v = a_decine(mappa(massimo(l, 128)?.into(), 0, 128, 0, 1000) as u16);
                let scritture = [(0x46, u32::from(l > 0)), (0x47, u32::from(v))];
                self.in_software(hid, &scritture[..if l > 0 { 2 } else { 1 }])
            }
            Comando::TempoInattivita(m) => {
                let minuti = m.min(90);
                let scritture = [(0x0d, u32::from(minuti > 0)), (0x0e, u32::from(minuti) * 60_000)];
                self.in_software(hid, &scritture[..if minuti > 0 { 2 } else { 1 }])
            }
            Comando::Luci(on) => self.in_software(hid, &[(0x02, if on { 1000 } else { 0 })]),
            _ => Err(Errore::NonSupportato),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::prove::{atteso, Rispondi};
    use super::*;
    use crate::hid::HidFinto;

    #[test]
    fn void_comandi() {
        let d = Void { hs70: false };
        let mut hid = HidFinto::default();
        d.scrivi(&mut hid, &Comando::Sidetone(128)).unwrap();
        assert_eq!(hid.feature, [atteso(&[0xff, 0x0b, 0, 0xff, 4, 0x0e, 0xff, 5, 1, 4, 0, 255], 64)]);
        d.scrivi(&mut hid, &Comando::SuonoNotifica(1)).unwrap();
        d.scrivi(&mut hid, &Comando::Luci(false)).unwrap();
        assert_eq!(hid.scritti[0], [0xca, 2, 1]);
        assert_eq!(hid.scritti[1..3], [vec![0xc9, 0x65], vec![0xc8, 0, 0]]);
        assert_eq!(hid.scritti[3], atteso(&[0xcb, 1, 5, 0x30], 20));
        let mut hid = HidFinto::default();
        Void { hs70: true }.scrivi(&mut hid, &Comando::Luci(true)).unwrap();
        assert_eq!(hid.scritti, [[0xc8, 0, 0]]);
    }

    #[test]
    fn void_batteria() {
        let leggi = |r: &[u8], c| Void { hs70: false }.leggi(&mut HidFinto::con_risposte(&[r]), c);
        assert_eq!(leggi(&[0x64, 0, 0x80 | 77, 0, 1], Batteria), Ok(batteria(77, false)));
        assert_eq!(leggi(&[0x64, 0, 0x80 | 77, 0, 1], MicrofonoMuto), Ok(Valore::Attivo(true)));
        assert_eq!(leggi(&[0x64, 0, 50, 0, 5], Batteria), Ok(batteria(50, true)));
        assert_eq!(leggi(&[0x64, 0, 0, 0, 0], Batteria), Ok(non_disponibile()));
    }

    fn finto_v2(carica: u8) -> Rispondi<impl FnMut(&[u8]) -> Vec<Vec<u8>>> {
        Rispondi::new(move |d: &[u8]| match (d[2], d[3], d[4]) {
            (CUFFIA, 0x02, 0x12) => vec![vec![0x01, 0x01, 0x02, 0x00]],
            (CUFFIA, 0x02, 0x0f) => vec![vec![0x01, 0x01, 0x02, 0x00, 0xee, 0x02]],
            (CUFFIA, 0x02, 0x10) => vec![vec![0x01, 0x01, 0x02, 0x00, carica, 0x00]],
            _ => vec![],
        })
    }

    #[test]
    fn void_v2_batteria_e_comandi() {
        assert_eq!(VoidV2.leggi(&mut finto_v2(2), Batteria), Ok(batteria(75, false)));
        assert_eq!(VoidV2.leggi(&mut finto_v2(1), Batteria), Ok(batteria(75, true)));
        assert_eq!(VoidV2.leggi(&mut HidFinto::default(), Batteria), Ok(non_disponibile()));

        let mut hid = finto_v2(2);
        VoidV2.scrivi(&mut hid, &Comando::Sidetone(64)).unwrap();
        let ultimi = &hid.hid.scritti[hid.hid.scritti.len() - 3..];
        assert_eq!(ultimi[0], atteso(&[0, 2, 9, 1, 0xd1], 65));
        assert_eq!(ultimi[2], atteso(&[0, 2, 9, 1, 0x47, 0, 0xf4, 0x01], 65));

        let mut hid = finto_v2(2);
        VoidV2.scrivi(&mut hid, &Comando::TempoInattivita(1)).unwrap();
        assert_eq!(*hid.hid.scritti.last().unwrap(), atteso(&[0, 2, 9, 1, 0x0e, 0, 0x60, 0xea], 65));
    }

    fn finto_virtuoso() -> Rispondi<impl FnMut(&[u8]) -> Vec<Vec<u8>>> {
        Rispondi::new(|d: &[u8]| {
            let (dest, comando, prop) = (d[1], d[2], d[3]);
            let valore: u32 = match prop {
                0x0f => 830,
                0x10 => 1,
                _ => 0,
            };
            let mut r = vec![0x01, u8::from(dest != 8), comando, 0x00];
            r.extend(valore.to_le_bytes());
            vec![r]
        })
    }

    #[test]
    fn virtuoso() {
        let d = Virtuoso(Variante::XtWireless);
        assert_eq!(d.leggi(&mut finto_virtuoso(), Batteria), Ok(batteria(83, true)));
        assert_eq!(d.leggi(&mut HidFinto::default(), Batteria), Ok(non_disponibile()));

        let mut hid = finto_virtuoso();
        d.scrivi(&mut hid, &Comando::Sidetone(128)).unwrap();
        assert_eq!(
            hid.hid.scritti,
            [
                atteso(&[2, 9, 2, 0x0f], 64),
                atteso(&[2, 9, 1, 3, 0, 2], 64),
                atteso(&[2, 9, 1, 0x46, 0, 1], 64),
                atteso(&[2, 9, 1, 0x47, 0, 0xe8, 3], 64),
                atteso(&[2, 9, 1, 3, 0, 1], 64),
            ]
        );
        let mut hid = finto_virtuoso();
        Virtuoso(Variante::XtCavo).scrivi(&mut hid, &Comando::Luci(true)).unwrap();
        assert_eq!(hid.hid.scritti[2], atteso(&[2, 8, 1, 2, 0, 0xe8, 3], 64));
    }
}
