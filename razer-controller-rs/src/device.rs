//! Comunicazione HID con il Razer Viper V3 HyperSpeed (dongle 2.4 GHz).
//! Usa hidapi, la stessa libreria della vecchia applicazione Python.

use crate::protocol::{RAZER_VENDOR_ID, RAZER_VIPER_V3_HYPERSPEED_PID};
#[cfg(not(windows))]
use crate::protocol::BatteryStatus;
use std::fmt;

#[derive(Debug, Clone)]
pub enum DeviceError {
    Unsupported(String),
    NotFound(String),
    AccessDenied(String),
    NotConnected,
    Protocol(String),
    Comm(String),
}

impl fmt::Display for DeviceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DeviceError::Unsupported(m) => write!(f, "{m}"),
            DeviceError::NotFound(m) => write!(f, "{m}"),
            DeviceError::AccessDenied(m) => write!(f, "{m}"),
            DeviceError::NotConnected => write!(f, "Il dispositivo non è connesso."),
            DeviceError::Protocol(m) => write!(f, "{m}"),
            DeviceError::Comm(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for DeviceError {}

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::protocol::{self, *};
    use hidapi::{HidApi, HidDevice};
    use std::collections::BTreeMap;
    use std::thread::sleep;
    use std::time::Duration;

    struct Candidate {
        pid: u16,
        name: String,
        path: std::ffi::CString,
    }

    pub struct Device {
        pub vendor_id: u16,
        pub product_id: u16,
        pub product_name: String,
        pub is_connected: bool,
        pub last_scan: Vec<String>,
        handle: Option<HidDevice>,
    }

    impl Device {
        pub fn new(vendor_id: u16, product_id: u16) -> Self {
            Device {
                vendor_id,
                product_id,
                product_name: "Razer Viper V3 HyperSpeed".into(),
                is_connected: false,
                last_scan: Vec::new(),
                handle: None,
            }
        }

        pub fn connect(&mut self) -> Result<(), DeviceError> {
            self.disconnect();
            self.last_scan.clear();

            let api = match HidApi::new() {
                Ok(api) => api,
                Err(e) => {
                    let msg = format!("Impossibile avviare hidapi: {e}");
                    self.last_scan.push(msg.clone());
                    return Err(DeviceError::Comm(msg));
                }
            };

            let mut total = 0usize;
            let mut candidates: Vec<Candidate> = Vec::new();
            let mut pids: BTreeMap<u16, usize> = BTreeMap::new();
            for info in api.device_list() {
                total += 1;
                if info.vendor_id() != self.vendor_id {
                    continue;
                }
                let pid = info.product_id();
                *pids.entry(pid).or_default() += 1;
                candidates.push(Candidate {
                    pid,
                    name: info.product_string().unwrap_or("").to_string(),
                    path: info.path().to_owned(),
                });
            }

            self.last_scan
                .push(format!("Interfacce HID viste da Windows: {total}."));

            if candidates.is_empty() {
                let msg = "Nessuna interfaccia Razer (VID 1532) rilevata. Controlla il dongle USB e riprova.".to_string();
                self.last_scan.push(msg.clone());
                return Err(DeviceError::NotFound(msg));
            }

            let list = pids
                .iter()
                .map(|(pid, count)| format!("PID {pid:04X} x{count}"))
                .collect::<Vec<_>>()
                .join(", ");
            self.last_scan
                .push(format!("Interfacce Razer: {list}."));

            // Prima il PID del Viper V3 HyperSpeed, poi le altre interfacce Razer.
            candidates.sort_by_key(|candidate| u8::from(candidate.pid != self.product_id));

            let mut opened = 0usize;
            let mut chosen: Option<(HidDevice, u16, String)> = None;
            for candidate in &candidates {
                match api.open_path(&candidate.path) {
                    Ok(handle) => {
                        opened += 1;
                        if Self::probe(&handle) {
                            chosen = Some((handle, candidate.pid, candidate.name.clone()));
                            break;
                        }
                    }
                    Err(e) => {
                        self.last_scan.push(format!(
                            "PID {:04X}: apertura non riuscita ({e}).",
                            candidate.pid
                        ));
                    }
                }
            }

            self.last_scan.push(format!(
                "Interfacce aperte: {opened} di {}.",
                candidates.len()
            ));

            let Some((handle, pid, name)) = chosen else {
                let msg = if opened == 0 {
                    format!(
                        "Trovate {} interfacce Razer, ma Windows non permette di aprirle. Chiudi Razer Synapse e riprova.",
                        candidates.len()
                    )
                } else {
                    format!(
                        "Trovate {} interfacce Razer, ma il mouse non risponde. Muovi il mouse, chiudi Razer Synapse e riprova.",
                        candidates.len()
                    )
                };
                self.last_scan.push(msg.clone());
                return Err(if opened == 0 {
                    DeviceError::AccessDenied(msg)
                } else {
                    DeviceError::Protocol(msg)
                });
            };

            self.handle = Some(handle);
            self.product_id = pid;
            if !name.is_empty() {
                self.product_name = name;
            }
            self.is_connected = true;
            self.last_scan.push(format!(
                "Connesso: PID {:04X} {}.",
                self.product_id, self.product_name
            ));
            Ok(())
        }

        fn probe(handle: &HidDevice) -> bool {
            for attempt in 0..3u64 {
                let report =
                    protocol::build_razer_report(CMD_CLASS_POWER, CMD_ID_GET_BATTERY, 0, &[]);
                if handle.send_feature_report(&report).is_err() {
                    sleep(Duration::from_millis(40));
                    continue;
                }
                sleep(Duration::from_millis(80 + attempt * 30));
                for _ in 0..6 {
                    let mut response = [0u8; REPORT_LEN];
                    match handle.get_feature_report(&mut response) {
                        Ok(n) if n >= REPORT_LEN && response[1] == STATUS_SUCCESS => return true,
                        Ok(n) if n >= REPORT_LEN && response[1] == STATUS_BUSY => {
                            sleep(Duration::from_millis(40));
                            continue;
                        }
                        _ => break,
                    }
                }
            }
            false
        }

        pub fn disconnect(&mut self) {
            self.handle = None;
            self.is_connected = false;
        }

        fn transaction(&mut self, report: &[u8; REPORT_LEN]) -> Result<[u8; REPORT_LEN], DeviceError> {
            let result = match self.handle.as_ref() {
                Some(handle) => Self::run_transaction(handle, report),
                None => return Err(DeviceError::NotConnected),
            };
            if result.is_err() {
                self.disconnect();
            }
            result
        }

        fn run_transaction(
            handle: &HidDevice,
            report: &[u8; REPORT_LEN],
        ) -> Result<[u8; REPORT_LEN], DeviceError> {
            let mut last_error = "nessuna risposta".to_string();
            for attempt in 0..3u64 {
                if let Err(e) = handle.send_feature_report(report) {
                    last_error = format!("invio rifiutato ({e})");
                    sleep(Duration::from_millis(40));
                    continue;
                }

                sleep(Duration::from_millis(70 + attempt * 30));

                for _ in 0..6 {
                    let mut response = [0u8; REPORT_LEN];
                    match handle.get_feature_report(&mut response) {
                        Ok(n) if n >= REPORT_LEN => {
                            if response[1] == STATUS_BUSY {
                                sleep(Duration::from_millis(40));
                                continue;
                            }
                            return Ok(response);
                        }
                        Ok(n) => {
                            last_error = format!("risposta corta ({n} byte)");
                            break;
                        }
                        Err(e) => {
                            last_error = format!("lettura fallita ({e})");
                            break;
                        }
                    }
                }
                sleep(Duration::from_millis(40));
            }

            Err(DeviceError::Comm(format!(
                "Comunicazione HID non riuscita: {last_error}."
            )))
        }

        pub fn get_battery_status(&mut self) -> Result<BatteryStatus, DeviceError> {
            let report =
                protocol::build_razer_report(CMD_CLASS_POWER, CMD_ID_GET_BATTERY, 0, &[]);
            let response = self.transaction(&report)?;
            let (level, raw) = protocol::parse_battery_response(&response).ok_or_else(|| {
                DeviceError::Protocol(
                    "Impossibile interpretare la risposta della batteria dal mouse.".into(),
                )
            })?;

            let charging_report =
                protocol::build_razer_report(CMD_CLASS_POWER, CMD_ID_GET_CHARGING, 0, &[]);
            let charging = self
                .transaction(&charging_report)
                .ok()
                .and_then(|resp| protocol::parse_charging_response(&resp))
                .unwrap_or(false);

            Ok(BatteryStatus {
                level,
                raw,
                charging,
            })
        }

        pub fn get_dpi(&mut self) -> Result<(u16, u16), DeviceError> {
            let report = protocol::build_razer_report(CMD_CLASS_DPI, CMD_ID_GET_DPI, 1, &[0x00]);
            let response = self.transaction(&report)?;
            protocol::parse_dpi_response(&response)
                .ok_or_else(|| DeviceError::Protocol("Impossibile leggere i valori DPI correnti.".into()))
        }

        pub fn set_dpi(&mut self, dpi_x: i32, dpi_y: i32) -> Result<(), DeviceError> {
            let x = dpi_x.clamp(100, 30000) as u16;
            let y = dpi_y.clamp(100, 30000) as u16;
            let args = [
                0x00,
                (x >> 8) as u8,
                (x & 0xFF) as u8,
                (y >> 8) as u8,
                (y & 0xFF) as u8,
            ];
            let report = protocol::build_razer_report(CMD_CLASS_DPI, CMD_ID_SET_DPI, 0x07, &args);
            let response = self.transaction(&report)?;
            if response[1] != STATUS_SUCCESS {
                return Err(DeviceError::Protocol(format!(
                    "Scrittura DPI rifiutata dal mouse (Status: {}).",
                    response[1]
                )));
            }
            Ok(())
        }

        pub fn get_polling_rate(&mut self) -> Result<u32, DeviceError> {
            let report = protocol::build_razer_report(
                CMD_CLASS_SYSTEM,
                CMD_ID_GET_POLLING_RATE,
                0x01,
                &[0x00],
            );
            let response = self.transaction(&report)?;
            protocol::parse_polling_rate_response(&response)
                .ok_or_else(|| DeviceError::Protocol("Impossibile leggere il polling rate hardware.".into()))
        }

        pub fn set_polling_rate(&mut self, rate_hz: u32) -> Result<(), DeviceError> {
            let Some(byte) = protocol::polling_rate_to_byte(rate_hz) else {
                return Err(DeviceError::Protocol(format!(
                    "Frequenza {rate_hz} Hz non supportata dal Viper V3 HyperSpeed. Valori ammessi: 125, 500, 1000."
                )));
            };
            let report = protocol::build_razer_report(
                CMD_CLASS_SYSTEM,
                CMD_ID_SET_POLLING_RATE,
                0x01,
                &[byte],
            );
            let response = self.transaction(&report)?;
            if response[1] != STATUS_SUCCESS {
                return Err(DeviceError::Protocol(format!(
                    "Impostazione Polling Rate rifiutata dal mouse (Status: {}).",
                    response[1]
                )));
            }

            // Conferma dal mouse: il comando può essere accettato senza effetto.
            sleep(Duration::from_millis(90));
            let mut last_read: Option<u32> = None;
            for _ in 0..3 {
                match self.get_polling_rate() {
                    Ok(actual) if actual == rate_hz => return Ok(()),
                    Ok(actual) => last_read = Some(actual),
                    Err(_) => {}
                }
                sleep(Duration::from_millis(80));
            }

            match last_read {
                Some(actual) => Err(DeviceError::Protocol(format!(
                    "Il mouse non ha applicato la frequenza: richiesti {rate_hz} Hz, il mouse riporta {actual} Hz."
                ))),
                None => Err(DeviceError::Protocol(
                    "Il mouse non ha confermato la nuova frequenza. Rileggi il valore e riprova.".into(),
                )),
            }
        }
    }

    impl Drop for Device {
        fn drop(&mut self) {
            self.disconnect();
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    pub struct Device {
        pub vendor_id: u16,
        pub product_id: u16,
        pub product_name: String,
        pub is_connected: bool,
        pub last_scan: Vec<String>,
    }

    impl Device {
        pub fn new(vendor_id: u16, product_id: u16) -> Self {
            Device {
                vendor_id,
                product_id,
                product_name: "Razer Viper V3 HyperSpeed".into(),
                is_connected: false,
                last_scan: Vec::new(),
            }
        }

        pub fn connect(&mut self) -> Result<(), DeviceError> {
            self.is_connected = false;
            self.last_scan = vec!["Comunicazione HID disponibile solo su Windows.".into()];
            Err(DeviceError::Unsupported(
                "Comunicazione HID disponibile solo su Windows.".into(),
            ))
        }

        pub fn disconnect(&mut self) {
            self.is_connected = false;
        }

        pub fn get_battery_status(&mut self) -> Result<BatteryStatus, DeviceError> {
            Err(DeviceError::NotConnected)
        }

        pub fn get_dpi(&mut self) -> Result<(u16, u16), DeviceError> {
            Err(DeviceError::NotConnected)
        }

        pub fn set_dpi(&mut self, _dpi_x: i32, _dpi_y: i32) -> Result<(), DeviceError> {
            Err(DeviceError::NotConnected)
        }

        pub fn get_polling_rate(&mut self) -> Result<u32, DeviceError> {
            Err(DeviceError::NotConnected)
        }

        pub fn set_polling_rate(&mut self, _rate_hz: u32) -> Result<(), DeviceError> {
            Err(DeviceError::NotConnected)
        }
    }
}

pub use imp::Device;

pub fn new_device() -> Device {
    Device::new(RAZER_VENDOR_ID, RAZER_VIPER_V3_HYPERSPEED_PID)
}
