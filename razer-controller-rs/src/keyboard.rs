#![allow(dead_code)]
//! Tastiere: worker del bundle OpenKey (`openkey/dist/bundle.js`) e modello dati.
//!
//! I protocolli delle tastiere vengono dalla libreria OpenKey (MIT), eseguita in
//! QuickJS nello stesso runtime del bundle OpenMouse.

use crate::openmouse::MouseRuntime;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KbCandidate {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub score: i64,
    #[serde(default)]
    pub status: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KbCard {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub vendor_id: u16,
    #[serde(default)]
    pub product_id: u16,
    #[serde(default)]
    pub product_name: String,
    #[serde(default)]
    pub manufacturer: String,
    #[serde(default)]
    pub transport_hint: String,
    #[serde(default)]
    pub candidates: Vec<KbCandidate>,
}

impl KbCard {
    pub fn best_candidate(&self) -> Option<&KbCandidate> {
        self.candidates.first()
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KbCap {
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub read: String,
    #[serde(default)]
    pub write: bool,
    #[serde(default)]
    pub available: bool,
    #[serde(default)]
    pub blocked_reason: Option<String>,
    #[serde(default)]
    pub value: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KbProtocol {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct KbFirmware {
    #[serde(default)]
    pub version: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KbIdentity {
    #[serde(default)]
    pub product_name: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct KbProtocolName {
    #[serde(default)]
    pub name: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KbDeviceInfo {
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub transport: String,
    #[serde(default)]
    pub firmware: Option<KbFirmware>,
    #[serde(default)]
    pub identity: Option<KbIdentity>,
    #[serde(default)]
    pub protocol: Option<KbProtocolName>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct KbColor {
    #[serde(default)]
    pub r: i32,
    #[serde(default)]
    pub g: i32,
    #[serde(default)]
    pub b: i32,
}

impl KbColor {
    pub fn hex(&self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r.clamp(0, 255), self.g.clamp(0, 255), self.b.clamp(0, 255))
    }
    pub fn to_egui(&self) -> eframe::egui::Color32 {
        eframe::egui::Color32::from_rgb(
            self.r.clamp(0, 255) as u8,
            self.g.clamp(0, 255) as u8,
            self.b.clamp(0, 255) as u8,
        )
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct KbRgb {
    #[serde(default)]
    pub effect: i32,
    #[serde(default)]
    pub color: KbColor,
    #[serde(default)]
    pub colorful: bool,
    #[serde(default)]
    pub color2: Option<KbColor>,
    #[serde(default)]
    pub brightness: i32,
    #[serde(default)]
    pub speed: i32,
    #[serde(default)]
    pub direction: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct KbRange {
    #[serde(default)]
    pub min: i32,
    #[serde(default)]
    pub max: i32,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct KbEffectControls {
    #[serde(default)]
    pub color: bool,
    #[serde(default)]
    pub color2: Option<bool>,
    #[serde(default)]
    pub colorful: bool,
    #[serde(default)]
    pub brightness: bool,
    #[serde(default)]
    pub speed: bool,
    #[serde(default)]
    pub direction: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct KbEffect {
    #[serde(default)]
    pub id: i32,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub controls: KbEffectControls,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KbRgbCatalog {
    #[serde(default)]
    pub effects: Vec<KbEffect>,
    #[serde(default)]
    pub brightness: KbRange,
    #[serde(default)]
    pub speed: KbRange,
    #[serde(default)]
    pub off_effect: Option<i32>,
    #[serde(default)]
    pub custom_effect: Option<i32>,
}

impl KbRgbCatalog {
    pub fn effect(&self, id: i32) -> Option<&KbEffect> {
        self.effects.iter().find(|e| e.id == id)
    }
    pub fn brightness_range(&self) -> (i32, i32) {
        let max = if self.brightness.max > 0 { self.brightness.max } else { 5 };
        (self.brightness.min, max)
    }
    pub fn speed_range(&self) -> (i32, i32) {
        let max = if self.speed.max > 0 { self.speed.max } else { 5 };
        (self.speed.min, max)
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct KbBattery {
    #[serde(default)]
    pub level: i32,
    #[serde(default)]
    pub charging: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct KbPhysicalKey {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub slot: u32,
    #[serde(default)]
    pub light: Option<i32>,
    #[serde(default)]
    pub usage: u16,
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default, rename = "w")]
    pub w: f32,
    #[serde(default, rename = "h")]
    pub h: f32,
    #[serde(default)]
    pub angle: Option<f32>,
    #[serde(default, rename = "fnLocked")]
    pub fn_locked: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct KbLayout {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub width: f32,
    #[serde(default)]
    pub height: f32,
    #[serde(default)]
    pub keys: Vec<KbPhysicalKey>,
}

impl KbLayout {
    pub fn key_for_slot(&self, slot: u32) -> Option<&KbPhysicalKey> {
        self.keys.iter().find(|k| k.slot == slot)
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct KbKeymap {
    #[serde(default)]
    pub layer: String,
    #[serde(default)]
    pub slots: HashMap<String, Value>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KbMacroLimits {
    #[serde(default)]
    pub slots: usize,
    #[serde(default)]
    pub storage_bytes: usize,
    #[serde(default)]
    pub min_delay_ms: i64,
    #[serde(default)]
    pub max_delay_ms: i64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KbMacro {
    #[serde(default)]
    pub index: usize,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub events: Vec<Value>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct KbKeyEntry {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub action: Value,
    #[serde(default)]
    pub aliases: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct KbSpecial {
    #[serde(default)]
    pub code: i64,
    #[serde(default)]
    pub label: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KbSnapshot {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub protocol: Option<KbProtocol>,
    #[serde(default)]
    pub info: Option<KbDeviceInfo>,
    #[serde(default)]
    pub transport: String,
    #[serde(default)]
    pub caps: HashMap<String, KbCap>,
    #[serde(default)]
    pub layout: Option<KbLayout>,
    #[serde(default)]
    pub layers: Vec<String>,
    #[serde(default)]
    pub kinds: Vec<String>,
    #[serde(default)]
    pub special: Vec<KbSpecial>,
    #[serde(default)]
    pub keymaps: HashMap<String, KbKeymap>,
    #[serde(default)]
    pub macros: Option<Vec<KbMacro>>,
    #[serde(default)]
    pub macro_limits: Option<KbMacroLimits>,
    #[serde(default)]
    pub rgb_catalog: Option<KbRgbCatalog>,
    #[serde(default)]
    pub rgb: Option<KbRgb>,
    #[serde(default)]
    pub battery: Option<KbBattery>,
    #[serde(default)]
    pub polling: Option<u32>,
    #[serde(default)]
    pub catalog: Vec<KbKeyEntry>,
    #[serde(default)]
    pub macro_error: Option<String>,
    #[serde(default)]
    pub rgb_error: Option<String>,
    #[serde(default)]
    pub battery_error: Option<String>,
    #[serde(default)]
    pub polling_error: Option<String>,
}

impl KbSnapshot {
    pub fn display_name(&self) -> String {
        if let Some(info) = &self.info {
            if !info.model.trim().is_empty() {
                return info.model.clone();
            }
            if let Some(identity) = &info.identity {
                if !identity.product_name.trim().is_empty() {
                    return identity.product_name.clone();
                }
            }
        }
        if let Some(protocol) = &self.protocol {
            if !protocol.name.trim().is_empty() {
                return protocol.name.clone();
            }
        }
        self.key.clone()
    }

    pub fn transport(&self) -> String {
        let raw = self
            .info
            .as_ref()
            .map(|info| info.transport.as_str())
            .filter(|t| !t.is_empty())
            .unwrap_or(self.transport.as_str());
        match raw {
            "usb" => "USB".into(),
            "2.4ghz" => "Wireless 2.4 GHz".into(),
            "bluetooth" => "Bluetooth".into(),
            "" => "Sconosciuto".into(),
            other => other.to_string(),
        }
    }

    pub fn firmware_version(&self) -> Option<String> {
        self.info
            .as_ref()
            .and_then(|info| info.firmware.as_ref())
            .and_then(|firmware| firmware.version.clone())
    }

    pub fn supports(&self, feature: &str) -> bool {
        self.caps.get(feature).is_some_and(|cap| cap.available)
    }

    pub fn can_write(&self, feature: &str) -> bool {
        self.caps.get(feature).is_some_and(|cap| cap.write)
    }

    pub fn can_read(&self, feature: &str) -> bool {
        self.caps.get(feature).is_some_and(|cap| cap.read != "none")
    }

    pub fn supports_kind(&self, kind: &str) -> bool {
        self.kinds.iter().any(|k| k == kind)
    }

    pub fn key_entry(&self, id: &str) -> Option<&KbKeyEntry> {
        self.catalog.iter().find(|entry| entry.id == id)
    }

    pub fn key_name(&self, usage: u16) -> String {
        self.catalog
            .iter()
            .find(|entry| {
                entry.action.get("kind").and_then(Value::as_str) == Some("keyboard")
                    && entry.action.get("usage").and_then(Value::as_u64) == Some(usage as u64)
                    && entry
                        .action
                        .get("modifiers")
                        .and_then(Value::as_u64)
                        .unwrap_or(0)
                        == 0
            })
            .map(|entry| entry.name.clone())
            .unwrap_or_else(|| format!("0x{usage:02X}"))
    }

    pub fn action_label(&self, action: &Value) -> String {
        let kind = action.get("kind").and_then(Value::as_str).unwrap_or("default");
        match kind {
            "default" => "Predefinito".into(),
            "disabled" => "Disabilitato".into(),
            "keyboard" => {
                let usage = action.get("usage").and_then(Value::as_u64).unwrap_or(0) as u16;
                let mods = action.get("modifiers").and_then(Value::as_u64).unwrap_or(0) as u8;
                let mut parts = Vec::new();
                for (bit, name) in [
                    (0x01, "Ctrl"),
                    (0x02, "Shift"),
                    (0x04, "Alt"),
                    (0x08, "Win"),
                    (0x10, "RCtrl"),
                    (0x20, "RShift"),
                    (0x40, "RAlt"),
                    (0x80, "RWin"),
                ] {
                    if mods & bit != 0 {
                        parts.push(name.to_string());
                    }
                }
                if usage != 0 {
                    parts.push(self.key_name(usage));
                }
                if parts.is_empty() {
                    "Tasto".into()
                } else {
                    parts.join("+")
                }
            }
            "consumer" => {
                let usage = action.get("usage").and_then(Value::as_u64).unwrap_or(0);
                self.catalog
                    .iter()
                    .find(|entry| {
                        entry.action.get("kind").and_then(Value::as_str) == Some("consumer")
                            && entry.action.get("usage").and_then(Value::as_u64) == Some(usage)
                    })
                    .map(|entry| entry.name.clone())
                    .unwrap_or_else(|| format!("Media 0x{usage:02X}"))
            }
            "system" => "Sistema".into(),
            "mouse" => {
                let name = action.get("action").and_then(Value::as_str).unwrap_or("mouse");
                format!("Mouse {name}")
            }
            "macro" => {
                let index = action.get("index").and_then(Value::as_u64).unwrap_or(0);
                format!("Macro {}", index + 1)
            }
            "layer" => {
                let layer = action.get("layer").and_then(Value::as_u64).unwrap_or(0);
                format!("Layer {layer}")
            }
            "special" => action
                .get("label")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| {
                    let code = action.get("code").and_then(Value::as_i64).unwrap_or(0);
                    format!("Speciale 0x{code:X}")
                }),
            "tap-hold" => "Tap / Hold".into(),
            "key-toggle" => "Tasto on/off".into(),
            "dynamic" => "Tasto dinamico".into(),
            "raw" => "Personalizzato".into(),
            other => other.to_string(),
        }
    }
}

// ---------------------------------------------------------------------------
// Worker
// ---------------------------------------------------------------------------

pub enum KbCmd {
    Scan,
    Connect(String),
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
    Written { action: String, value: Value },
    WriteFailed(String),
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

    pub fn scan(&self) {
        let _ = self.tx.send(KbCmd::Scan);
    }

    pub fn connect(&self, key: &str) {
        let _ = self.tx.send(KbCmd::Connect(key.to_string()));
    }

    pub fn write(&self, key: &str, action: &str, value: Value) {
        let _ = self.tx.send(KbCmd::Write {
            key: key.to_string(),
            action: action.to_string(),
            value,
        });
    }

    pub fn disconnect(&self, key: &str) {
        let _ = self.tx.send(KbCmd::Disconnect(key.to_string()));
    }

    pub fn shutdown(&self) {
        let _ = self.tx.send(KbCmd::Shutdown);
    }

    pub fn try_recv(&self) -> Option<KbEvent> {
        self.rx.try_recv().ok()
    }
}

fn worker(rx: Receiver<KbCmd>, tx: Sender<KbEvent>, runtime: MouseRuntime) {
    let mut connected: Option<String> = None;
    while let Ok(cmd) = rx.recv() {
        match cmd {
            KbCmd::Shutdown => {
                if let Some(key) = connected.take() {
                    let _ = runtime.call_keyboard("disconnect", Some(json!(key).to_string()));
                }
                break;
            }
            KbCmd::Scan => match runtime.call_keyboard("listDevices", None) {
                Ok(reply) => match serde_json::from_str::<Vec<KbCard>>(&reply) {
                    Ok(cards) => {
                        let _ = tx.send(KbEvent::Scanned(cards));
                    }
                    Err(error) => {
                        let _ = tx.send(KbEvent::ScanFailed(format!(
                            "Risposta scansione non valida: {error}"
                        )));
                    }
                },
                Err(error) => {
                    let _ = tx.send(KbEvent::ScanFailed(error));
                }
            },
            KbCmd::Connect(key) => {
                match runtime.call_keyboard("connect", Some(json!(key).to_string())) {
                    Ok(reply) => match serde_json::from_str::<KbSnapshot>(&reply) {
                        Ok(snapshot) => {
                            connected = Some(key);
                            let _ = tx.send(KbEvent::Connected(Box::new(snapshot)));
                        }
                        Err(error) => {
                            let _ = tx.send(KbEvent::ConnectFailed(format!(
                                "Risposta connessione non valida: {error}"
                            )));
                        }
                    },
                    Err(error) => {
                        let _ = tx.send(KbEvent::ConnectFailed(error));
                    }
                }
            }
            KbCmd::Write {
                key,
                action,
                value,
            } => {
                let arg = json!({ "key": key, "action": action, "value": value }).to_string();
                match runtime.call_keyboard("write", Some(arg)) {
                    Ok(reply) => {
                        let result: Value =
                            serde_json::from_str(&reply).unwrap_or(Value::Null);
                        let _ = tx.send(KbEvent::Written {
                            action,
                            value: result,
                        });
                    }
                    Err(error) => {
                        let _ = tx.send(KbEvent::WriteFailed(error));
                    }
                }
            }
            KbCmd::Disconnect(key) => {
                let _ = runtime.call_keyboard("disconnect", Some(json!(key).to_string()));
                if connected.as_deref() == Some(key.as_str()) {
                    connected = None;
                }
            }
        }
    }
}

/// Testo leggibile per un evento di macro.
pub fn macro_event_label(event: &Value, snapshot: &KbSnapshot) -> String {
    match event.get("type").and_then(Value::as_str).unwrap_or("") {
        "delay" => {
            let ms = event.get("ms").and_then(Value::as_i64).unwrap_or(0);
            format!("Attesa {ms} ms")
        }
        "key" => {
            let usage = event.get("usage").and_then(Value::as_u64).unwrap_or(0) as u16;
            let down = event.get("down").and_then(Value::as_bool).unwrap_or(false);
            format!("{} {}", if down { "Giù" } else { "Su" }, snapshot.key_name(usage))
        }
        "mouse" => {
            let button = event.get("button").and_then(Value::as_str).unwrap_or("left");
            let down = event.get("down").and_then(Value::as_bool).unwrap_or(false);
            format!("Mouse {button} {}", if down { "giù" } else { "su" })
        }
        other => other.to_string(),
    }
}
