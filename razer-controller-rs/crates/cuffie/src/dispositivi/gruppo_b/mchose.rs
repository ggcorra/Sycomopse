//! MCHOSE X9 e V9 Pro: solo batteria, report 0x55.

use super::*;
use crate::dispositivi::{Driver, Interfaccia};
use crate::hid::Hid;
use std::time::{Duration, Instant};

struct Mchose {
    nome: &'static str,
    vid: u16,
    pid: &'static [u16],
}

impl Driver for Mchose {
    fn nome(&self) -> &'static str {
        self.nome
    }
    fn vendor_id(&self) -> u16 {
        self.vid
    }
    fn product_ids(&self) -> &'static [u16] {
        self.pid
    }
    fn capacita(&self) -> &'static [Capacita] {
        &[Capacita::Batteria]
    }
    fn interfaccia(&self, _capacita: Capacita) -> Interfaccia {
        itf(0xff90, 0x01, 0)
    }
    fn leggi(&self, hid: &mut dyn Hid, capacita: Capacita) -> Esito<Valore> {
        if capacita != Capacita::Batteria {
            return Err(Errore::NonSupportato);
        }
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
            // Salta battiti e altra telemetria.
            if hid.leggi(&mut r, resta)? >= 4 && r[..2] == [0x55, 0x65] && r[3] == 0x02 {
                return Ok(batteria(r[2], false));
            }
        }
    }
}

pub fn driver() -> Vec<Box<dyn Driver>> {
    vec![
        Box::new(Mchose {
            nome: "MCHOSE X9 Wireless",
            vid: 0x3837,
            pid: &[0x6045],
        }),
        Box::new(Mchose {
            nome: "MCHOSE V9 Pro Wireless",
            vid: 0x291d,
            pid: &[0x385d],
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hid::HidFinto;

    #[test]
    fn batteria_salta_altro() {
        for d in driver() {
            let mut hid = HidFinto::con_risposte(&[
                &[0x55, 0, 1, 0],
                &[0x55, 0x65, 0x37, 0x05],
                &[0x55, 0x65, 0x32, 0x02],
            ]);
            assert_eq!(
                d.leggi(&mut hid, Capacita::Batteria),
                Ok(batteria(50, false))
            );
            assert_eq!(hid.scritti, vec![riempi(64, &[0x55, 0x65, 0x01])]);
        }
    }
}
