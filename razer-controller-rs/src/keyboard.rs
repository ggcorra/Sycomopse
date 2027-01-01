//! Tastiere: worker del bundle OpenKey (`openkey/dist/bundle.js`) e modello dati.
//!
//! I protocolli delle tastiere vengono dalla libreria OpenKey (MIT), eseguita in
//! QuickJS nello stesso runtime del bundle OpenMouse. Il formato dei dati è
//! descritto in `openkey/API.md`.
//!
//! La lettura è tollerante: ogni sezione della fotografia si interpreta da sola
//! e una sezione non riconosciuta finisce in `read_errors`, senza far cadere il
//! collegamento.

use crate::impostazioni::Impostazione;
use crate::openmouse::MouseRuntime;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};
use std::sync::mpsc::{channel, Receiver, Sender};

/// Elenco in cui un elemento non riconosciuto si scarta da solo.
fn elenco<'de, D: Deserializer<'de>, T: DeserializeOwned>(d: D) -> Result<Vec<T>, D::Error> {
    let valore = Value::deserialize(d)?;
    Ok(elementi(valore))
}

fn elementi<T: DeserializeOwned>(valore: Value) -> Vec<T> {
    match valore {
        Value::Array(voci) => voci
            .into_iter()
            .filter_map(|voce| serde_json::from_value(voce).ok())
            .collect(),
        _ => Vec::new(),
    }
}

/// Mappa in cui una voce non riconosciuta si scarta da sola.
fn mappa<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    d: D,
) -> Result<HashMap<String, T>, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Object(voci) => voci
            .into_iter()
            .filter_map(|(k, v)| Some((k, serde_json::from_value(v).ok()?)))
            .collect(),
        _ => HashMap::new(),
    })
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KbCandidate {
    pub name: String,
    pub status: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KbCard {
    pub key: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub product_name: String,
    pub manufacturer: String,
    pub transport_hint: String,
    pub candidates: Vec<KbCandidate>,
    pub catalog: Option<KbCatalog>,
}

/// Modello riconosciuto nel catalogo di OpenKey.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct KbCatalog {
    pub brand: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KbCap {
    pub write: bool,
    pub available: bool,
    pub blocked_reason: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct KbProtocol {
    pub name: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct KbFirmware {
    pub version: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct KbDeviceInfo {
    pub model: String,
    pub transport: String,
    pub firmware: Option<KbFirmware>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct KbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl KbColor {
    pub fn hex(&self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
    pub fn rgb(&self) -> [u8; 3] {
        [self.r, self.g, self.b]
    }
    pub fn from_rgb([r, g, b]: [u8; 3]) -> Self {
        Self { r, g, b }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct KbRgb {
    pub effect: i32,
    pub color: KbColor,
    pub colorful: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color2: Option<KbColor>,
    pub brightness: i32,
    pub speed: i32,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub direction: String,
    /// Campi di un driver che l'app non conosce: si rimandano come sono.
    #[serde(flatten)]
    pub altro: Map<String, Value>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct KbRange {
    pub min: i32,
    pub max: i32,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct KbEffectControls {
    pub color: bool,
    pub color2: bool,
    pub colorful: bool,
    pub brightness: bool,
    pub speed: bool,
    pub direction: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct KbEffect {
    pub id: i32,
    pub name: String,
    pub controls: KbEffectControls,
}

impl KbEffect {
    /// L'effetto a colore fisso (i driver lo chiamano in modi diversi).
    pub fn fisso(&self) -> bool {
        let nome = self.name.rsplit('·').next().unwrap_or_default().trim();
        ["static", "solid color", "solid colour", "statico", "fisso", "always on"]
            .iter()
            .any(|n| nome.eq_ignore_ascii_case(n))
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KbRgbCatalog {
    #[serde(deserialize_with = "elenco")]
    pub effects: Vec<KbEffect>,
    pub brightness: KbRange,
    pub speed: KbRange,
}

impl KbRgbCatalog {
    pub fn effect(&self, id: i32) -> Option<&KbEffect> {
        self.effects.iter().find(|e| e.id == id)
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct KbBattery {
    pub level: i32,
    pub charging: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct KbPhysicalKey {
    pub label: String,
    /// Indice nella mappa del firmware; negativo se il tasto non si rimappa.
    pub slot: i32,
    /// Indice del LED, se il tasto ne ha uno.
    pub light: Option<i32>,
    /// Codice HID del tasto fisico.
    pub usage: u16,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct KbLayout {
    pub width: f32,
    pub height: f32,
    #[serde(deserialize_with = "elenco")]
    pub keys: Vec<KbPhysicalKey>,
}

impl KbLayout {
    pub fn key_for_slot(&self, slot: i32) -> Option<&KbPhysicalKey> {
        self.keys.iter().find(|k| k.slot == slot)
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct KbKeymap {
    pub layer: String,
    #[serde(deserialize_with = "mappa")]
    pub slots: HashMap<String, Value>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KbMacroLimits {
    pub slots: usize,
    pub storage_bytes: usize,
    pub min_delay_ms: i64,
    pub max_delay_ms: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct KbMacro {
    pub index: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub events: Vec<Value>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct KbKeyEntry {
    pub name: String,
    pub action: Value,
    pub aliases: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct KbSpecial {
    pub code: i64,
    pub label: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KbTravel {
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub rt_min: f64,
    pub rt_max: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KbMagSupports {
    pub actuation: bool,
    pub rapid_trigger: bool,
    pub separate_release: bool,
    pub continuous: bool,
    pub switch_axis: bool,
    pub dead_zones: bool,
    pub global_actuation: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KbMagGlobal {
    pub actuation_mm: Option<f64>,
    pub press_dead_mm: Option<f64>,
    pub release_dead_mm: Option<f64>,
    pub dead_zone_min: f64,
    pub dead_zone_max: f64,
    pub writable: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KbMagKey {
    pub actuation_mm: f64,
    pub rapid_trigger: bool,
    pub rt_press_mm: f64,
    pub rt_release_mm: f64,
    pub continuous: bool,
    pub locked: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct KbOption {
    pub value: i64,
    pub label: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KbMagnetic {
    /// "mm" oppure "percent".
    pub unit: String,
    pub travel: KbTravel,
    pub supports: KbMagSupports,
    pub writable: bool,
    pub blocked_reason: Option<String>,
    pub note: Option<String>,
    pub global: Option<KbMagGlobal>,
    #[serde(deserialize_with = "mappa")]
    pub slots: HashMap<String, KbMagKey>,
    pub switch_axes: Vec<KbOption>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct KbSocdPair {
    pub a: u16,
    pub b: u16,
    pub mode: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct KbSocd {
    pub writable: bool,
    pub readable: bool,
    pub modes: Vec<String>,
    pub pairs: Option<Vec<KbSocdPair>>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KbAdvAction {
    /// "keymap" (si assegna ai tasti) o "command" (scrittura diretta).
    pub via: String,
    pub writable: bool,
    pub max_mm: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KbVialCounts {
    pub tap_dance: usize,
    pub combos: usize,
    pub key_overrides: usize,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KbVial {
    pub writable: bool,
    pub counts: KbVialCounts,
    pub tap_dance: Vec<Value>,
    pub combos: Vec<Value>,
    pub key_overrides: Vec<Value>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KbAdvanced {
    pub socd: Option<KbSocd>,
    pub dks: Option<KbAdvAction>,
    pub mod_tap: Option<KbAdvAction>,
    pub toggle: Option<KbAdvAction>,
    pub vial: Option<KbVial>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct KbLight {
    pub light: i32,
    pub label: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KbPerKey {
    pub writable: bool,
    /// "device", "mirror" o "none".
    pub source: String,
    pub blocked_reason: Option<String>,
    #[serde(deserialize_with = "elenco")]
    pub keys: Vec<KbLight>,
    #[serde(deserialize_with = "mappa")]
    pub colors: HashMap<String, KbColor>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct KbZone {
    pub id: String,
    pub name: String,
    pub color: KbColor,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct KbZones {
    pub writable: bool,
    #[serde(deserialize_with = "elenco")]
    pub zones: Vec<KbZone>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KbKnob {
    pub counter_clockwise: i32,
    pub clockwise: Option<i32>,
    pub press: Option<i32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KbEncoder {
    pub writable: bool,
    pub note: Option<String>,
    pub blocked_reason: Option<String>,
    #[serde(deserialize_with = "elenco")]
    pub knobs: Vec<KbKnob>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct KbShape {
    pub id: String,
    pub shape: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct KbShapes {
    pub current: Option<String>,
    pub options: Vec<KbShape>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct KbModel {
    pub id: String,
    pub model: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct KbModels {
    pub chosen: Option<String>,
    pub options: Vec<KbModel>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct KbDefinition {
    pub needed: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KbCalibration {
    pub blocked_reason: Option<String>,
}

/// Fotografia della tastiera: vedi `openkey/API.md`.
#[derive(Clone, Debug, Default)]
pub struct KbSnapshot {
    pub key: String,
    pub protocol: Option<KbProtocol>,
    pub info: Option<KbDeviceInfo>,
    pub transport: String,
    pub caps: HashMap<String, KbCap>,
    pub layout: Option<KbLayout>,
    pub layers: Vec<String>,
    pub kinds_by_layer: HashMap<String, Vec<String>>,
    pub special_by_layer: HashMap<String, Vec<KbSpecial>>,
    pub layer_labels: HashMap<String, String>,
    pub initial_layer: String,
    pub keymaps: HashMap<String, KbKeymap>,
    pub macros: Option<Vec<KbMacro>>,
    pub macro_limits: Option<KbMacroLimits>,
    pub macro_error: Option<String>,
    pub rgb: Option<KbRgb>,
    pub rgb_catalog: Option<KbRgbCatalog>,
    pub rgb_error: Option<String>,
    pub battery: Option<KbBattery>,
    pub battery_error: Option<String>,
    pub polling: Option<u32>,
    pub polling_error: Option<String>,
    /// Solo le voci visibili.
    pub settings: Vec<Impostazione>,
    pub magnetic: Option<KbMagnetic>,
    pub advanced_keys: Option<KbAdvanced>,
    pub per_key_rgb: Option<KbPerKey>,
    pub light_zones: Option<KbZones>,
    pub encoder: Option<KbEncoder>,
    pub key_shapes: Option<KbShapes>,
    pub model_choices: Option<KbModels>,
    pub definition: Option<KbDefinition>,
    pub calibration: Option<KbCalibration>,
    pub backup_available: bool,
    /// Sezioni non lette o non riconosciute.
    pub read_errors: BTreeMap<String, String>,
    pub catalog: Vec<KbKeyEntry>,
}

fn sezione<T: DeserializeOwned + Default>(
    errori: &mut BTreeMap<String, String>,
    nome: &str,
    valore: &Value,
) -> T {
    if valore.is_null() {
        return T::default();
    }
    match T::deserialize(valore) {
        Ok(dati) => {
            errori.remove(nome);
            dati
        }
        Err(errore) => {
            errori.insert(nome.to_string(), format!("Dati non riconosciuti: {errore}"));
            T::default()
        }
    }
}

/// Sezione a voci indipendenti: si perde solo quella non riconosciuta.
fn voci<T: DeserializeOwned>(
    errori: &mut BTreeMap<String, String>,
    nome: &str,
    valore: &Value,
) -> HashMap<String, T> {
    if let Value::Object(oggetto) = valore {
        let lette: HashMap<String, T> = mappa(valore).unwrap_or_default();
        if lette.len() == oggetto.len() {
            errori.remove(nome);
        } else {
            errori.insert(nome.to_string(), "Alcune voci non sono riconosciute.".into());
        }
        return lette;
    }
    if !valore.is_null() {
        errori.insert(nome.to_string(), "Dati non riconosciuti.".into());
    }
    HashMap::new()
}

impl KbSnapshot {
    pub fn parse(valore: &Value) -> Result<Self, String> {
        let Some(oggetto) = valore.as_object() else {
            return Err("la fotografia non è un oggetto".into());
        };
        let mut foto = Self::default();
        foto.update(oggetto);
        if foto.key.is_empty() {
            return Err("manca la chiave della tastiera".into());
        }
        Ok(foto)
    }

    /// Aggiorna lo stato con le sezioni presenti: serve sia per `connect` sia
    /// per le risposte delle scritture (`keymap`, `magnetic`, `snapshot`, ...).
    pub fn update(&mut self, dati: &Map<String, Value>) {
        // Una risposta "snapshot" sostituisce tutto; il catalogo non cambia.
        if let Some(foto) = dati.get("snapshot").and_then(Value::as_object) {
            let catalogo = std::mem::take(&mut self.catalog);
            *self = Self::default();
            self.catalog = catalogo;
            self.update(foto);
            return;
        }
        for (nome, v) in dati {
            let e = &mut self.read_errors;
            match nome.as_str() {
                "key" => self.key = sezione(e, nome, v),
                "protocol" => self.protocol = sezione(e, nome, v),
                "info" => self.info = sezione(e, nome, v),
                "transport" => self.transport = sezione(e, nome, v),
                "caps" => self.caps = voci(e, nome, v),
                "layout" => self.layout = sezione(e, nome, v),
                "layers" => self.layers = sezione(e, nome, v),
                "kindsByLayer" => {
                    self.kinds_by_layer = voci::<Vec<Value>>(e, nome, v)
                        .into_iter()
                        .map(|(livello, v)| (livello, elementi(v.into())))
                        .collect()
                }
                "specialByLayer" => {
                    self.special_by_layer = voci::<Vec<Value>>(e, nome, v)
                        .into_iter()
                        .map(|(livello, v)| (livello, elementi(v.into())))
                        .collect()
                }
                "layerLabels" => self.layer_labels = sezione(e, nome, v),
                "initialLayer" => self.initial_layer = sezione(e, nome, v),
                "keymaps" => self.keymaps = voci(e, nome, v),
                // Risposta di una scrittura: un solo livello.
                "keymap" => {
                    let mappa: Option<KbKeymap> = sezione(e, nome, v);
                    if let Some(mappa) = mappa {
                        self.keymaps.insert(mappa.layer.clone(), mappa);
                    }
                }
                "macros" => self.macros = sezione(e, nome, v),
                "macroLimits" => self.macro_limits = sezione(e, nome, v),
                "macroError" => self.macro_error = sezione(e, nome, v),
                "rgb" => self.rgb = sezione(e, nome, v),
                "rgbCatalog" => self.rgb_catalog = sezione(e, nome, v),
                "rgbError" => self.rgb_error = sezione(e, nome, v),
                "battery" => {
                    self.battery = sezione(e, nome, v);
                    self.battery_error = None;
                }
                "batteryError" => self.battery_error = sezione(e, nome, v),
                "polling" => {
                    self.polling = sezione(e, nome, v);
                    self.polling_error = None;
                    // La voce "pollingRate" mostra lo stesso valore.
                    if let (Some(hz), Some(voce)) = (
                        self.polling,
                        self.settings.iter_mut().find(|s| s.id == "pollingRate"),
                    ) {
                        voce.value = json!(hz);
                    }
                }
                "pollingError" => self.polling_error = sezione(e, nome, v),
                "settings" => {
                    self.settings = match v {
                        Value::Array(voci) => {
                            let visibili = voci
                                .iter()
                                .filter(|s| s.get("visible") != Some(&Value::Bool(false)))
                                .cloned()
                                .collect();
                            elementi(Value::Array(visibili))
                        }
                        _ => Vec::new(),
                    }
                }
                "magnetic" => self.magnetic = sezione(e, nome, v),
                "advancedKeys" => self.advanced_keys = sezione(e, nome, v),
                "perKeyRgb" => self.per_key_rgb = sezione(e, nome, v),
                "lightZones" => self.light_zones = sezione(e, nome, v),
                "encoder" => self.encoder = sezione(e, nome, v),
                "keyShapes" => self.key_shapes = sezione(e, nome, v),
                "modelChoices" => self.model_choices = sezione(e, nome, v),
                "definition" => self.definition = sezione(e, nome, v),
                "calibration" => self.calibration = sezione(e, nome, v),
                "backupAvailable" => self.backup_available = sezione(e, nome, v),
                "readErrors" => {
                    let letti: BTreeMap<String, String> = sezione(e, nome, v);
                    self.read_errors.extend(letti);
                }
                "catalog" => self.catalog = elementi(v.clone()),
                _ => {}
            }
        }
    }

    pub fn display_name(&self) -> String {
        [
            self.info.as_ref().map(|i| i.model.as_str()),
            self.protocol.as_ref().map(|p| p.name.as_str()),
        ]
        .into_iter()
        .flatten()
        .find(|nome| !nome.trim().is_empty())
        .unwrap_or(&self.key)
        .to_string()
    }

    pub fn transport(&self) -> String {
        let raw = self
            .info
            .as_ref()
            .map(|info| info.transport.as_str())
            .filter(|t| !t.is_empty())
            .unwrap_or(&self.transport);
        match raw {
            "usb" => "USB".into(),
            "2.4ghz" => "Wireless 2.4 GHz".into(),
            "bluetooth" => "Bluetooth".into(),
            "" => "Sconosciuto".into(),
            other => other.to_string(),
        }
    }

    pub fn firmware_version(&self) -> Option<String> {
        self.info.as_ref()?.firmware.as_ref()?.version.clone()
    }

    pub fn supports(&self, feature: &str) -> bool {
        self.caps.get(feature).is_some_and(|cap| cap.available)
    }

    pub fn can_write(&self, feature: &str) -> bool {
        self.caps.get(feature).is_some_and(|cap| cap.write)
    }

    /// Il livello si può scrivere (il base e gli Fn hanno permessi distinti).
    pub fn can_write_layer(&self, layer: &str) -> bool {
        self.can_write(if layer == "base" { "keymap" } else { "fnLayer" })
    }

    pub fn layer_label(&self, layer: &str) -> String {
        self.layer_labels
            .get(layer)
            .cloned()
            .unwrap_or_else(|| layer.to_string())
    }

    pub fn kinds(&self, layer: &str) -> Vec<String> {
        self.kinds_by_layer
            .get(layer)
            .cloned()
            .unwrap_or_else(|| vec!["default".into(), "keyboard".into()])
    }

    pub fn specials(&self, layer: &str) -> &[KbSpecial] {
        self.special_by_layer.get(layer).map_or(&[], Vec::as_slice)
    }

    /// Azione letta dalla tastiera (`default` se il livello non la indica).
    pub fn device_action(&self, layer: &str, slot: i32) -> Value {
        self.keymaps
            .get(layer)
            .and_then(|m| m.slots.get(&slot.to_string()))
            .cloned()
            .unwrap_or_else(|| json!({ "kind": "default" }))
    }

    /// Voci del catalogo di un certo tipo, con il valore del campo indicato.
    pub fn catalog_of<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = &'a KbKeyEntry> {
        self.catalog
            .iter()
            .filter(move |e| e.action.get("kind").and_then(Value::as_str) == Some(kind))
    }

    /// Nome di un tasto della pagina HID 0x07.
    pub fn key_name(&self, usage: u16) -> String {
        self.catalog_of("keyboard")
            .find(|e| {
                e.action.get("usage").and_then(Value::as_u64) == Some(u64::from(usage))
                    && e.action
                        .get("modifiers")
                        .and_then(Value::as_u64)
                        .unwrap_or(0)
                        == 0
            })
            .map(|e| e.name.clone())
            .or_else(|| {
                // Senza catalogo resta la legenda stampata sulla tastiera.
                let layout = self.layout.as_ref()?;
                let key = layout.keys.iter().find(|k| k.usage == usage && usage != 0)?;
                (!key.label.is_empty()).then(|| key.label.clone())
            })
            .unwrap_or_else(|| format!("0x{usage:02X}"))
    }

    fn usage_name(&self, kind: &str, usage: u64) -> String {
        self.catalog_of(kind)
            .find(|e| e.action.get("usage").and_then(Value::as_u64) == Some(usage))
            .map(|e| e.name.clone())
            .unwrap_or_else(|| {
                let tipo = if kind == "system" { "Sistema" } else { "Media" };
                format!("{tipo} 0x{usage:02X}")
            })
    }

    pub fn action_label(&self, action: &Value) -> String {
        let num = |nome: &str| action.get(nome).and_then(Value::as_u64).unwrap_or(0);
        let testo = |nome: &str| action.get(nome).and_then(Value::as_str).unwrap_or("");
        match action.get("kind").and_then(Value::as_str).unwrap_or("default") {
            "default" => "Predefinito".into(),
            "disabled" => "Disabilitato".into(),
            "keyboard" => {
                let mods = num("modifiers") as u8;
                let mut parti: Vec<String> = MODIFIERS
                    .iter()
                    .enumerate()
                    .filter(|(bit, _)| mods & (1 << bit) != 0)
                    .map(|(_, nome)| nome.to_string())
                    .collect();
                if num("usage") != 0 {
                    parti.push(self.key_name(num("usage") as u16));
                }
                if parti.is_empty() {
                    "Nessun tasto".into()
                } else {
                    parti.join("+")
                }
            }
            "consumer" => self.usage_name("consumer", num("usage")),
            "system" => self.usage_name("system", num("usage")),
            "mouse" => MOUSE_ACTIONS
                .iter()
                .find(|(id, _)| *id == testo("action"))
                .map_or_else(|| format!("Mouse {}", testo("action")), |(_, n)| n.to_string()),
            "macro" => format!("Macro {}", num("index") + 1),
            "layer" => {
                let n = num("layer") as usize;
                let nome = self
                    .layers
                    .get(n)
                    .map_or_else(|| n.to_string(), |l| self.layer_label(l));
                if testo("mode") == "toggle" {
                    format!("Alterna {nome}")
                } else {
                    format!("Livello {nome}")
                }
            }
            "special" => match testo("label") {
                "" => format!("Speciale 0x{:X}", num("code")),
                label => label.to_string(),
            },
            "tap-hold" => format!(
                "{} / {}",
                self.key_name(num("tap") as u16),
                self.key_name(num("hold") as u16)
            ),
            "key-toggle" => format!("On/off {}", self.key_name(num("usage") as u16)),
            "dynamic" => "DKS".into(),
            "raw" => match testo("label") {
                "" => "Personalizzato".into(),
                label => label.to_string(),
            },
            altro => altro.to_string(),
        }
    }

    /// Testo leggibile per un evento di macro.
    pub fn macro_event_label(&self, event: &Value) -> String {
        let down = event.get("down").and_then(Value::as_bool).unwrap_or(false);
        let verso = if down { "Premi" } else { "Rilascia" };
        match event.get("type").and_then(Value::as_str).unwrap_or("") {
            "delay" => "Attesa".into(),
            "key" => {
                let usage = event.get("usage").and_then(Value::as_u64).unwrap_or(0) as u16;
                format!("{verso} {}", self.key_name(usage))
            }
            "mouse" => {
                let button = match event.get("button").and_then(Value::as_str) {
                    Some("right") => "destro",
                    Some("middle") => "centrale",
                    _ => "sinistro",
                };
                format!("{verso} mouse {button}")
            }
            altro => altro.to_string(),
        }
    }
}

/// Bit 0 = Ctrl sinistro ... bit 7 = Win destro.
pub const MODIFIERS: [&str; 8] = [
    "Ctrl", "Shift", "Alt", "Win", "Ctrl dx", "Shift dx", "AltGr", "Win dx",
];

pub const MOUSE_ACTIONS: [(&str, &str); 8] = [
    ("left", "Click sinistro"),
    ("right", "Click destro"),
    ("middle", "Click centrale"),
    ("left+right", "Doppio click"),
    ("back", "Mouse indietro"),
    ("forward", "Mouse avanti"),
    ("wheel-up", "Rotella su"),
    ("wheel-down", "Rotella giù"),
];

// ---------------------------------------------------------------------------
// Worker
// ---------------------------------------------------------------------------

pub enum KbCmd {
    Scan,
    Connect(String),
    /// Rilegge la tastiera già collegata.
    Reread(String),
    Write {
        key: String,
        action: String,
        value: Value,
    },
    Disconnect(String),
    Shutdown,
}

pub enum KbEvent {
    Scanned(Vec<KbCard>),
    ScanFailed(String),
    Connected(Box<KbSnapshot>),
    ConnectFailed(String),
    Reread(Result<Box<KbSnapshot>, String>),
    Written {
        action: String,
        request: Value,
        reply: Value,
    },
    WriteFailed {
        error: String,
        /// Lo stato vero della tastiera, riletto dopo l'errore.
        snapshot: Option<Box<KbSnapshot>>,
    },
}

pub struct KeyboardWorker {
    tx: Sender<KbCmd>,
    rx: Receiver<KbEvent>,
}

impl KeyboardWorker {
    pub fn start(runtime: MouseRuntime) -> Self {
        let (tx, cmd_rx) = channel::<KbCmd>();
        let (ev_tx, rx) = channel::<KbEvent>();
        std::thread::Builder::new()
            .name("openkey-worker".into())
            .spawn(move || worker(cmd_rx, ev_tx, runtime))
            .expect("thread worker tastiere");
        Self { tx, rx }
    }

    pub fn send(&self, cmd: KbCmd) {
        let _ = self.tx.send(cmd);
    }

    pub fn try_recv(&self) -> Option<KbEvent> {
        self.rx.try_recv().ok()
    }

    #[cfg(test)]
    pub fn recv(&self) -> KbEvent {
        self.rx
            .recv_timeout(std::time::Duration::from_secs(300))
            .expect("risposta del worker tastiere")
    }
}

fn open(runtime: &MouseRuntime, key: &str) -> Result<Box<KbSnapshot>, String> {
    let reply = runtime.call_keyboard("connect", Some(key.to_string()))?;
    serde_json::from_str::<Value>(&reply)
        .map_err(|e| e.to_string())
        .and_then(|v| KbSnapshot::parse(&v))
        .map(Box::new)
        .map_err(|e| format!("Risposta connessione non valida: {e}"))
}

fn worker(rx: Receiver<KbCmd>, tx: Sender<KbEvent>, runtime: MouseRuntime) {
    let mut connected: Option<String> = None;
    let disconnect = |key: &str| {
        let _ = runtime.call_keyboard("disconnect", Some(key.to_string()));
    };
    while let Ok(cmd) = rx.recv() {
        let event = match cmd {
            KbCmd::Shutdown => {
                if let Some(key) = connected.take() {
                    disconnect(&key);
                }
                break;
            }
            KbCmd::Disconnect(key) => {
                disconnect(&key);
                if connected.as_deref() == Some(key.as_str()) {
                    connected = None;
                }
                continue;
            }
            KbCmd::Scan => match runtime.call_keyboard("listDevices", None).and_then(|reply| {
                serde_json::from_str::<Vec<KbCard>>(&reply)
                    .map_err(|e| format!("Risposta scansione non valida: {e}"))
            }) {
                Ok(cards) => KbEvent::Scanned(cards),
                Err(error) => KbEvent::ScanFailed(error),
            },
            KbCmd::Connect(key) => match open(&runtime, &key) {
                Ok(snapshot) => {
                    connected = Some(key);
                    KbEvent::Connected(snapshot)
                }
                Err(error) => KbEvent::ConnectFailed(error),
            },
            KbCmd::Reread(key) => KbEvent::Reread(open(&runtime, &key)),
            KbCmd::Write { key, action, value } => {
                let arg = json!({ "key": key, "action": action, "value": value }).to_string();
                match runtime.call_keyboard("write", Some(arg)).and_then(|reply| {
                    serde_json::from_str::<Value>(&reply)
                        .map_err(|e| format!("Risposta non valida: {e}"))
                }) {
                    Ok(reply) => KbEvent::Written {
                        action,
                        request: value,
                        reply,
                    },
                    Err(error) => KbEvent::WriteFailed {
                        error,
                        snapshot: open(&runtime, &key).ok(),
                    },
                }
            }
        };
        let _ = tx.send(event);
    }
}
