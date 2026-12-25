//! Roccat Elo 7.1 (USB e Air).

use super::*;
use Capacita::*;

struct Elo {
    air: bool,
}

pub fn driver() -> Vec<Box<dyn Driver>> {
    vec![Box::new(Elo { air: true }), Box::new(Elo { air: false })]
}

impl Elo {
    fn invia(&self, hid: &mut dyn Hid, dati: &[u8]) -> Esito<()> {
        hid.scrivi(&riempi(dati, if self.air { 64 } else { 16 }))?;
        hid.attendi(if self.air { 75 } else { 40 });
        Ok(())
    }
}

impl Driver for Elo {
    fn nome(&self) -> &'static str {
        if self.air {
            "ROCCAT Elo 7.1 Air"
        } else {
            "ROCCAT Elo 7.1 USB"
        }
    }
    fn vendor_id(&self) -> u16 {
        0x1e7d
    }
    fn product_ids(&self) -> &'static [u16] {
        if self.air {
            &[0x3a37]
        } else {
            &[0x3a34]
        }
    }
    fn capacita(&self) -> &'static [Capacita] {
        if self.air {
            &[Luci, TempoInattivita]
        } else {
            &[Luci]
        }
    }
    fn minuti_inattivita(&self) -> &'static [u8] {
        &[0, 1, 5, 10, 15, 30, 45, 60]
    }
    fn scrivi(&self, hid: &mut dyn Hid, comando: &Comando) -> Esito<()> {
        match *comando {
            Comando::Luci(on) => {
                self.invia(hid, &[0xff, 0x02])?;
                if self.air {
                    self.invia(hid, &[0xff, 0x03, 0x00, 0x01, 0x00, 0x01])?;
                    let c = if on { 0xff } else { 0 };
                    self.invia(hid, &[0xff, 0x04, 0x00, 0x00, c, c, c])?;
                } else {
                    self.invia(hid, &[0xff, 0x03, 0x00, 0x01])?;
                    let c = if on { 0xf4 } else { 0 };
                    self.invia(hid, &[0xff, 0x04, 0x00, 0x00, c])?;
                }
                self.invia(hid, &[0xff, 0x01])
            }
            Comando::TempoInattivita(minuti) if self.air => {
                let [alto, basso] = (u16::from(massimo(minuti, 60)?) * 60).to_be_bytes();
                hid.scrivi(&riempi(&[0xa1, 0x04, 0x06, 0x54, alto, basso], 64))?;
                ricevi(hid, 64, TIMEOUT)?;
                hid.attendi(75);
                Ok(())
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

    #[test]
    fn luci_e_inattivita() {
        let mut hid = HidFinto::default();
        Elo { air: false }.scrivi(&mut hid, &Comando::Luci(true)).unwrap();
        let attesi: [&[u8]; 4] = [&[0xff, 2], &[0xff, 3, 0, 1], &[0xff, 4, 0, 0, 0xf4], &[0xff, 1]];
        assert_eq!(hid.scritti, attesi.map(|a| atteso(a, 16)));

        let mut hid = HidFinto::con_risposte(&[&[0]]);
        Elo { air: true }.scrivi(&mut hid, &Comando::TempoInattivita(60)).unwrap();
        assert_eq!(hid.scritti, [atteso(&[0xa1, 4, 6, 0x54, 0x0e, 0x10], 64)]);
        assert!(Elo { air: true }.scrivi(&mut hid, &Comando::TempoInattivita(61)).is_err());
    }
}
