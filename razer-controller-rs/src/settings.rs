//! Gestione della configurazione e persistenza JSON.
//! Il formato resta compatibile con i file già salvati.

use serde_json::{json, Map, Value};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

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
            "Esempio clic rapido": {
                "name": "Esempio clic rapido",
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
            // Profili e macro sono dati dell'utente: se li elimina non devono
            // ricomparire dai default al riavvio.
            if matches!(key.as_str(), "profiles" | "macros") {
                base_map.insert(key.clone(), value.clone());
                continue;
            }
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
#[cfg(windows)]
pub fn default_config_path() -> PathBuf {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("settings.json"));
        }
    }
    candidates.push(PathBuf::from("settings.json"));
    // Permette di usare il settings.json del repository lanciando `cargo run`.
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

/// Cartella di configurazione: `$XDG_CONFIG_HOME/mouse-control-center` oppure
/// `~/.config/mouse-control-center`.
#[cfg(target_os = "linux")]
fn config_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("XDG_CONFIG_HOME") {
        if !dir.is_empty() {
            return Some(PathBuf::from(dir).join("mouse-control-center"));
        }
    }
    std::env::var("HOME")
        .ok()
        .filter(|home| !home.is_empty())
        .map(|home| {
            PathBuf::from(home)
                .join(".config")
                .join("mouse-control-center")
        })
}

/// Percorso del file di configurazione su Linux.
#[cfg(target_os = "linux")]
pub fn default_config_path() -> PathBuf {
    config_dir()
        .map(|dir| dir.join("settings.json"))
        .unwrap_or_else(|| PathBuf::from("settings.json"))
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

/// Rimuove il vecchio profilo "minecraft" dalle impostazioni salvate.
fn remove_minecraft_profile(data: &mut Value) -> bool {
    let mut removed = false;
    if let Some(profiles) = data.get_mut("profiles").and_then(Value::as_object_mut) {
        let keys: Vec<String> = profiles
            .keys()
            .filter(|name| name.eq_ignore_ascii_case("minecraft"))
            .cloned()
            .collect();
        for key in keys {
            profiles.remove(&key);
            removed = true;
        }
    }
    if !removed {
        return false;
    }
    if data
        .get("profiles")
        .and_then(Value::as_object)
        .map(|profiles| profiles.is_empty())
        .unwrap_or(true)
    {
        data["profiles"] = defaults()["profiles"].clone();
    }
    let active = data
        .get("active_profile")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if data["profiles"].get(active.as_str()).is_none() {
        let next = if data["profiles"].get("Gaming").is_some() {
            "Gaming".to_string()
        } else {
            data["profiles"]
                .as_object()
                .and_then(|profiles| profiles.keys().next().cloned())
                .unwrap_or_else(|| "Gaming".to_string())
        };
        data["active_profile"] = json!(next);
    }
    true
}

/// Aggiunge un suffisso al nome del file: `settings.json` -> `settings.json.bak`.
fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

/// Legge un file di impostazioni: deve contenere un oggetto JSON.
pub(crate) fn read_json(path: &Path) -> io::Result<Value> {
    let value: Value = serde_json::from_slice(&fs::read(path)?)?;
    if value.is_object() {
        Ok(value)
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "il file non contiene un oggetto JSON",
        ))
    }
}

/// Scrive su un file temporaneo e poi lo rinomina: se la scrittura si
/// interrompe, il file precedente resta intatto.
pub(crate) fn write_atomic(path: &Path, data: &Value) -> io::Result<()> {
    let text = serde_json::to_string_pretty(data)?;
    // Se il file è un collegamento simbolico si aggiorna la destinazione.
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let temp = with_suffix(&target, ".tmp");
    let mut file = fs::File::create(&temp)?;
    let written = file
        .write_all(text.as_bytes())
        .and_then(|_| file.sync_all());
    drop(file);
    let result = written.and_then(|_| fs::rename(&temp, &target));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

/// Conserva il file illeggibile, così l'utente può recuperarlo a mano.
fn keep_corrupt_copy(path: &Path) {
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let copy = with_suffix(path, &format!(".corrotto-{millis}"));
    match fs::copy(path, &copy) {
        Ok(_) => eprintln!("[Settings] File originale conservato in {}", copy.display()),
        Err(e) => eprintln!("[Settings] Copia del file originale non riuscita: {e}"),
    }
}

impl Settings {
    pub fn load(path: PathBuf) -> Self {
        let mut recovered = false;
        let loaded = match read_json(&path) {
            Ok(loaded) => {
                // Il file è valido: diventa la copia di backup.
                if let Err(e) = write_atomic(&with_suffix(&path, ".bak"), &loaded) {
                    eprintln!("[Settings] Backup non riuscito: {e}");
                }
                Some(loaded)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => {
                eprintln!("[Settings] Errore caricamento configurazione ({e}). Provo il backup.");
                keep_corrupt_copy(&path);
                recovered = true;
                read_json(&with_suffix(&path, ".bak")).ok()
            }
        };
        let mut data = defaults();
        if let Some(loaded) = &loaded {
            deep_update(&mut data, loaded);
        }

        let cleaned = remove_minecraft_profile(&mut data);
        let settings = Settings { path, data };
        if !settings.path.exists() || cleaned || recovered {
            settings.save();
        }
        settings
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn save(&self) {
        if let Some(dir) = self.path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        if let Err(e) = write_atomic(&self.path, &self.data) {
            eprintln!("[Settings] Errore salvataggio configurazione: {e}");
        }
    }

    pub fn active_profile_name(&self) -> String {
        self.data
            .get("active_profile")
            .and_then(Value::as_str)
            .unwrap_or("Gaming")
            .to_string()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deleted_profiles_and_macros_do_not_come_back() {
        let path = std::env::temp_dir().join(format!(
            "mcc_settings_test_{}.json",
            std::process::id()
        ));
        let _ = fs::remove_file(&path);
        let mut settings = Settings::load(path.clone());
        assert!(settings.delete_profile("Lavoro"));
        assert!(settings.delete_macro("Esempio clic rapido"));

        let reloaded = Settings::load(path.clone());
        assert!(!reloaded.profile_names().iter().any(|name| name == "Lavoro"));
        assert!(!reloaded.macros().contains_key("Esempio clic rapido"));
        assert!(reloaded.profile_names().iter().any(|name| name == "Gaming"));
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn removes_minecraft_profile_on_load() {
        let path = std::env::temp_dir().join(format!(
            "mcc_settings_minecraft_{}.json",
            std::process::id()
        ));
        let _ = fs::remove_file(&path);
        fs::write(
            &path,
            r#"{"active_profile":"minecraft","profiles":{"minecraft":{"dpi":800},"Gaming":{"dpi":1600}}}"#,
        )
        .unwrap();

        let settings = Settings::load(path.clone());
        assert!(!settings
            .profile_names()
            .iter()
            .any(|name| name.eq_ignore_ascii_case("minecraft")));
        assert_eq!(settings.active_profile_name(), "Gaming");

        let reloaded = Settings::load(path.clone());
        assert!(!reloaded
            .profile_names()
            .iter()
            .any(|name| name.eq_ignore_ascii_case("minecraft")));
        assert_eq!(reloaded.active_profile_name(), "Gaming");
        let _ = fs::remove_file(&path);
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mcc_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn corrupt_copies(dir: &Path) -> Vec<Vec<u8>> {
        fs::read_dir(dir)
            .unwrap()
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().contains(".corrotto-"))
            .map(|entry| fs::read(entry.path()).unwrap())
            .collect()
    }

    #[test]
    fn corrupt_settings_are_restored_from_backup() {
        let dir = temp_dir("settings_backup");
        let path = dir.join("settings.json");
        let mut settings = Settings::load(path.clone());
        assert!(settings.add_profile("Mio", "Gaming"));
        // Il caricamento riuscito aggiorna la copia di backup.
        Settings::load(path.clone());

        fs::write(&path, r#"{"profiles": {"Mio""#).unwrap();
        let restored = Settings::load(path.clone());
        assert_eq!(restored.active_profile_name(), "Mio");
        assert_eq!(corrupt_copies(&dir), [br#"{"profiles": {"Mio""#.to_vec()]);
        // Il file principale torna valido.
        assert!(read_json(&path).is_ok());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_settings_without_backup_are_kept_aside() {
        // JSON troncato, byte non UTF-8 e JSON valido ma non oggetto.
        for (index, bad) in [&b"{\"profiles\""[..], &[0xff, 0x00], b"null"].iter().enumerate() {
            let dir = temp_dir(&format!("settings_corrupt_{index}"));
            let path = dir.join("settings.json");
            fs::write(&path, bad).unwrap();
            let settings = Settings::load(path.clone());
            settings.save();
            assert_eq!(settings.active_profile_name(), "Gaming");
            assert_eq!(corrupt_copies(&dir), [bad.to_vec()]);
            let _ = fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn failed_save_keeps_the_previous_file() {
        let dir = temp_dir("settings_atomic");
        let path = dir.join("settings.json");
        let mut settings = Settings::load(path.clone());
        let before = fs::read(&path).unwrap();
        // Una cartella al posto del file temporaneo fa fallire la scrittura.
        fs::create_dir(with_suffix(&path, ".tmp")).unwrap();
        settings.set_notifications(false, 5);
        assert_eq!(fs::read(&path).unwrap(), before);
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn save_keeps_symlinks() {
        let dir = temp_dir("settings_symlink");
        let target = dir.join("dotfiles.json");
        let path = dir.join("settings.json");
        fs::write(&target, "{}").unwrap();
        std::os::unix::fs::symlink(&target, &path).unwrap();
        let mut settings = Settings::load(path.clone());
        settings.set_notifications(false, 5);
        assert!(fs::symlink_metadata(&path).unwrap().is_symlink());
        assert_eq!(Settings::load(target).notifications(), (false, 5));
        let _ = fs::remove_dir_all(&dir);
    }
}
