//! Dispositivo HID generico pilotato dai driver OpenMouse (`@openmouse/protocol`).
//!
//! Ogni operazione apre l'interfaccia, esegue il comando e la richiude, come fa
//! OpenMouse Desktop: tenere aperto il dispositivo blocca l'input su vari mouse.

use crate::impostazioni::Impostazione;
use crate::openmouse::MouseRuntime;
use serde_json::Value;
use std::collections::HashMap;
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

/// Stato di un tasto magnetico Logitech (HITS).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AnalogButton {
    pub actuation: i32,
    pub rapid_trigger: i32,
    pub haptics: i32,
    pub rapid_trigger_enabled: bool,
}

/// Tasti magnetici Logitech (HITS): limiti e stato per ogni pulsante.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AnalogTuning {
    pub max_actuation: i32,
    pub max_rapid_trigger: i32,
    pub max_haptics: i32,
    pub buttons: Vec<AnalogButton>,
}

/// Tasti TMR del Finalmouse Starlight X.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FinalmouseTmr {
    /// 0 = meccanico, 1 = TMR analogico.
    pub click_mode_l: i32,
    pub click_mode_r: i32,
    /// 0 = normale, 1 = anticipato, 2 = ritardato.
    pub release_l: i32,
    pub release_r: i32,
    /// 0 = acceso, 1 = spento; None se il mouse non lo riporta.
    pub intent_l: Option<i32>,
    pub intent_r: Option<i32>,
    /// Punto di attuazione in passi da 0,01 mm (1-40).
    pub thr_l: i32,
    pub thr_r: i32,
    /// Sensibilità rapid trigger in µm (150-250).
    pub hyst_l: i32,
    pub hyst_r: i32,
}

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
    pub analog: Option<AnalogTuning>,
    pub finalmouse: Option<FinalmouseTmr>,
    /// Impostazioni generiche dichiarate dal driver (vedi `openmouse/API.md`).
    pub settings: Vec<Impostazione>,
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
            analog: None,
            finalmouse: None,
            settings: Vec::new(),
        }
    }
}

/// Scheda del selettore dispositivi per un mouse candidato OpenMouse.
#[derive(Clone, Debug, Default)]
#[allow(dead_code)]
pub struct MouseCard {
    pub key: String,
    pub name: String,
    pub brands: Vec<String>,
    pub vendor_id: u16,
    pub product_id: u16,
}

/// Che cos'è davvero un dispositivo collegato (funzione `classify` del bundle).
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct Natura {
    pub mouse: bool,
    pub tastiera: bool,
    /// Nome del mouse dietro al ricevitore, se ha risposto.
    pub nome: Option<String>,
}

pub type Nature = HashMap<String, Natura>;

/// Nome che descrive il ricevitore e non il dispositivo ("USB Receiver").
pub fn nome_di_ricevitore(nome: &str) -> bool {
    let nome = nome.to_lowercase();
    ["receiver", "dongle", "ricevitore"].iter().any(|p| nome.contains(p))
}

/// Chiamata al bundle OpenMouse; nei test è sostituita da una finta.
type Chiamata = Box<dyn Fn(&'static str, Option<String>) -> Result<String, String> + Send>;

pub struct Device {
    pub vendor_id: u16,
    pub product_id: u16,
    pub product_name: String,
    pub is_connected: bool,
    pub last_scan: Vec<String>,
    pub info: Option<DeviceInfo>,
    chiamata: Chiamata,
    nature: Nature,
    key: Option<String>,
    brand: String,
}

impl Device {
    pub fn new(runtime: MouseRuntime) -> Self {
        Self::con_chiamata(Box::new(move |funzione, arg| runtime.call(funzione, arg)))
    }

    fn con_chiamata(chiamata: Chiamata) -> Self {
        Device {
            vendor_id: 0,
            product_id: 0,
            product_name: "Mouse".into(),
            is_connected: false,
            last_scan: Vec::new(),
            info: None,
            chiamata,
            nature: Nature::new(),
            key: None,
            brand: String::new(),
        }
    }

    fn call(&self, function: &'static str, arg: Option<String>) -> Result<String, DeviceError> {
        (self.chiamata)(function, arg).map_err(DeviceError::Comm)
    }

    /// Distingue mouse, tastiere e ricevitori. Se non riesce restano le
    /// risposte di prima: un dispositivo sconosciuto si mostra comunque.
    pub fn classifica(&mut self) -> &Nature {
        match self
            .call("classify", None)
            .and_then(|r| serde_json::from_str(&r).map_err(|e| DeviceError::Comm(e.to_string())))
        {
            Ok(nature) => self.nature = nature,
            Err(e) => eprintln!("[Dispositivo] Riconoscimento non riuscito: {e}"),
        }
        &self.nature
    }

    /// Elenco dei mouse collegati (sola lettura, non apre nulla).
    pub fn list_candidates(&self) -> Result<Vec<MouseCard>, DeviceError> {
        let listed = self.call("listCandidates", None)?;
        let candidates: Vec<Value> = serde_json::from_str(&listed)
            .map_err(|e| DeviceError::Comm(format!("Risposta ricerca non valida: {e}")))?;
        let mut cards = Vec::new();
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
            let natura = self.nature.get(&key);
            if natura.is_some_and(|n| !n.mouse) {
                continue;
            }
            let product = natura
                .and_then(|n| n.nome.as_deref())
                .or_else(|| entry.get("productString").and_then(Value::as_str))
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
            cards.push(MouseCard {
                key,
                name: if product.is_empty() {
                    brands.first().cloned().unwrap_or_else(|| "Mouse".into())
                } else {
                    product
                },
                brands,
                vendor_id: entry.get("vendorId").and_then(Value::as_u64).unwrap_or(0) as u16,
                product_id: entry.get("productId").and_then(Value::as_u64).unwrap_or(0) as u16,
            });
        }
        Ok(cards)
    }

    pub fn connect(&mut self) -> Result<(), DeviceError> {
        self.connect_key(None)
    }

    /// Connette il mouse indicato dalla scheda del selettore dispositivi
    /// (None = primo mouse che risponde).
    pub fn connect_key(&mut self, selected: Option<&str>) -> Result<(), DeviceError> {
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
        // Nella ricerca automatica non si prova mai un driver mouse su una tastiera.
        let chiave = |c: &Value| c["info"]["key"].as_str().unwrap_or("").to_string();
        if selected.is_none() && candidates.iter().any(|c| !self.nature.contains_key(&chiave(c))) {
            self.classifica();
        }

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
            if let Some(wanted) = selected {
                if key != wanted {
                    continue;
                }
            } else if self.nature.get(&key).is_some_and(|n| !n.mouse) {
                self.last_scan.push(format!("{key}: non è un mouse, saltato."));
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
                    let driver = connected
                        .get("driver")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let info =
                        info_da_risposta(&connected, &key, vendor_id, product_id, &product);
                    let brand = info.brand.clone();
                    let name = info.name.clone();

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
        if let Some(analog) = parse_analog_tuning(&status) {
            info.analog = Some(analog);
        }
        if let Some(finalmouse) = parse_finalmouse_tmr(&status) {
            info.finalmouse = Some(finalmouse);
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

    /// Chiave dell'interfaccia collegata.
    pub fn key(&self) -> Option<&str> {
        self.key.as_deref()
    }

    /// Scrive un'impostazione generica; lo stato va poi riletto con [`Device::rileggi`].
    pub fn set_setting(&mut self, id: &str, value: &Value) -> Result<(), DeviceError> {
        let key = self.key.clone().ok_or(DeviceError::NotConnected)?;
        let arg = serde_json::json!({ "key": key, "id": id, "value": value }).to_string();
        self.call("setSetting", Some(arg))?;
        Ok(())
    }

    /// Rilegge stato e impostazioni dopo una scrittura: un cambio può
    /// modificarne altri.
    pub fn rileggi(&mut self) -> Result<DeviceInfo, DeviceError> {
        let key = self.key.clone().ok_or(DeviceError::NotConnected)?;
        let reply = self.call("connect", Some(key.clone()))?;
        let connected: Value = serde_json::from_str(&reply)
            .map_err(|e| DeviceError::Comm(format!("Risposta connessione non valida: {e}")))?;
        let info = info_da_risposta(
            &connected,
            &key,
            self.vendor_id,
            self.product_id,
            &self.product_name,
        );
        self.info = Some(info.clone());
        Ok(info)
    }

    pub fn set_dpi(&mut self, dpi_x: i32, _dpi_y: i32) -> Result<i32, DeviceError> {
        self.write("dpi", dpi_x as i64).map(|v| v as i32)
    }

    pub fn set_polling_rate(&mut self, rate_hz: u32) -> Result<i32, DeviceError> {
        self.write("pollingRate", rate_hz as i64).map(|v| v as i32)
    }

    /// Scrive un tasto magnetico Logitech (HITS) e salva il profilo del mouse.
    pub fn set_analog_button(
        &mut self,
        button: usize,
        state: AnalogButton,
    ) -> Result<AnalogButton, DeviceError> {
        let key = self.key.clone().ok_or(DeviceError::NotConnected)?;
        let brand = self.brand.clone();
        let tuning = self
            .info
            .as_ref()
            .and_then(|info| info.analog.as_ref())
            .ok_or_else(|| DeviceError::Protocol("Tasti magnetici non disponibili.".into()))?;
        if button >= tuning.buttons.len() {
            return Err(DeviceError::Protocol("Pulsante non disponibile.".into()));
        }
        if state.actuation < 1
            || state.actuation > tuning.max_actuation
            || state.rapid_trigger < 1
            || state.rapid_trigger > tuning.max_rapid_trigger
            || state.haptics < 0
            || state.haptics > tuning.max_haptics
        {
            return Err(DeviceError::Protocol("Valore fuori intervallo.".into()));
        }
        let buttons: Vec<Value> = tuning
            .buttons
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let item = if index == button { &state } else { item };
                serde_json::json!({
                    "actuation": item.actuation,
                    "rapidTrigger": item.rapid_trigger,
                    "haptics": item.haptics,
                    "rapidTriggerEnabled": item.rapid_trigger_enabled,
                })
            })
            .collect();
        let arg = serde_json::json!({
            "key": key,
            "brand": brand,
            "action": "analogButton",
            "value": {
                "button": button,
                "tuning": {
                    "actuation": state.actuation,
                    "rapidTrigger": state.rapid_trigger,
                    "haptics": state.haptics,
                    "rapidTriggerEnabled": state.rapid_trigger_enabled,
                },
                "buttons": buttons,
            },
        })
        .to_string();
        let reply = self.call("write", Some(arg))?;
        let applied: Value = serde_json::from_str(&reply)
            .map_err(|e| DeviceError::Comm(format!("Risposta tasti magnetici non valida: {e}")))?;
        let applied = AnalogButton {
            actuation: json_i32(&applied, "actuation", state.actuation),
            rapid_trigger: json_i32(&applied, "rapidTrigger", state.rapid_trigger),
            haptics: json_i32(&applied, "haptics", state.haptics),
            rapid_trigger_enabled: applied
                .get("rapidTriggerEnabled")
                .and_then(Value::as_bool)
                .unwrap_or(state.rapid_trigger_enabled),
        };
        if let Some(info) = self.info.as_mut() {
            if let Some(tuning) = info.analog.as_mut() {
                if let Some(slot) = tuning.buttons.get_mut(button) {
                    *slot = applied;
                }
            }
        }
        Ok(applied)
    }

    /// Cambia la modalità dei due tasti TMR (0 meccanico, 1 analogico).
    pub fn set_finalmouse_click_mode(
        &mut self,
        left: i32,
        right: i32,
    ) -> Result<FinalmouseTmr, DeviceError> {
        let key = self.key.clone().ok_or(DeviceError::NotConnected)?;
        let brand = self.brand.clone();
        let mut current = self
            .info
            .as_ref()
            .and_then(|info| info.finalmouse.clone())
            .ok_or_else(|| DeviceError::Protocol("Tasti TMR non disponibili.".into()))?;
        if !(0..=1).contains(&left) || !(0..=1).contains(&right) {
            return Err(DeviceError::Protocol("Modalità non valida.".into()));
        }
        let arg = serde_json::json!({
            "key": key,
            "brand": brand,
            "action": "clickMode",
            "value": {
                "left": left,
                "right": right,
                "releaseL": current.release_l,
                "releaseR": current.release_r,
                "intentL": current.intent_l,
                "intentR": current.intent_r,
            },
        })
        .to_string();
        self.call("write", Some(arg))?;
        current.click_mode_l = left;
        current.click_mode_r = right;
        if let Some(info) = self.info.as_mut() {
            info.finalmouse = Some(current.clone());
        }
        Ok(current)
    }

    /// Scrive punto di attuazione (passi da 0,01 mm) e rapid trigger (µm).
    pub fn set_finalmouse_tmr(
        &mut self,
        left_step: i32,
        right_step: i32,
        hyst_l: i32,
        hyst_r: i32,
    ) -> Result<FinalmouseTmr, DeviceError> {
        let key = self.key.clone().ok_or(DeviceError::NotConnected)?;
        let brand = self.brand.clone();
        let mut current = self
            .info
            .as_ref()
            .and_then(|info| info.finalmouse.clone())
            .ok_or_else(|| DeviceError::Protocol("Tasti TMR non disponibili.".into()))?;
        if !(1..=40).contains(&left_step)
            || !(1..=40).contains(&right_step)
            || !(150..=250).contains(&hyst_l)
            || !(150..=250).contains(&hyst_r)
        {
            return Err(DeviceError::Protocol("Valore fuori intervallo.".into()));
        }
        let arg = serde_json::json!({
            "key": key,
            "brand": brand,
            "action": "tmrActuation",
            "value": {
                "leftMm": left_step as f64 / 100.0,
                "rightMm": right_step as f64 / 100.0,
                "rtL": hyst_l,
                "rtR": hyst_r,
            },
        })
        .to_string();
        self.call("write", Some(arg))?;
        current.thr_l = left_step;
        current.thr_r = right_step;
        current.hyst_l = hyst_l;
        current.hyst_r = hyst_r;
        if let Some(info) = self.info.as_mut() {
            info.finalmouse = Some(current.clone());
        }
        Ok(current)
    }
}

/// Stato del mouse a partire dalla risposta di `connect`.
fn info_da_risposta(
    connected: &Value,
    key: &str,
    vendor_id: u16,
    product_id: u16,
    product: &str,
) -> DeviceInfo {
    let status = connected.get("status").cloned().unwrap_or(Value::Null);
    let brand = connected
        .get("brand")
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
                key.to_string()
            } else {
                product.to_string()
            }
        });

    let mut info = DeviceInfo {
        key: key.to_string(),
        name,
        brand,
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
    info.analog = parse_analog_tuning(&status);
    info.finalmouse = parse_finalmouse_tmr(&status);
    info.settings = parse_settings(connected.get("settings"));
    info
}

/// Impostazioni del driver: quelle sconosciute o malformate vengono saltate,
/// senza compromettere la connessione.
fn parse_settings(settings: Option<&Value>) -> Vec<Impostazione> {
    let mut elenco: Vec<Impostazione> = Vec::new();
    for voce in settings.and_then(Value::as_array).into_iter().flatten() {
        let Ok(voce) = serde_json::from_value::<Impostazione>(voce.clone()) else {
            continue;
        };
        let valida = match voce.kind.as_str() {
            "bool" => voce.value.is_boolean() || voce.value.is_null(),
            "select" => !voce.options.is_empty(),
            "range" => voce.value.is_number() || voce.value.is_null(),
            "color" | "action" => true,
            _ => false,
        };
        if valida
            && !voce.id.is_empty()
            && !voce.group.is_empty()
            && !voce.label.is_empty()
            && !elenco.iter().any(|altra| altra.id == voce.id)
        {
            elenco.push(voce);
        }
    }
    elenco
}

fn json_i32(value: &Value, key: &str, fallback: i32) -> i32 {
    value
        .get(key)
        .and_then(Value::as_i64)
        .map(|v| v as i32)
        .unwrap_or(fallback)
}

/// Legge i tasti magnetici Logitech dal campo `analogButtonTuning` dello stato.
fn parse_analog_tuning(status: &Value) -> Option<AnalogTuning> {
    let tuning = status.get("analogButtonTuning")?;
    if tuning.is_null() {
        return None;
    }
    let max_actuation = json_i32(tuning, "maxActuation", 0);
    let max_rapid_trigger = json_i32(tuning, "maxRapidTrigger", 0);
    let max_haptics = json_i32(tuning, "maxHaptics", 0);
    let buttons: Vec<AnalogButton> = tuning
        .get("buttons")?
        .as_array()?
        .iter()
        .map(|button| AnalogButton {
            actuation: json_i32(button, "actuation", 1),
            rapid_trigger: json_i32(button, "rapidTrigger", 1),
            haptics: json_i32(button, "haptics", 0),
            rapid_trigger_enabled: button
                .get("rapidTriggerEnabled")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        })
        .collect();
    if max_actuation <= 0 || max_rapid_trigger <= 0 || buttons.is_empty() {
        return None;
    }
    Some(AnalogTuning {
        max_actuation,
        max_rapid_trigger,
        max_haptics,
        buttons,
    })
}

/// Legge i tasti TMR Finalmouse Starlight X dallo stato.
fn parse_finalmouse_tmr(status: &Value) -> Option<FinalmouseTmr> {
    if status.get("finalmouseIsSlx").and_then(Value::as_bool) != Some(true) {
        return None;
    }
    let field = |key: &str, fallback: i32| json_i32(status, key, fallback);
    let thr_l = field("finalmouseTmrThrL", 20);
    let thr_r = field("finalmouseTmrThrR", 20);
    let hyst_l = field("finalmouseTmrHystL", 220);
    let hyst_r = field("finalmouseTmrHystR", 220);
    Some(FinalmouseTmr {
        click_mode_l: field("finalmouseClickModeL", 0),
        click_mode_r: field("finalmouseClickModeR", 0),
        release_l: field("finalmouseClickReleaseL", 0),
        release_r: field("finalmouseClickReleaseR", 0),
        intent_l: status
            .get("finalmouseClickIntentL")
            .and_then(Value::as_i64)
            .map(|v| v as i32),
        intent_r: status
            .get("finalmouseClickIntentR")
            .and_then(Value::as_i64)
            .map(|v| v as i32),
        thr_l: if (1..=40).contains(&thr_l) { thr_l } else { 20 },
        thr_r: if (1..=40).contains(&thr_r) { thr_r } else { 20 },
        hyst_l: if (150..=250).contains(&hyst_l) { hyst_l } else { 220 },
        hyst_r: if (150..=250).contains(&hyst_r) { hyst_r } else { 220 },
    })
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
        (0x046d, 0xc0a8 | 0xc0a9) => Some((100, 44000, 50)),
        (0x361d, 0x0300 | 0x0301 | 0x0310 | 0x0311) => Some((50, 26000, 50)),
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
    use serde_json::json;

    fn info(vendor_id: u16, product_id: u16) -> DeviceInfo {
        DeviceInfo {
            vendor_id,
            product_id,
            ..DeviceInfo::default()
        }
    }

    #[test]
    fn settings_malformate_o_sconosciute_vengono_saltate() {
        let risposta = json!({"settings": [
            {"id": "a", "group": "Sensore", "label": "A", "kind": "bool", "value": true, "writable": true},
            {"id": "b", "group": "Sensore", "label": "B", "kind": "futuro", "value": 1},
            {"id": "c", "group": "Sensore", "label": "C", "kind": "select", "value": 1},
            {"id": "d", "group": "Sensore", "label": "D", "kind": "range", "value": "x"},
            {"id": "", "group": "Sensore", "label": "E", "kind": "bool"},
            {"id": "a", "group": "Sensore", "label": "doppia", "kind": "bool"},
            {"id": "f", "group": "Sensore", "label": "F", "kind": "bool", "writable": "si"},
            "non un oggetto",
            null,
            {"id": "g", "group": "Illuminazione", "label": "G", "kind": "color", "value": null}
        ]});
        let ids: Vec<String> = parse_settings(risposta.get("settings"))
            .into_iter()
            .map(|voce| voce.id)
            .collect();
        assert_eq!(ids, ["a", "g"]);
        assert!(parse_settings(None).is_empty());
        assert!(parse_settings(Some(&json!("rotto"))).is_empty());
    }

    /// Mouse finto: `setSetting` rifiuta i valori non booleani.
    fn finto() -> Device {
        let stato = std::sync::Mutex::new(false);
        Device::con_chiamata(Box::new(move |funzione, arg| match funzione {
            "listCandidates" => Ok(json!([{"info": {"key": "k", "vendorId": 1, "productId": 2}}]).to_string()),
            "connect" => {
                let acceso = *stato.lock().unwrap();
                let mut settings = vec![json!({"id": "motionSync", "group": "Sensore",
                    "label": "Motion Sync", "kind": "bool", "value": acceso, "writable": true})];
                // Un cambio può far comparire altre impostazioni.
                if acceso {
                    settings.push(json!({"id": "extra", "group": "Sensore", "label": "Extra",
                        "kind": "action", "value": null, "writable": true}));
                }
                Ok(json!({"brand": "Finta", "status": {"name": "Mouse finto", "dpi": 800},
                    "settings": settings}).to_string())
            }
            "setSetting" => {
                let arg: Value = serde_json::from_str(&arg.unwrap()).unwrap();
                assert_eq!((&arg["key"], &arg["id"]), (&json!("k"), &json!("motionSync")));
                let valore = arg["value"].as_bool().ok_or("Valore non valido.")?;
                *stato.lock().unwrap() = valore;
                Ok(valore.to_string())
            }
            "classify" => Ok("{}".into()),
            altro => Err(format!("chiamata inattesa {altro}")),
        }))
    }

    /// Il caso reale segnalato: mouse Logitech dal ricevitore e tastiera G84 HE
    /// accettata anche dal driver dei mouse Fantech.
    #[test]
    fn la_tastiera_non_e_un_mouse_e_il_ricevitore_ha_il_nome_del_mouse() {
        let mut device = Device::con_chiamata(Box::new(|funzione, arg| match funzione {
            "listCandidates" => Ok(json!([
                {"info": {"key": "3151:502c", "productString": "G84 HE"}, "brands": ["Fantech"]},
                {"info": {"key": "046d:c54d", "productString": "USB Receiver"}, "brands": ["Logitech"]},
            ]).to_string()),
            "classify" => Ok(json!({
                "3151:502c": {"mouse": false, "tastiera": true, "nome": null},
                "046d:c54d": {"mouse": true, "tastiera": false, "nome": "PRO X2 SUPERSTRIKE"},
            }).to_string()),
            "connect" => {
                assert_eq!(arg.as_deref(), Some("046d:c54d"), "mai sulla tastiera");
                Ok(json!({"brand": "Logitech", "status": {"name": "PRO X2 SUPERSTRIKE"}}).to_string())
            }
            altro => Err(format!("chiamata inattesa {altro}")),
        }));
        device.connect().unwrap();
        let schede = device.list_candidates().unwrap();
        assert_eq!(schede.len(), 1);
        assert_eq!(schede[0].name, "PRO X2 SUPERSTRIKE");
    }

    #[test]
    fn set_setting_scrive_e_rilegge() {
        let mut device = finto();
        assert!(device.set_setting("motionSync", &json!(true)).is_err());
        device.connect().unwrap();
        assert_eq!(device.info.as_ref().unwrap().settings.len(), 1);
        device.set_setting("motionSync", &json!(true)).unwrap();
        let info = device.rileggi().unwrap();
        assert_eq!(info.settings.len(), 2);
        assert_eq!(info.settings[0].value, json!(true));
        assert!(device.set_setting("motionSync", &json!("boh")).is_err());
        assert_eq!(device.rileggi().unwrap().settings[0].value, json!(true));
    }

    #[test]
    fn known_models_get_official_dpi_limits() {
        let cases = [
            (0x1532, 0x00c0, (100, 35000, 50)),
            (0x1532, 0x00c1, (100, 35000, 50)),
            (0x046d, 0xc095, (100, 25600, 50)),
            (0x046d, 0xc099, (100, 25600, 50)),
            (0x046d, 0xc0a8, (100, 44000, 50)),
            (0x046d, 0xc0a9, (100, 44000, 50)),
            (0x361d, 0x0300, (50, 26000, 50)),
            (0x361d, 0x0310, (50, 26000, 50)),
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

    #[test]
    fn parses_logitech_hits_tuning() {
        let status = serde_json::json!({
            "analogButtonTuning": {
                "maxActuation": 10,
                "maxRapidTrigger": 5,
                "maxHaptics": 5,
                "buttons": [
                    {"actuation": 5, "rapidTrigger": 2, "haptics": 3, "rapidTriggerEnabled": true},
                    {"actuation": 4, "rapidTrigger": 1, "haptics": 0, "rapidTriggerEnabled": false}
                ]
            }
        });
        let tuning = parse_analog_tuning(&status).expect("HITS presente");
        assert_eq!((tuning.max_actuation, tuning.max_rapid_trigger, tuning.max_haptics), (10, 5, 5));
        assert_eq!(tuning.buttons.len(), 2);
        assert_eq!(tuning.buttons[0], AnalogButton { actuation: 5, rapid_trigger: 2, haptics: 3, rapid_trigger_enabled: true });
        assert!(!tuning.buttons[1].rapid_trigger_enabled);
        assert!(parse_analog_tuning(&serde_json::json!({"analogButtonTuning": null})).is_none());
    }

    #[test]
    fn parses_finalmouse_tmr_only_on_starlight_x() {
        let status = serde_json::json!({
            "finalmouseIsSlx": true,
            "finalmouseClickModeL": 1,
            "finalmouseClickModeR": 0,
            "finalmouseClickReleaseL": 0,
            "finalmouseClickReleaseR": 2,
            "finalmouseClickIntentL": 0,
            "finalmouseClickIntentR": 1,
            "finalmouseTmrThrL": 20,
            "finalmouseTmrThrR": 15,
            "finalmouseTmrHystL": 220,
            "finalmouseTmrHystR": 200
        });
        let tmr = parse_finalmouse_tmr(&status).expect("SLX presente");
        assert_eq!((tmr.click_mode_l, tmr.click_mode_r), (1, 0));
        assert_eq!((tmr.intent_l, tmr.intent_r), (Some(0), Some(1)));
        assert_eq!((tmr.thr_l, tmr.thr_r), (20, 15));
        assert_eq!((tmr.hyst_l, tmr.hyst_r), (220, 200));
        let ulx = serde_json::json!({"finalmouseIsSlx": false, "finalmouseTmrThrL": 20});
        assert!(parse_finalmouse_tmr(&ulx).is_none());
    }
}
