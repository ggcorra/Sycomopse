//! Controllo delle cuffie via HID.
//!
//! Protocolli portati da HeadsetControl
//! (https://github.com/Sapd/HeadsetControl), licenza GPL-3.0.

pub mod dispositivi;
pub mod hid;
pub mod modello;

use dispositivi::{Driver, Interfaccia};
use hid::HidReale;
use modello::*;

/// Cuffia trovata tra i dispositivi collegati.
pub struct Cuffia {
    pub driver: Box<dyn Driver>,
    pub product_id: u16,
    pub nome_usb: String,
}

fn corrisponde(info: &hidapi::DeviceInfo, voluta: Interfaccia) -> bool {
    // hidraw su Linux può non riportare usage page e usage: in quel caso basta
    // il numero di interfaccia.
    let usage_noti = info.usage_page() != 0;
    let pagina = !usage_noti || voluta.usage_page.is_none_or(|p| p == info.usage_page());
    let usage = !usage_noti || voluta.usage.is_none_or(|u| u == info.usage());
    let numero = voluta.numero.is_none_or(|n| n == info.interface_number());
    // Su Windows usage page e usage identificano la collection da aprire.
    let usa_usage = cfg!(windows) && voluta.usage_page.is_some();
    pagina && usage && (numero || usa_usage)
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
        let info = api
            .device_list()
            .find(|info| {
                info.vendor_id() == self.driver.vendor_id()
                    && info.product_id() == self.product_id
                    && corrisponde(info, voluta)
            })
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
