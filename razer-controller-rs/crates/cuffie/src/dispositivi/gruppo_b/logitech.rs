//! Logitech HID++ (G432, G533, G535, G633/G933, G PRO), G930 e Zone Wired.

use super::*;
use crate::dispositivi::{Driver, Interfaccia};
use crate::hid::Hid;

const VID: u16 = 0x046d;
const ATTESA_MS: i32 = 5000;

/// Messaggio HID++ lungo: `11 ff <comando>`, 20 byte.
fn lungo(comando: &[u8]) -> Vec<u8> {
    let mut dati = riempi(20, &[0x11, 0xff]);
    dati[2..2 + comando.len()].copy_from_slice(comando);
    dati
}

/// Invia un comando e legge la risposta; `None` se la cuffia è spenta.
fn richiesta(hid: &mut dyn Hid, comando: &[u8], risposta: &mut [u8]) -> Esito<Option<()>> {
    hid.scrivi(&lungo(comando))?;
    hid.leggi(risposta, ATTESA_MS)?;
    Ok((risposta[2] != 0xff).then_some(()))
}

/// `spline_battery_level`: `curva` è in ordine di tensione decrescente.
fn percentuale(curva: &[(u16, u8)], tensione: u16) -> u8 {
    for (i, &(v, p)) in curva.iter().enumerate() {
        if tensione >= v {
            return p;
        }
        if let Some(&(v2, p2)) = curva.get(i + 1) {
            if tensione >= v2 {
                let frazione = f32::from(tensione - v2) / f32::from(v - v2);
                return p2 + (frazione * f32::from(p - p2)) as u8;
            }
        }
    }
    0
}

type Curva = &'static [(u16, u8)];

const G533: Curva = &[
    (4200, 100),
    (3850, 50),
    (3790, 30),
    (3750, 20),
    (3680, 5),
    (3330, 0),
];
const G535: Curva = &[
    (4175, 100),
    (3817, 50),
    (3766, 30),
    (3730, 20),
    (3664, 5),
    (3310, 0),
];
const G633: Curva = &[
    (4100, 100),
    (3950, 80),
    (3850, 60),
    (3750, 40),
    (3650, 20),
    (3500, 10),
    (3300, 5),
    (3150, 0),
];
const GPRO: Curva = &[
    (4150, 100),
    (3830, 50),
    (3780, 30),
    (3740, 20),
    (3670, 5),
    (3320, 0),
];

fn leggi_batteria(hid: &mut dyn Hid, comando: [u8; 2], curva: Curva) -> Esito<Valore> {
    let mut r = [0u8; 7];
    if richiesta(hid, &comando, &mut r)?.is_none() {
        return Ok(non_disponibile());
    }
    let tensione = u16::from_be_bytes([r[4], r[5]]);
    if curva.last().is_some_and(|&(minima, _)| tensione < minima) {
        return Ok(non_disponibile());
    }
    Ok(batteria(percentuale(curva, tensione), r[6] == 0x03))
}

#[derive(Clone, Copy, PartialEq)]
enum Modello {
    G432,
    G533,
    G535,
    G633,
    GPro,
}

struct Hidpp {
    modello: Modello,
    nome: &'static str,
    pid: &'static [u16],
}

impl Driver for Hidpp {
    fn nome(&self) -> &'static str {
        self.nome
    }
    fn vendor_id(&self) -> u16 {
        VID
    }
    fn product_ids(&self) -> &'static [u16] {
        self.pid
    }
    fn capacita(&self) -> &'static [Capacita] {
        use Capacita::*;
        match self.modello {
            Modello::G432 => &[Sidetone],
            Modello::G633 => &[Sidetone, Batteria, Luci],
            _ => &[Sidetone, Batteria, TempoInattivita],
        }
    }
    fn interfaccia(&self, capacita: Capacita) -> Interfaccia {
        use Capacita::*;
        match (self.modello, capacita) {
            (Modello::G533, Sidetone) => itf(0xff00, 0x1, 3),
            (Modello::G533, Batteria) => itf(0xff43, 0x202, 3),
            (Modello::G533, TempoInattivita) => itf(0xff43, 0x202, 0),
            (Modello::G535, _) => itf(0xc, 0x1, 3),
            (Modello::G633, _) => itf(0xff43, 0x202, 0),
            (Modello::GPro, Batteria | TempoInattivita) => itf(0xff43, 0x202, 0),
            _ => Interfaccia::default(),
        }
    }
    fn minuti_inattivita(&self) -> &'static [u8] {
        match self.modello {
            Modello::G535 => &[0, 1, 2, 5, 10, 15, 30],
            _ => &[0, 1, 5, 10, 15, 30, 45, 60, 75, 90],
        }
    }
    fn leggi(&self, hid: &mut dyn Hid, capacita: Capacita) -> Esito<Valore> {
        let (comando, curva) = match self.modello {
            Modello::G533 => ([0x07, 0x01], G533),
            Modello::G535 => ([0x05, 0x0d], G535),
            Modello::G633 => ([0x08, 0x0a], G633),
            Modello::GPro => ([0x06, 0x0d], GPRO),
            Modello::G432 => return Err(Errore::NonSupportato),
        };
        match capacita {
            Capacita::Batteria => leggi_batteria(hid, comando, curva),
            _ => Err(Errore::NonSupportato),
        }
    }
    fn scrivi(&self, hid: &mut dyn Hid, comando: &Comando) -> Esito<()> {
        match *comando {
            Comando::Sidetone(livello) => {
                let livello = i32::from(entro_128(livello)?);
                let percento = mappa(livello, 0, 128, 0, 100) as u8;
                match self.modello {
                    Modello::G432 => hid.scrivi(&lungo(&[0x05, 0x1e, percento])),
                    Modello::GPro => hid.scrivi(&lungo(&[0x05, 0x1a, percento])),
                    Modello::G633 => hid.scrivi(&lungo(&[0x07, 0x1a, livello.min(100) as u8])),
                    Modello::G533 => {
                        let v = mappa(livello, 0, 128, 200, 255) as u8;
                        hid.scrivi(&lungo(&[0x04, 0x0e, 0xff, 0x05, 0x01, 0x04, 0x00, v]))
                    }
                    Modello::G535 => confermato(hid, &[0x04, 0x1d, percento]),
                }
            }
            Comando::TempoInattivita(minuti) => match self.modello {
                Modello::G533 | Modello::GPro => {
                    let mut r = [0u8; 7];
                    richiesta(hid, &[0x07, 0x21, minuti], &mut r)?.ok_or(Errore::Timeout)
                }
                Modello::G535 => {
                    // Valori ammessi: si arrotonda al successivo, fino a 30.
                    let valido = [0, 1, 2, 5, 10, 15]
                        .into_iter()
                        .find(|&v| minuti <= v)
                        .unwrap_or(30);
                    confermato(hid, &[0x05, 0x2d, valido])
                }
                _ => Err(Errore::NonSupportato),
            },
            Comando::Luci(accese) if self.modello == Modello::G633 => {
                let modo = if accese { 0x02 } else { 0x00 };
                // Prima le strisce laterali (zona 1), poi il logo (zona 0).
                let zona = |z| {
                    lungo(&[
                        0x04, 0x3c, z, modo, 0x00, 0xb6, 0xff, 0x0f, 0xa0, 0x00, 0x64, 0x00, 0x00,
                        0x00,
                    ])
                };
                hid.scrivi(&zona(0x01))?;
                hid.attendi(1);
                hid.scrivi(&zona(0x00))
            }
            _ => Err(Errore::NonSupportato),
        }
    }
}

/// G535: la risposta deve ripetere il valore nel byte 4.
fn confermato(hid: &mut dyn Hid, comando: &[u8; 3]) -> Esito<()> {
    let mut r = [0u8; 20];
    richiesta(hid, comando, &mut r)?.ok_or(Errore::Timeout)?;
    if r[4] != comando[2] {
        return Err(protocollo("il G535 non ha confermato il valore"));
    }
    Ok(())
}

/// G930: protocollo precedente a HID++, a feature report di 64 byte.
struct G930;

impl Driver for G930 {
    fn nome(&self) -> &'static str {
        "Logitech G930"
    }
    fn vendor_id(&self) -> u16 {
        VID
    }
    fn product_ids(&self) -> &'static [u16] {
        &[0x0a1f]
    }
    fn capacita(&self) -> &'static [Capacita] {
        &[Capacita::Sidetone, Capacita::Batteria]
    }
    fn interfaccia(&self, _capacita: Capacita) -> Interfaccia {
        itf(0xff00, 0x1, 0)
    }
    fn leggi(&self, hid: &mut dyn Hid, capacita: Capacita) -> Esito<Valore> {
        if capacita != Capacita::Batteria {
            return Err(Errore::NonSupportato);
        }
        let mut buf = riempi(
            64,
            &[
                0xff, 0x09, 0x00, 0xfd, 0xf4, 0x10, 0x05, 0xb1, 0xbf, 0xa0, 0x04,
            ],
        );
        hid.invia_feature(&buf)?;
        // Il protocollo richiede tre letture distanziate.
        for i in 0..3 {
            hid.leggi_feature(&mut buf)?;
            if i < 2 {
                hid.attendi(100);
            }
        }
        Ok(batteria(
            mappa(i32::from(buf[13]), 44, 91, 0, 100) as u8,
            false,
        ))
    }
    fn scrivi(&self, hid: &mut dyn Hid, comando: &Comando) -> Esito<()> {
        match *comando {
            Comando::Sidetone(livello) => hid.invia_feature(&riempi(
                64,
                &[
                    0xff,
                    0x0a,
                    0x00,
                    0xff,
                    0xf4,
                    0x10,
                    0x05,
                    0xda,
                    0x8f,
                    0xf2,
                    0x01,
                    entro_128(livello)?,
                ],
            )),
            _ => Err(Errore::NonSupportato),
        }
    }
}

struct ZoneWired;

impl Driver for ZoneWired {
    fn nome(&self) -> &'static str {
        "Logitech Zone Wired/Zone 750"
    }
    fn vendor_id(&self) -> u16 {
        VID
    }
    fn product_ids(&self) -> &'static [u16] {
        &[0x0aad, 0x0ade]
    }
    fn capacita(&self) -> &'static [Capacita] {
        use Capacita::*;
        &[Sidetone, MessaggiVocali, RuotaPerMuto]
    }
    fn scrivi(&self, hid: &mut dyn Hid, comando: &Comando) -> Esito<()> {
        let (a, b, valore) = match *comando {
            Comando::Sidetone(l) => {
                let v = mappa(i32::from(entro_128(l)?), 0, 128, 0, 10) as u8;
                (0x04, 0x3d, v)
            }
            Comando::MessaggiVocali(attivi) => (0x05, 0x3d, u8::from(attivi)),
            Comando::RuotaPerMuto(attiva) => (0x05, 0x6d, u8::from(attiva)),
            _ => return Err(Errore::NonSupportato),
        };
        hid.invia_feature(&riempi(20, &[0x22, 0xf1, 0x04, 0x00, a, b, valore]))
    }
}

pub fn driver() -> Vec<Box<dyn Driver>> {
    let hidpp = |modello, nome, pid| Box::new(Hidpp { modello, nome, pid }) as Box<dyn Driver>;
    vec![
        hidpp(
            Modello::G432,
            "Logitech G431/G432/G433",
            &[0x0a9b, 0x0a9c, 0x0a6d],
        ),
        hidpp(Modello::G533, "Logitech G533", &[0x0a66]),
        hidpp(Modello::G535, "Logitech G535", &[0x0ac4]),
        hidpp(
            Modello::G633,
            "Logitech G633/G635/G733/G933/G935",
            &[0x0a5c, 0x0a89, 0x0a5b, 0x0a87, 0x0ab5, 0x0afe, 0x0b1f],
        ),
        hidpp(
            Modello::GPro,
            "Logitech G PRO Series",
            &[0x0aa7, 0x0aaa, 0x0aba, 0x0afb, 0x0afc],
        ),
        Box::new(G930),
        Box::new(ZoneWired),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hid::HidFinto;

    fn trova(pid: u16) -> Box<dyn Driver> {
        driver()
            .into_iter()
            .find(|d| d.product_ids().contains(&pid))
            .unwrap()
    }

    #[test]
    fn sidetone_hidpp() {
        for (pid, atteso) in [
            (0x0a9c, lungo(&[0x05, 0x1e, 50])),
            (0x0aa7, lungo(&[0x05, 0x1a, 50])),
            (0x0a5b, lungo(&[0x07, 0x1a, 64])),
            (
                0x0a66,
                lungo(&[0x04, 0x0e, 0xff, 0x05, 0x01, 0x04, 0x00, 227]),
            ),
        ] {
            let mut hid = HidFinto::default();
            trova(pid).scrivi(&mut hid, &Comando::Sidetone(64)).unwrap();
            assert_eq!(hid.scritti, vec![atteso]);
        }
    }

    #[test]
    fn g535_conferma_e_arrotonda() {
        let mut hid = HidFinto::con_risposte(&[&[0x11, 0xff, 0x05, 0x2d, 30]]);
        trova(0x0ac4)
            .scrivi(&mut hid, &Comando::TempoInattivita(20))
            .unwrap();
        assert_eq!(hid.scritti[0], lungo(&[0x05, 0x2d, 30]));
    }

    #[test]
    fn batteria_hidpp() {
        let leggi = |r: &[u8]| {
            trova(0x0a66)
                .leggi(&mut HidFinto::con_risposte(&[r]), Capacita::Batteria)
                .unwrap()
        };
        // 3850 mV = 0x0f0a
        assert_eq!(
            leggi(&[0x11, 0xff, 7, 1, 0x0f, 0x0a, 1]),
            batteria(50, false)
        );
        assert_eq!(
            leggi(&[0x11, 0xff, 7, 1, 0x10, 0x68, 3]),
            batteria(100, true)
        );
        assert_eq!(leggi(&[0x11, 0xff, 0xff, 0, 0, 0, 0]), non_disponibile());
        assert_eq!(leggi(&[0x11, 0xff, 7, 1, 0x0c, 0x00, 1]), non_disponibile());
    }

    #[test]
    fn luci_g633() {
        let mut hid = HidFinto::default();
        trova(0x0ab5)
            .scrivi(&mut hid, &Comando::Luci(true))
            .unwrap();
        assert_eq!(
            hid.scritti[0][..10],
            [0x11, 0xff, 0x04, 0x3c, 0x01, 0x02, 0x00, 0xb6, 0xff, 0x0f]
        );
        assert_eq!(hid.scritti[1][4], 0x00);
    }

    #[test]
    fn g930_e_zone() {
        let mut risposta = vec![0u8; 64];
        risposta[13] = 91;
        let mut hid = HidFinto {
            risposte_feature: [risposta.clone(), risposta.clone(), risposta].into(),
            ..Default::default()
        };
        assert_eq!(
            G930.leggi(&mut hid, Capacita::Batteria).unwrap(),
            batteria(100, false)
        );
        assert_eq!(hid.feature[0][..4], [0xff, 0x09, 0x00, 0xfd]);

        let mut hid = HidFinto::default();
        ZoneWired.scrivi(&mut hid, &Comando::Sidetone(128)).unwrap();
        assert_eq!(
            hid.feature[0],
            riempi(20, &[0x22, 0xf1, 0x04, 0x00, 0x04, 0x3d, 10])
        );
    }
}
