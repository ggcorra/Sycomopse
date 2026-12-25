//! Controllo delle cuffie via HID.
//!
//! Protocolli portati da HeadsetControl
//! (https://github.com/Sapd/HeadsetControl), licenza GPL-3.0.

pub mod dispositivi;
pub mod hid;
pub mod modello;

/// Stessa versione di `hidapi` richiesta da [`elenca`].
pub use hidapi;

use dispositivi::{Driver, Interfaccia};
use hid::HidReale;
use modello::*;

/// Cuffia trovata tra i dispositivi collegati.
pub struct Cuffia {
    pub driver: Box<dyn Driver>,
    pub product_id: u16,
    pub nome_usb: String,
}

/// Sceglie l'interfaccia come HeadsetControl: prima per usage page e usage, più
/// precisi, poi per numero di interfaccia (0 = la prima). Riceve
/// `(usage_page, usage, numero)` di ogni interfaccia della cuffia.
fn scegli(interfacce: &[(u16, u16, i32)], voluta: Interfaccia) -> Option<usize> {
    if let (Some(pagina), Some(usage)) = (voluta.usage_page, voluta.usage) {
        let trovata = interfacce
            .iter()
            .position(|&(p, u, _)| p == pagina && u == usage);
        if trovata.is_some() {
            return trovata;
        }
    }
    let numero = voluta.numero.filter(|n| *n != 0);
    interfacce
        .iter()
        .position(|&(_, _, n)| numero.is_none_or(|voluto| voluto == n))
}

/// Elenca le cuffie supportate collegate al computer.
pub fn elenca(api: &hidapi::HidApi) -> Vec<Cuffia> {
    let mut trovate = Vec::new();
    for driver in dispositivi::tutti() {
        let info = api.device_list().find(|info| {
            info.vendor_id() == driver.vendor_id()
                && driver.product_ids().contains(&info.product_id())
        });
        if let Some(info) = info {
            trovate.push(Cuffia {
                product_id: info.product_id(),
                nome_usb: info.product_string().unwrap_or(driver.nome()).to_string(),
                driver,
            });
        }
    }
    trovate
}

impl Cuffia {
    fn apri(&self, api: &hidapi::HidApi, capacita: Capacita) -> Esito<HidReale> {
        let voluta = self.driver.interfaccia(capacita);
        let interfacce: Vec<_> = api
            .device_list()
            .filter(|info| {
                info.vendor_id() == self.driver.vendor_id() && info.product_id() == self.product_id
            })
            .collect();
        let chiavi: Vec<_> = interfacce
            .iter()
            .map(|info| (info.usage_page(), info.usage(), info.interface_number()))
            .collect();
        let info = scegli(&chiavi, voluta)
            .map(|indice| interfacce[indice])
            .ok_or_else(|| Errore::Hid("interfaccia della cuffia non trovata".into()))?;
        info.open_device(api)
            .map(HidReale)
            .map_err(|e| Errore::Hid(e.to_string()))
    }

    pub fn leggi(&self, api: &hidapi::HidApi, capacita: Capacita) -> Esito<Valore> {
        self.driver.leggi(&mut self.apri(api, capacita)?, capacita)
    }

    pub fn scrivi(&self, api: &hidapi::HidApi, comando: &Comando) -> Esito<()> {
        let mut hid = self.apri(api, comando.capacita())?;
        self.driver.scrivi(&mut hid, comando)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn usage_prevale_sul_numero_di_interfaccia() {
        let voluta = Interfaccia {
            usage_page: Some(0xff43),
            usage: Some(0x202),
            numero: Some(3),
        };
        let interfacce = [(0x0c, 1, 3), (0xff43, 0x202, 5)];
        assert_eq!(scegli(&interfacce, voluta), Some(1));
        // Senza usage si ripiega sul numero; 0 significa la prima.
        assert_eq!(scegli(&[(0, 0, 0), (0, 0, 3)], voluta), Some(1));
        assert_eq!(scegli(&[(0, 0, 0)], voluta), None);
        assert_eq!(scegli(&[(0, 0, 4)], Interfaccia { numero: Some(0), ..voluta }), Some(0));
    }

    /// Due driver non possono contendersi lo stesso dispositivo.
    #[test]
    fn nessun_dispositivo_duplicato() {
        let mut visti = HashSet::new();
        for driver in dispositivi::tutti() {
            assert!(!driver.capacita().is_empty(), "{}", driver.nome());
            for pid in driver.product_ids() {
                assert!(
                    visti.insert((driver.vendor_id(), *pid)),
                    "{} {pid:04x} duplicato",
                    driver.nome()
                );
            }
        }
    }

    /// Le funzioni dichiarate devono avere un'implementazione.
    #[test]
    fn capacita_dichiarate_implementate() {
        use Capacita::*;
        for driver in dispositivi::tutti() {
            for &capacita in driver.capacita() {
                let comando = match capacita {
                    Sidetone => Comando::Sidetone(64),
                    SuonoNotifica => Comando::SuonoNotifica(1),
                    Luci => Comando::Luci(true),
                    ColoreLuci => Comando::ColoreLuci { r: 1, g: 2, b: 3 },
                    TempoInattivita => Comando::TempoInattivita(30),
                    MessaggiVocali => Comando::MessaggiVocali(true),
                    RuotaPerMuto => Comando::RuotaPerMuto(true),
                    PresetEqualizzatore => Comando::PresetEqualizzatore(0),
                    Equalizzatore => {
                        let info = driver.info_equalizzatore().expect("info equalizzatore");
                        Comando::Equalizzatore(vec![info.base; info.bande])
                    }
                    EqualizzatoreParametrico => {
                        let info = driver.info_parametrico().expect("info parametrico");
                        Comando::EqualizzatoreParametrico(vec![
                            BandaParametrica {
                                frequenza: 1000.0,
                                guadagno: info.guadagno_base,
                                q: 1.0,
                                tipo: info.filtri[0],
                            };
                            info.bande
                        ])
                    }
                    LuminositaLedMuto => Comando::LuminositaLedMuto(1),
                    VolumeMicrofono => Comando::VolumeMicrofono(64),
                    LimitatoreVolume => Comando::LimitatoreVolume(true),
                    BluetoothAllAccensione => Comando::BluetoothAllAccensione(true),
                    VolumeChiamataBluetooth => Comando::VolumeChiamataBluetooth(1),
                    FiltroRumore => Comando::FiltroRumore(1),
                    Anc => Comando::Anc(1),
                    AncAllAvvio => Comando::AncAllAvvio(1),
                    AncModalitaPulsante => Comando::AncModalitaPulsante {
                        spenta: true,
                        anc: true,
                        ambiente: false,
                    },
                    VolumeCuffia => Comando::VolumeCuffia(64),
                    Batteria | Chatmix | MicrofonoCollegato | MicrofonoMuto => {
                        let esito = driver.leggi(&mut hid::HidFinto::default(), capacita);
                        assert_ne!(esito, Err(Errore::NonSupportato), "{} {capacita:?}", driver.nome());
                        continue;
                    }
                };
                let esito = driver.scrivi(&mut hid::HidFinto::default(), &comando);
                assert_ne!(esito, Err(Errore::NonSupportato), "{} {capacita:?}", driver.nome());
            }
        }
    }
}
