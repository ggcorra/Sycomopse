//! Dispositivo HID generico pilotato dai driver OpenMouse (`@openmouse/protocol`).
//!
//! Ogni operazione apre l'interfaccia, esegue il comando e la richiude, come fa
//! OpenMouse Desktop: tenere aperto il dispositivo blocca l'input su vari mouse.

use crate::openmouse::MouseRuntime;
use serde_json::Value;
use std::fmt;

#[derive(Debug, Clone)]
pub enum DeviceError {
    NotFound(String),
    NotConnected,
    Protocol(String),
    Comm(String),
}

impl fmt::Display for DeviceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DeviceError::NotFound(m) => write!(f, "{m}"),
            DeviceError::NotConnected => write!(f, "Il dispositivo non è connesso."),
            DeviceError::Protocol(m) => write!(f, "{m}"),
            DeviceError::Comm(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for DeviceError {}

/// Dati del mouse letti dal driver OpenMouse.
#[derive(Clone, Debug)]
pub struct DeviceInfo {
    pub key: String,
    pub name: String,
    pub brand: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub dpi: i32,
    pub dpi_min: i32,
    pub dpi_max: i32,
    pub dpi_step: i32,
    pub polling_rate: i32,
    pub supported_polling_rates: Vec<i32>,
    pub battery_percent: Option<u8>,
    pub charging: bool,
    pub battery_state: String,
}

impl Default for DeviceInfo {
    fn default() -> Self {
        DeviceInfo {
            key: String::new(),
            name: "Mouse".into(),
            brand: String::new(),
            vendor_id: 0,
            product_id: 0,
            dpi: 0,
            dpi_min: 100,
            dpi_max: 30000,
            dpi_step: 50,
            polling_rate: 0,
            supported_polling_rates: Vec::new(),
            battery_percent: None,
            charging: false,
            battery_state: String::new(),
        }
    }
}

pub struct Device {
    pub vendor_id: u16,
    pub product_id: u16,
    pub product_name: String,
    pub is_connected: bool,
    pub last_scan: Vec<String>,
    pub info: Option<DeviceInfo>,
    runtime: MouseRuntime,
    key: Option<String>,
    brand: String,
}

impl Device {
    pub fn new(runtime: MouseRuntime) -> Self {
        Device {
            vendor_id: 0,
            product_id: 0,
            product_name: "Mouse".into(),
            is_connected: false,
            last_scan: Vec::new(),
            info: None,
            runtime,
            key: None,
            brand: String::new(),
        }
    }

    fn call(&self, function: &'static str, arg: Option<String>) -> Result<String, DeviceError> {
        self.runtime.call(function, arg).map_err(DeviceError::Comm)
    }

    pub fn connect(&mut self) -> Result<(), DeviceError> {
        self.disconnect();
        self.last_scan.clear();
        let listed = self.call("listCandidates", None)?;
        let candidates: Vec<Value> = serde_json::from_str(&listed)
            .map_err(|e| DeviceError::Comm(format!("Risposta ricerca non valida: {e}")))?;
        if candidates.is_empty() {
            let msg = "Nessun mouse compatibile rilevato. Collega un mouse supportato da OpenMouse e riprova.".to_string();
            self.last_scan
                .push("Interfacce HID con un driver OpenMouse: 0.".into());
            return Err(DeviceError::NotFound(msg));
        }
        self.last_scan
            .push(format!("Interfacce compatibili trovate: {}.", candidates.len()));

        let mut errors: Vec<String> = Vec::new();
        for candidate in &candidates {
            let Some(entry) = candidate.get("info") else {
                continue;
            };
            let key = entry
                .get("key")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            if key.is_empty() {
                continue;
            }
            let vendor_id = entry.get("vendorId").and_then(Value::as_u64).unwrap_or(0) as u16;
            let product_id = entry.get("productId").and_then(Value::as_u64).unwrap_or(0) as u16;
            let product = entry
                .get("productString")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let brands: Vec<String> = candidate
                .get("brands")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            self.last_scan.push(format!(
                "Provo {:04X}:{:04X} {}{}",
                vendor_id,
                product_id,
                if product.is_empty() { "(senza nome)" } else { &product },
                if brands.is_empty() {
                    String::new()
                } else {
                    format!(" [{}]", brands.join(", "))
                }
            ));

            match self.call("connect", Some(key.clone())) {
                Ok(reply) => {
                    let connected: Value = serde_json::from_str(&reply).map_err(|e| {
                        DeviceError::Comm(format!("Risposta connessione non valida: {e}"))
                    })?;
                    let status = connected.get("status").cloned().unwrap_or(Value::Null);
                    let brand = connected
                        .get("brand")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let driver = connected
                        .get("driver")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let name = status
                        .get("name")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(|| {
                            if product.is_empty() {
                                key.clone()
                            } else {
                                product.clone()
                            }
                        });

                    let mut info = DeviceInfo {
                        key: key.clone(),
                        name: name.clone(),
                        brand: brand.clone(),
                        vendor_id,
                        product_id,
                        ..DeviceInfo::default()
                    };
                    info.dpi = status
                        .get("dpi")
                        .and_then(Value::as_f64)
                        .map(|v| v.round() as i32)
                        .filter(|v| *v > 0)
                        .unwrap_or(0);
                    info.polling_rate = status
                        .get("pollingRateHz")
                        .and_then(Value::as_f64)
                        .map(|v| v.round() as i32)
                        .filter(|v| *v > 0)
                        .unwrap_or(0);
                    info.supported_polling_rates = status
                        .get("supportedPollingRates")
                        .and_then(Value::as_array)
                        .map(|a| {
                            a.iter()
                                .filter_map(Value::as_f64)
                                .map(|v| v.round() as i32)
                                .filter(|v| *v > 0)
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default();
                    if let Some(limits) = status.get("dpiLimits") {
                        if let Some(value) = limits
                            .get("min")
                            .and_then(Value::as_f64)
                            .filter(|v| *v > 0.0)
                        {
                            info.dpi_min = value.round() as i32;
                        }
                        if let Some(value) = limits
                            .get("max")
                            .and_then(Value::as_f64)
                            .filter(|v| *v > 0.0)
                        {
                            info.dpi_max = value.round() as i32;
                        }
                        if let Some(value) = limits
                            .get("step")
                            .and_then(Value::as_f64)
                            .filter(|v| *v > 0.0)
                        {
                            info.dpi_step = value.round() as i32;
                        }
                    }
                    if info.dpi_max < info.dpi_min {
                        info.dpi_max = info.dpi_min;
                    }
                    apply_known_dpi_limits(&mut info);
                    info.battery_percent = status
                        .get("batteryPercent")
                        .and_then(Value::as_f64)
                        .map(|v| v.clamp(0.0, 100.0).round() as u8);
                    info.battery_state = status
                        .get("batteryState")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    info.charging = matches!(
                        info.battery_state.as_str(),
                        "Charging" | "Charging slowly"
                    );

                    self.key = Some(key);
                    self.brand = brand;
                    self.vendor_id = vendor_id;
                    self.product_id = product_id;
                    self.product_name = name;
                    self.is_connected = true;
                    self.last_scan.push(format!(
                        "Connesso: {} ({}, driver {}).",
                        self.product_name, self.brand, driver
                    ));
                    self.info = Some(info);
                    return Ok(());
                }
                Err(e) => {
                    let message = e.to_string();
                    self.last_scan
                        .push(format!("{:04X}:{:04X}: {message}", vendor_id, product_id));
                    errors.push(format!(
                        "{}: {message}",
                        if product.is_empty() { &key } else { &product }
                    ));
                }
            }
        }

        let msg = if let Some(first) = errors.first() {
            format!(
                "Nessun driver OpenMouse ha risposto. {}",
                crate::app::truncate_chars(first, 160)
            )
        } else {
            "Nessun driver OpenMouse ha risposto.".to_string()
        };
        Err(DeviceError::Protocol(msg))
    }

    pub fn disconnect(&mut self) {
        self.is_connected = false;
        self.key = None;
        self.info = None;
    }

    /// Rilegge lo stato dal mouse (percorso batteria/lettura).
    pub fn refresh_status(&mut self) -> Result<DeviceInfo, DeviceError> {
        let key = self.key.clone().ok_or(DeviceError::NotConnected)?;
        let reply = self.call("connectBattery", Some(key))?;
        let connected: Value = serde_json::from_str(&reply)
            .map_err(|e| DeviceError::Comm(format!("Risposta stato non valida: {e}")))?;
        let status = connected.get("status").cloned().unwrap_or(Value::Null);
        let mut info = self.info.clone().unwrap_or_default();
        if let Some(value) = status.get("batteryPercent").and_then(Value::as_f64) {
            info.battery_percent = Some(value.clamp(0.0, 100.0).round() as u8);
        }
        if let Some(state) = status.get("batteryState").and_then(Value::as_str) {
            info.battery_state = state.to_string();
            info.charging = matches!(state, "Charging" | "Charging slowly");
        }
        if let Some(value) = status
            .get("dpi")
            .and_then(Value::as_f64)
            .map(|v| v.round() as i32)
            .filter(|v| *v > 0)
        {
            info.dpi = value;
        }
        if let Some(value) = status
            .get("pollingRateHz")
            .and_then(Value::as_f64)
            .map(|v| v.round() as i32)
            .filter(|v| *v > 0)
        {
            info.polling_rate = value;
        }
        apply_known_dpi_limits(&mut info);
        self.info = Some(info.clone());
        Ok(info)
    }

    fn write(&mut self, action: &str, value: i64) -> Result<i64, DeviceError> {
        let key = self.key.clone().ok_or(DeviceError::NotConnected)?;
        let arg = serde_json::json!({
            "key": key,
            "brand": self.brand,
            "action": action,
            "value": value,
        })
        .to_string();
        let reply = self.call("write", Some(arg))?;
        let applied = serde_json::from_str::<Value>(&reply)
            .ok()
            .and_then(|v| v.as_f64())
            .map(|v| v.round() as i64)
            .unwrap_or(value);
        if let Some(info) = self.info.as_mut() {
            match action {
                "dpi" => info.dpi = applied as i32,
                "pollingRate" => info.polling_rate = applied as i32,
                _ => {}
            }
        }
        Ok(applied)
    }

    pub fn set_dpi(&mut self, dpi_x: i32, _dpi_y: i32) -> Result<i32, DeviceError> {
        self.write("dpi", dpi_x as i64).map(|v| v as i32)
    }

    pub fn set_polling_rate(&mut self, rate_hz: u32) -> Result<i32, DeviceError> {
        self.write("pollingRate", rate_hz as i64).map(|v| v as i32)
    }
}

/// Limiti DPI ufficiali dei modelli supportati.
///
/// Il bridge OpenMouse usa valori di riserva (100–30000, passo 50) per i
/// modelli il cui driver non espone un editor DPI: qui li riallineiamo alle
/// specifiche del produttore.
fn apply_known_dpi_limits(info: &mut DeviceInfo) {
    let limits = match (info.vendor_id, info.product_id) {
        (0x1532, 0x00c0 | 0x00c1) => Some((100, 35000, 50)),
        (0x046d, 0xc095 | 0xc099) => Some((100, 25600, 50)),
        (0x373e, 0x001c..=0x001e) => Some((50, 30000, 50)),
        (0x3367, 0x1966) => Some((50, 26000, 50)),
        (0x36a7, 0xa880 | 0xa881) => Some((50, 30000, 50)),
        (0x37d7, 0x0001) => Some((50, 26000, 50)),
        (0x1038, 0x1830 | 0x1872) => Some((100, 18000, 100)),
        _ => None,
    };
    if let Some((min, max, step)) = limits {
        info.dpi_min = min;
        info.dpi_max = max;
        info.dpi_step = step;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(vendor_id: u16, product_id: u16) -> DeviceInfo {
        DeviceInfo {
            vendor_id,
            product_id,
            ..DeviceInfo::default()
        }
    }

    #[test]
    fn known_models_get_official_dpi_limits() {
        let cases = [
            (0x1532, 0x00c0, (100, 35000, 50)),
            (0x1532, 0x00c1, (100, 35000, 50)),
            (0x046d, 0xc095, (100, 25600, 50)),
            (0x046d, 0xc099, (100, 25600, 50)),
            (0x373e, 0x001c, (50, 30000, 50)),
            (0x373e, 0x001d, (50, 30000, 50)),
            (0x373e, 0x001e, (50, 30000, 50)),
            (0x3367, 0x1966, (50, 26000, 50)),
            (0x36a7, 0xa880, (50, 30000, 50)),
            (0x36a7, 0xa881, (50, 30000, 50)),
            (0x37d7, 0x0001, (50, 26000, 50)),
            (0x1038, 0x1830, (100, 18000, 100)),
            (0x1038, 0x1872, (100, 18000, 100)),
        ];
        for (vendor_id, product_id, expected) in cases {
            let mut device = info(vendor_id, product_id);
            apply_known_dpi_limits(&mut device);
            assert_eq!(
                (device.dpi_min, device.dpi_max, device.dpi_step),
                expected,
                "{vendor_id:04x}:{product_id:04x}"
            );
        }

        let mut unknown = info(0x1234, 0x5678);
        apply_known_dpi_limits(&mut unknown);
        assert_eq!(
            (unknown.dpi_min, unknown.dpi_max, unknown.dpi_step),
            (100, 30000, 50)
        );
    }
}
