//! Arctis con protocollo "legacy" (pacchetti da 31 byte e salvataggio
//! esplicito) e Arctis Nova Pro Wireless.

use super::*;
use Capacita::*;

#[derive(Clone, Copy, PartialEq)]
enum Modello {
    Arctis1,
    Arctis7,
    Arctis9,
    ProWireless,
    NovaProWireless,
}

struct Legacy(Modello);

pub fn driver() -> Vec<Box<dyn Driver>> {
    use Modello::*;
    [Arctis1, Arctis7, Arctis9, ProWireless, NovaProWireless]
        .into_iter()
        .map(|m| Box::new(Legacy(m)) as Box<dyn Driver>)
        .collect()
}

impl Legacy {
    fn salvataggio(&self) -> [u8; 2] {
        match self.0 {
            Modello::Arctis9 => [0x90, 0x00],
            Modello::ProWireless => [0x90, 0xaa],
            _ => [0x06, 0x09],
        }
    }

    /// Comando riempito a 31 byte, seguito dal salvataggio.
    fn salva(&self, hid: &mut dyn Hid, comando: &[u8]) -> Esito<()> {
        hid.scrivi(&riempi(comando, 31))?;
        hid.scrivi(&riempi(&self.salvataggio(), 31))
    }

    /// Batteria con percentuale diretta (`requestBatteryDirect`).
    #[allow(clippy::too_many_arguments)]
    fn batteria_diretta(
        hid: &mut dyn Hid,
        richiesta: &[u8],
        lunghezza: usize,
        indice: usize,
        stato: Option<(usize, u8, u8)>,
        min: i32,
        max: i32,
    ) -> Esito<Valore> {
        hid.scrivi(richiesta)?;
        let (r, _) = ricevi(hid, lunghezza, TIMEOUT)?;
        let mut in_carica = false;
        if let Some((i, spenta, carica)) = stato {
            if r[i] == spenta {
                return Ok(non_disponibile());
            }
            in_carica = r[i] == carica;
        }
        Ok(batteria(mappa(r[indice].into(), min, max, 0, 100), in_carica))
    }

    fn batteria(&self, hid: &mut dyn Hid) -> Esito<Valore> {
        match self.0 {
            Modello::Arctis1 => Self::batteria_diretta(hid, &[0x06, 0x12], 8, 3, Some((2, 0x01, 0xff)), 0, 100),
            Modello::Arctis7 => Self::batteria_diretta(hid, &[0x06, 0x18], 8, 2, None, 0, 100),
            Modello::Arctis9 => Self::batteria_diretta(hid, &[0x00, 0x20], 12, 3, Some((4, 0xff, 0x01)), 0x64, 0x9a),
            Modello::ProWireless => {
                hid.scrivi(&riempi(&[0x41, 0xaa], 31))?;
                if ricevi(hid, 2, TIMEOUT)?.0[0] == 0x02 {
                    return Ok(non_disponibile());
                }
                hid.scrivi(&riempi(&[0x40, 0xaa], 31))?;
                let (r, _) = ricevi(hid, 1, TIMEOUT)?;
                Ok(batteria(mappa(r[0].into(), 0, 4, 0, 100), false))
            }
            Modello::NovaProWireless => {
                hid.scrivi(&riempi(&[0x06, 0xb0], 31))?;
                let (r, letti) = ricevi(hid, 128, TIMEOUT)?;
                if letti < 16 {
                    return protocollo("risposta troppo corta");
                }
                if r[15] == 0x01 {
                    return Ok(non_disponibile());
                }
                Ok(batteria(mappa(r[6].into(), 0, 8, 0, 100), r[15] == 0x02))
            }
        }
    }

    fn chatmix(&self, hid: &mut dyn Hid) -> Esito<Valore> {
        let livello = match self.0 {
            Modello::Arctis7 => {
                hid.scrivi(&[0x06, 0x24])?;
                let (r, _) = ricevi(hid, 8, TIMEOUT)?;
                let (gioco, chat) = (i32::from(r[2]), i32::from(r[3]));
                match (gioco, chat) {
                    (0, 0) => 64,
                    (0, _) => 64 - (255 - chat),
                    _ => 64 + (255 - gioco),
                }
            }
            Modello::Arctis9 => {
                hid.scrivi(&[0x00, 0x20])?;
                let (r, _) = ricevi(hid, 12, TIMEOUT)?;
                let gioco = mappa(r[9].into(), 0, 19, 0, 64);
                let chat = mappa(r[10].into(), 0, 19, 0, -64);
                64 - (chat + gioco)
            }
            _ => return Err(Errore::NonSupportato),
        };
        Ok(Valore::Numero(livello))
    }

    fn sidetone(&self, hid: &mut dyn Hid, livello: u8) -> Esito<()> {
        let l = i32::from(massimo(livello, 128)?);
        match self.0 {
            Modello::Arctis1 | Modello::Arctis7 => {
                if livello > 0 {
                    let m = mappa(l, 0, 128, 0, 0x12) as u8;
                    self.salva(hid, &[0x06, 0x35, 0x01, 0x00, m])
                } else {
                    self.salva(hid, &[0x06, 0x35])
                }
            }
            Modello::Arctis9 => {
                let mut n = 0xc0;
                if livello > 0 {
                    // Curva logaritmica.
                    let log = (f64::from(livello).log2() * 100.0) as i32;
                    n = mappa(mappa(log, 0, 700, 0, 128), 0, 128, 0xc0, 0xfd) as u8;
                }
                self.salva(hid, &[0x06, 0x00, n])
            }
            Modello::ProWireless => self.salva(hid, &[0x39, 0xaa, mappa(l, 0, 128, 0, 0x09) as u8]),
            Modello::NovaProWireless => {
                let n = match livello {
                    0 => 0,
                    1..=42 => 1,
                    43..=85 => 2,
                    _ => 3,
                };
                self.salva(hid, &[0x06, 0x39, n])
            }
        }
    }

    fn inattivita(&self, hid: &mut dyn Hid, minuti: u8) -> Esito<()> {
        match self.0 {
            Modello::Arctis1 => self.salva(hid, &[0x06, 0x53, minuti.min(90)]),
            Modello::Arctis7 => self.salva(hid, &[0x06, 0x51, minuti.min(90)]),
            Modello::Arctis9 => {
                let [alto, basso] = (u16::from(minuti) * 60).to_be_bytes();
                self.salva(hid, &[0x04, 0x00, alto, basso])
            }
            Modello::ProWireless => self.salva(hid, &[0x3c, 0xaa, minuti / 10]),
            Modello::NovaProWireless => {
                let n = match minuti {
                    0 => 0,
                    1..=2 => 1,
                    3..=7 => 2,
                    8..=12 => 3,
                    13..=22 => 4,
                    23..=44 => 5,
                    _ => 6,
                };
                self.salva(hid, &[0x06, 0xc1, n])
            }
        }
    }
}

impl Driver for Legacy {
    fn nome(&self) -> &'static str {
        match self.0 {
            Modello::Arctis1 => "SteelSeries Arctis (1/7X/7P) Wireless",
            Modello::Arctis7 => "SteelSeries Arctis (7/Pro)",
            Modello::Arctis9 => "SteelSeries Arctis 9",
            Modello::ProWireless => "SteelSeries Arctis Pro Wireless",
            Modello::NovaProWireless => "SteelSeries Arctis Nova Pro Wireless",
        }
    }
    fn vendor_id(&self) -> u16 {
        0x1038
    }
    fn product_ids(&self) -> &'static [u16] {
        match self.0 {
            Modello::Arctis1 => &[0x12b3, 0x12b6, 0x12d7, 0x12d5],
            Modello::Arctis7 => &[0x1260, 0x12ad, 0x1252, 0x1280],
            Modello::Arctis9 => &[0x12c2, 0x12c4],
            Modello::ProWireless => &[0x1290],
            Modello::NovaProWireless => &[0x12e0, 0x12e5],
        }
    }
    fn capacita(&self) -> &'static [Capacita] {
        match self.0 {
            Modello::Arctis1 | Modello::ProWireless => &[Sidetone, Batteria, TempoInattivita],
            Modello::Arctis7 => &[Sidetone, Batteria, TempoInattivita, Chatmix, Luci],
            Modello::Arctis9 => &[Sidetone, Batteria, TempoInattivita, Chatmix],
            Modello::NovaProWireless => {
                &[Sidetone, Batteria, Luci, TempoInattivita, Equalizzatore, PresetEqualizzatore]
            }
        }
    }
    fn interfaccia(&self, _capacita: Capacita) -> Interfaccia {
        match self.0 {
            Modello::Arctis1 => interfaccia(0xff43, 0x0202, 3),
            Modello::Arctis7 => interfaccia(0xff43, 0x0202, 5),
            Modello::Arctis9 | Modello::ProWireless => Interfaccia::default(),
            Modello::NovaProWireless => interfaccia(0, 0, 4),
        }
    }
    fn info_equalizzatore(&self) -> Option<InfoEqualizzatore> {
        (self.0 == Modello::NovaProWireless).then(|| info_eq(10, 0.5, 10.0))
    }
    fn numero_preset(&self) -> u8 {
        if self.0 == Modello::NovaProWireless {
            4
        } else {
            0
        }
    }
    fn minuti_inattivita(&self) -> &'static [u8] {
        match self.0 {
            // Il dispositivo conta a passi di 10 minuti.
            Modello::ProWireless => &[0, 10, 20, 30, 40, 50, 60, 70, 80, 90],
            Modello::NovaProWireless => &[0, 1, 5, 10, 15, 30, 60],
            _ => &[0, 1, 5, 10, 15, 30, 45, 60, 75, 90],
        }
    }
    fn leggi(&self, hid: &mut dyn Hid, capacita: Capacita) -> Esito<Valore> {
        match capacita {
            Batteria => self.batteria(hid),
            Chatmix => self.chatmix(hid),
            _ => Err(Errore::NonSupportato),
        }
    }
    fn scrivi(&self, hid: &mut dyn Hid, comando: &Comando) -> Esito<()> {
        if !self.capacita().contains(&comando.capacita()) {
            return Err(Errore::NonSupportato);
        }
        match comando {
            Comando::Sidetone(l) => self.sidetone(hid, *l),
            Comando::TempoInattivita(m) => self.inattivita(hid, *m),
            Comando::Luci(on) => match self.0 {
                Modello::Arctis7 => self.salva(hid, &[0x06, 0x55, 0x01, if *on { 0x02 } else { 0x00 }]),
                _ => self.salva(hid, &[0x06, 0xbf, if *on { 10 } else { 1 }]),
            },
            Comando::PresetEqualizzatore(p) => {
                let p = massimo(*p, 3)?;
                self.salva(hid, &[0x06, 0x2e, p])
            }
            Comando::Equalizzatore(valori) => {
                controlla_bande(valori, 10, 10.0)?;
                // Prima si seleziona il preset personalizzato; niente salvataggio.
                hid.scrivi(&[0x06, 0x2e, 4])?;
                let mut dati = vec![0x06, 0x33];
                dati.extend(valori.iter().map(|v| (20.0 + 2.0 * v) as u8));
                hid.scrivi(&riempi(&dati, 31))
            }
            _ => Err(Errore::NonSupportato),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::prove::atteso;
    use super::*;
    use crate::hid::HidFinto;

    fn invia(m: Modello, comando: Comando) -> Vec<Vec<u8>> {
        let mut hid = HidFinto::default();
        Legacy(m).scrivi(&mut hid, &comando).unwrap();
        hid.scritti
    }

    fn leggi(m: Modello, risposte: &[&[u8]]) -> Valore {
        Legacy(m).leggi(&mut HidFinto::con_risposte(risposte), Batteria).unwrap()
    }

    #[test]
    fn sidetone_e_salvataggio() {
        let s = invia(Modello::Arctis1, Comando::Sidetone(128));
        assert_eq!(s, [atteso(&[0x06, 0x35, 0x01, 0, 0x12], 31), atteso(&[0x06, 0x09], 31)]);
        let s = invia(Modello::Arctis7, Comando::Sidetone(0));
        assert_eq!(s[0], atteso(&[0x06, 0x35], 31));
        let s = invia(Modello::Arctis9, Comando::Sidetone(128));
        assert_eq!(s, [atteso(&[0x06, 0, 0xfd], 31), atteso(&[0x90, 0], 31)]);
        let s = invia(Modello::ProWireless, Comando::Sidetone(128));
        assert_eq!(s, [atteso(&[0x39, 0xaa, 9], 31), atteso(&[0x90, 0xaa], 31)]);
    }

    #[test]
    fn inattivita() {
        assert_eq!(invia(Modello::Arctis9, Comando::TempoInattivita(10))[0], atteso(&[4, 0, 0x02, 0x58], 31));
        assert_eq!(invia(Modello::Arctis1, Comando::TempoInattivita(200))[0], atteso(&[6, 0x53, 90], 31));
        assert_eq!(invia(Modello::NovaProWireless, Comando::TempoInattivita(30))[0], atteso(&[6, 0xc1, 5], 31));
    }

    #[test]
    fn equalizzatore_nova_pro() {
        let s = invia(Modello::NovaProWireless, Comando::Equalizzatore(vec![-10.0; 10]));
        assert_eq!(s[0], [0x06, 0x2e, 4]);
        let mut eq = vec![0x06, 0x33];
        eq.extend([0; 10]);
        assert_eq!(s[1], atteso(&eq, 31));
        assert_eq!(s.len(), 2);
    }

    #[test]
    fn batterie() {
        assert_eq!(leggi(Modello::Arctis1, &[&[6, 0x12, 3, 55]]), batteria(55, false));
        assert_eq!(leggi(Modello::Arctis1, &[&[6, 0x12, 1, 0]]), non_disponibile());
        assert_eq!(leggi(Modello::Arctis9, &[&[0, 0x20, 0, 0x9a, 1]]), batteria(100, true));
        assert_eq!(leggi(Modello::ProWireless, &[&[4, 0], &[2]]), batteria(50, false));
        assert_eq!(leggi(Modello::ProWireless, &[&[2, 0]]), non_disponibile());
        let mut r = [0u8; 16];
        r[6] = 4;
        r[15] = 2;
        assert_eq!(leggi(Modello::NovaProWireless, &[&r]), batteria(50, true));
    }

    #[test]
    fn chatmix_arctis7() {
        let mut hid = HidFinto::con_risposte(&[&[6, 0x24, 0, 191]]);
        assert_eq!(Legacy(Modello::Arctis7).leggi(&mut hid, Chatmix).unwrap(), Valore::Numero(0));
        assert_eq!(hid.scritti, [[0x06, 0x24]]);
    }
}
