//! Lenovo Wireless VoIP: feature report di richiesta, input report di risposta.

use super::*;
use crate::dispositivi::{Driver, Interfaccia};
use crate::hid::Hid;

const STATO: u8 = 0x01;
const EQ: u8 = 0x02;
const MUTO: u8 = 0x04;
const VOCE: u8 = 0x05;
const LIMITE: u8 = 0x07;
const INATTIVITA: u8 = 0x08;
const SIDETONE: u8 = 0x0e;
const LUCE_MIC: u8 = 0x15;

/// `24 cmd dati`; risposta `27 cmd errore ...` di 61 byte.
/// `Ok(None)` se la cuffia non è collegata al ricevitore.
fn scambio(hid: &mut dyn Hid, cmd: u8, dati: &[u8]) -> Esito<Option<[u8; 61]>> {
    let mut t = riempi(61, &[0x24, cmd]);
    t[2..2 + dati.len()].copy_from_slice(dati);
    hid.invia_feature(&t)?;
    let mut r = [0u8; 61];
    if hid.leggi(&mut r, 5000)? != 61 || r[0] != 0x27 || r[1] != cmd {
        return Err(protocollo("risposta Lenovo inattesa"));
    }
    Ok((r[2] == 0).then_some(r))
}

struct Lenovo;

impl Driver for Lenovo {
    fn nome(&self) -> &'static str {
        "Lenovo Wireless VoIP Headset"
    }
    fn vendor_id(&self) -> u16 {
        0x17ef
    }
    fn product_ids(&self) -> &'static [u16] {
        &[0xa07d]
    }
    fn capacita(&self) -> &'static [Capacita] {
        use Capacita::*;
        &[
            Sidetone,
            Batteria,
            TempoInattivita,
            MessaggiVocali,
            RuotaPerMuto,
            PresetEqualizzatore,
            LuminositaLedMuto,
            LimitatoreVolume,
        ]
    }
    fn interfaccia(&self, _capacita: Capacita) -> Interfaccia {
        itf(0xff07, 0x222, 3)
    }
    fn preset(&self) -> Vec<Preset> {
        lista_preset(&[
            ("Music", &[]),
            ("Movie", &[]),
            ("Game", &[]),
            ("Voice", &[]),
        ])
    }
    fn numero_preset(&self) -> u8 {
        4
    }
    fn minuti_inattivita(&self) -> &'static [u8] {
        // La cuffia ragiona in ore: 1, 2, 4 o 8 (480 minuti, non esprimibili).
        &[0, 60, 120, 240]
    }
    fn leggi(&self, hid: &mut dyn Hid, capacita: Capacita) -> Esito<Valore> {
        if capacita != Capacita::Batteria {
            return Err(Errore::NonSupportato);
        }
        Ok(match scambio(hid, STATO, &[])? {
            Some(r) => batteria(r[7], false),
            None => non_disponibile(),
        })
    }
    fn scrivi(&self, hid: &mut dyn Hid, comando: &Comando) -> Esito<()> {
        let (cmd, valore) = match *comando {
            Comando::Sidetone(l) => (SIDETONE, mappa(entro_128(l)?.into(), 0, 128, 0, 5) as u8),
            Comando::TempoInattivita(m) => (
                INATTIVITA,
                match m {
                    0 => 0,
                    1..=60 => 1,
                    61..=120 => 2,
                    121..=240 => 3,
                    _ => 4,
                },
            ),
            Comando::MessaggiVocali(a) => (VOCE, a.into()),
            Comando::RuotaPerMuto(a) => (MUTO, a.into()),
            Comando::PresetEqualizzatore(p) => (EQ, massimo(p, 3)?),
            // 0 accende il LED, 1 lo spegne.
            Comando::LuminositaLedMuto(l) => (LUCE_MIC, u8::from(l == 0)),
            Comando::LimitatoreVolume(a) => (LIMITE, if a { 0x02 } else { 0x00 }),
            _ => return Err(Errore::NonSupportato),
        };
        scambio(hid, cmd, &[0x01, valore])?
            .map(|_| ())
            .ok_or(Errore::Timeout)
    }
}

pub fn driver() -> Vec<Box<dyn Driver>> {
    vec![Box::new(Lenovo)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hid::HidFinto;

    #[test]
    fn comandi_e_batteria() {
        let mut hid = HidFinto::con_risposte(&[&riempi(61, &[0x27, 0x0e])]);
        Lenovo.scrivi(&mut hid, &Comando::Sidetone(128)).unwrap();
        assert_eq!(hid.feature[0], riempi(61, &[0x24, 0x0e, 1, 5]));

        let r = riempi(61, &[0x27, 1, 0, 0, 0, 0, 0, 66]);
        let v = Lenovo.leggi(&mut HidFinto::con_risposte(&[&r]), Capacita::Batteria);
        assert_eq!(v, Ok(batteria(66, false)));
        let r = riempi(61, &[0x27, 1, 1]);
        let v = Lenovo.leggi(&mut HidFinto::con_risposte(&[&r]), Capacita::Batteria);
        assert_eq!(v, Ok(non_disponibile()));
    }
}
