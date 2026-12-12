//! Gestione della configurazione e persistenza JSON.
//! Mantiene lo stesso formato e gli stessi percorsi del progetto Python.

use serde_json::{json, Map, Value};
use std::fs;
use std::path::PathBuf;

pub fn defaults() -> Value {
    json!({
        "theme": "dark",
        "active_profile": "Gaming",
        "profiles": {
            "Gaming": {
                "dpi": 1600,
                "dpi_stages": [400, 800, 1600, 3200, 6400],
                "polling_rate": 1000,
                "remapping": {
                    "button_left": {"type": "default", "action": "left_click"},
                    "button_right": {"type": "default", "action": "right_click"},
                    "button_middle": {"type": "default", "action": "middle_click"},
                    "button_x1": {"type": "default", "action": "back"},
                    "button_x2": {"type": "default", "action": "forward"}
                }
            },
            "Lavoro": {
                "dpi": 800,
                "dpi_stages": [400, 800, 1200, 1600],
                "polling_rate": 500,
                "remapping": {
                    "button_left": {"type": "default", "action": "left_click"},
                    "button_right": {"type": "default", "action": "right_click"},
                    "button_middle": {"type": "default", "action": "middle_click"},
                    "button_x1": {"type": "key_combo", "keys": ["ctrl", "c"], "label": "Copia"},
                    "button_x2": {"type": "key_combo", "keys": ["ctrl", "v"], "label": "Incolla"}
                }
            }
        },
        "autoclicker": {
            "interval_ms": 50,
            "randomize": true,
            "random_jitter_ms": 10,
            "button": "left",
            "toggle_hotkey": "F6"
        },
        "hotkeys": {
            "switch_profile": "F7",
            "autoclicker_toggle": "F6",
            "macro_record_toggle": "F9",
            "macro_play_toggle": "F10"
        },
        "macros": {
            "Esempio Rapid Fire": {
                "name": "Esempio Rapid Fire",
                "loop_count": 5,
                "actions": [
                    {"type": "mouse_down", "button": "left", "delay": 0.05},
                    {"type": "mouse_up", "button": "left", "delay": 0.05}
                ]
            }
        },
        "notifications": {
            "battery_low_warning": true,
            "battery_threshold": 20
        }
    })
}

fn deep_update(base: &mut Value, update: &Value) {
    if let (Some(base_map), Some(update_map)) = (base.as_object_mut(), update.as_object()) {
        for (key, value) in update_map {
            match base_map.get_mut(key) {
                Some(slot) if slot.is_object() && value.is_object() => deep_update(slot, value),
                _ => {
                    base_map.insert(key.clone(), value.clone());
                }
            }
        }
    }
}

/// Percorso del file di configurazione: accanto all'eseguibile se presente,
/// altrimenti nella cartella utente (%APPDATA% su Windows).
pub fn default_config_path() -> PathBuf {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("settings.json"));
        }
    }
    candidates.push(PathBuf::from("settings.json"));
    // Permette di usare il settings.json del repository lancinado `cargo run`.
    candidates.push(PathBuf::from("..").join("settings.json"));

    for candidate in candidates {
        if candidate.exists() {
            return candidate;
        }
    }

    if let Ok(appdata) = std::env::var("APPDATA") {
        return PathBuf::from(appdata)
            .join("RazerViperController")
            .join("settings.json");
    }
    PathBuf::from("settings.json")
}

#[derive(Clone, Debug)]
pub struct AutoConfig {
    pub interval_ms: i64,
    pub randomize: bool,
    pub jitter_ms: i64,
    pub button: String,
}

pub struct Settings {
    pub path: PathBuf,
    pub data: Value,
}

impl Settings {
    pub fn load(path: PathBuf) -> Self {
        let data = match fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<Value>(&text) {
                Ok(loaded) => {
                    let mut base = defaults();
                    deep_update(&mut base, &loaded);
                    base
                }
                Err(e) => {
                    eprintln!("[Settings] Errore caricamento configurazione ({e}). Uso i default.");
                    defaults()
                }
            },
            Err(_) => defaults(),
        };

        let settings = Settings { path, data };
        if !settings.path.exists() {
            settings.save();
        }
        settings
    }

    pub fn save(&self) {
        if let Some(dir) = self.path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let text = serde_json::to_string_pretty(&self.data).unwrap_or_else(|_| "{}".into());
        if let Err(e) = fs::write(&self.path, text) {
            eprintln!("[Settings] Errore salvataggio configurazione: {e}");
        }
    }

    /// Il tema è unico: il campo resta nei file salvati per compatibilità.
    #[allow(dead_code)]
    pub fn theme(&self) -> String {
        self.data
            .get("theme")
            .and_then(Value::as_str)
            .unwrap_or("dark")
            .to_string()
    }

    /// Il tema chiaro non esiste piu': il setter resta per compatibilita' con
    /// i file salvati e viene usato nelle prove.
    #[allow(dead_code)]
    pub fn set_theme(&mut self, theme: &str) {
        self.data["theme"] = json!(theme);
        self.save();
    }

    pub fn active_profile_name(&self) -> String {
        self.data
            .get("active_profile")
            .and_then(Value::as_str)
            .unwrap_or("Gaming")
            .to_string()
    }

    pub fn profiles(&self) -> Map<String, Value> {
        self.data
            .get("profiles")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default()
    }

    pub fn profile_names(&self) -> Vec<String> {
        self.data
            .get("profiles")
            .and_then(Value::as_object)
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default()
    }

    pub fn profile(&self, name: &str) -> Value {
        self.data
            .get("profiles")
            .and_then(|p| p.get(name))
            .cloned()
            .unwrap_or_else(|| defaults()["profiles"]["Gaming"].clone())
    }

    pub fn active_profile(&self) -> Value {
        self.profile(&self.active_profile_name())
    }

    pub fn set_active_profile_name(&mut self, name: &str) {
        let exists = self
            .data
            .get("profiles")
            .and_then(|p| p.get(name))
            .is_some();
        if exists {
            self.data["active_profile"] = json!(name);
            self.save();
        }
    }

    pub fn update_active_profile(&mut self, key: &str, value: Value) {
        let name = self.active_profile_name();
        if let Some(profile) = self.data["profiles"].get_mut(&name) {
            profile[key] = value;
            self.save();
        }
    }

    pub fn add_profile(&mut self, name: &str, base_on: &str) -> bool {
        if name.trim().is_empty() || self.profile_exists(name) {
            return false;
        }
        let base = self.profile(base_on);
        if let Some(profiles) = self.data["profiles"].as_object_mut() {
            profiles.insert(name.to_string(), base);
        }
        self.data["active_profile"] = json!(name);
        self.save();
        true
    }

    fn profile_exists(&self, name: &str) -> bool {
        self.data
            .get("profiles")
            .and_then(|p| p.get(name))
            .is_some()
    }

    pub fn delete_profile(&mut self, name: &str) -> bool {
        let count = self
            .data
            .get("profiles")
            .and_then(Value::as_object)
            .map(|m| m.len())
            .unwrap_or(0);
        if count <= 1 {
            return false;
        }
        let removed = self
            .data
            .get_mut("profiles")
            .and_then(Value::as_object_mut)
            .and_then(|m| m.remove(name))
            .is_some();
        if removed {
            if self.active_profile_name() == name {
                let first = self.profile_names().into_iter().next().unwrap_or_default();
                self.data["active_profile"] = json!(first);
            }
            self.save();
        }
        removed
    }

    pub fn macros(&self) -> Map<String, Value> {
        self.data
            .get("macros")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default()
    }

    pub fn macro_names(&self) -> Vec<String> {
        self.macros().keys().cloned().collect()
    }

    pub fn save_macro(&mut self, name: &str, macro_data: Value) {
        if !self.data.get("macros").map(Value::is_object).unwrap_or(false) {
            self.data["macros"] = json!({});
        }
        self.data["macros"][name] = macro_data;
        self.save();
    }

    pub fn delete_macro(&mut self, name: &str) -> bool {
        let removed = self
            .data
            .get_mut("macros")
            .and_then(Value::as_object_mut)
            .and_then(|m| m.remove(name))
            .is_some();
        if removed {
            self.save();
        }
        removed
    }

    pub fn autoclicker(&self) -> AutoConfig {
        let cfg = &self.data["autoclicker"];
        AutoConfig {
            interval_ms: cfg.get("interval_ms").and_then(Value::as_i64).unwrap_or(50),
            randomize: cfg.get("randomize").and_then(Value::as_bool).unwrap_or(false),
            jitter_ms: cfg
                .get("random_jitter_ms")
                .and_then(Value::as_i64)
                .unwrap_or(10),
            button: cfg
                .get("button")
                .and_then(Value::as_str)
                .unwrap_or("left")
                .to_string(),
        }
    }

    pub fn set_autoclicker(&mut self, cfg: &AutoConfig) {
        self.data["autoclicker"]["interval_ms"] = json!(cfg.interval_ms);
        self.data["autoclicker"]["randomize"] = json!(cfg.randomize);
        self.data["autoclicker"]["random_jitter_ms"] = json!(cfg.jitter_ms);
        self.data["autoclicker"]["button"] = json!(cfg.button);
        self.save();
    }

    pub fn notifications(&self) -> (bool, i64) {
        let n = &self.data["notifications"];
        (
            n.get("battery_low_warning")
                .and_then(Value::as_bool)
                .unwrap_or(true),
            n.get("battery_threshold")
                .and_then(Value::as_i64)
                .unwrap_or(20),
        )
    }

    pub fn set_notifications(&mut self, enabled: bool, threshold: i64) {
        self.data["notifications"]["battery_low_warning"] = json!(enabled);
        self.data["notifications"]["battery_threshold"] = json!(threshold);
        self.save();
    }

    pub fn hotkey(&self, key: &str, fallback: &str) -> String {
        self.data
            .get("hotkeys")
            .and_then(|h| h.get(key))
            .and_then(Value::as_str)
            .unwrap_or(fallback)
            .to_string()
    }
}
