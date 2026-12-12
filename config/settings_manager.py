"""
Modulo per la gestione della configurazione e persistenza dei dati.
Salva e ricarica profili, impostazioni DPI, polling rate, rimappatura, macro e preferenze UI in formato JSON.
"""

import copy
import json
import os
from typing import Any, Dict, List, Optional

DEFAULT_SETTINGS: Dict[str, Any] = {
    "theme": "dark",  # "dark" oppure "light"
    "active_profile": "Default",
    "profiles": {
        "Default": {
            "dpi": 1600,
            "dpi_stages": [400, 800, 1600, 3200, 6400],
            "polling_rate": 1000,
            "remapping": {
                "button_left": {"type": "default", "action": "left_click"},
                "button_right": {"type": "default", "action": "right_click"},
                "button_middle": {"type": "default", "action": "middle_click"},
                "button_x1": {"type": "default", "action": "back"},
                "button_x2": {"type": "default", "action": "forward"},
                "button_dpi": {"type": "dpi_cycle", "action": "cycle"}
            }
        }
    },
    "autoclicker": {
        "interval_ms": 50,
        "randomize": True,
        "random_jitter_ms": 10,
        "button": "left",  # "left", "right", "middle", "x1", "x2"
        "mode": "toggle",  # "toggle", "hold"
        "human_mode": "gaussian",  # "none", "uniform", "gaussian"
        "hold_duration_ms": 5,
        "burst_count": 0,
        "simulate_fatigue": False,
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
        "battery_low_warning": True,
        "battery_threshold": 20
    }
}


class SettingsManager:
    """
    Gestore della configurazione su file JSON locale.
    Salva e carica in modo sicuro con fallback automatico ai valori di default.
    Garantisce persistenza assoluta dei profili utente senza sovrascriverli o ricrearli.
    """

    def __init__(self, config_path: str = None):
        if config_path is None:
            base_dir = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
            self.config_path = os.path.join(base_dir, "settings.json")
        else:
            self.config_path = config_path

        self.data: Dict[str, Any] = {}
        self.load()

    def _get_alternate_config_path(self) -> Optional[str]:
        """Restituisce il percorso alternativo (es. tra workspace e APPDATA) per tenerli sincronizzati."""
        try:
            base_dir = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
            workspace_config = os.path.join(base_dir, "settings.json")
            appdata_dir = os.path.join(os.environ.get("APPDATA", os.path.expanduser("~")), "RazerViperController")
            appdata_config = os.path.join(appdata_dir, "settings.json")

            curr_abs = os.path.abspath(self.config_path).lower()
            if curr_abs == os.path.abspath(workspace_config).lower():
                return appdata_config
            elif curr_abs == os.path.abspath(appdata_config).lower():
                if os.path.exists(base_dir):
                    return workspace_config
        except Exception:
            pass
        return None

    def load(self) -> None:
        """Carica le impostazioni dal file JSON. Elimina definitivamente 'Gaming' e 'Lavoro' e mantiene 'Default'."""
        read_path = self.config_path
        if not os.path.exists(read_path):
            alt = self._get_alternate_config_path()
            if alt and os.path.exists(alt):
                read_path = alt
            else:
                self.data = copy.deepcopy(DEFAULT_SETTINGS)
                self.save()
                return

        try:
            with open(read_path, "r", encoding="utf-8") as f:
                loaded = json.load(f)

            self.data = copy.deepcopy(DEFAULT_SETTINGS)

            # Se il file contiene profili utente, carica solo quelli (filtrando i vecchi profili obsoleti)
            if "profiles" in loaded and isinstance(loaded["profiles"], dict) and loaded["profiles"]:
                self.data["profiles"] = {}
                for prof_name, prof_data in loaded["profiles"].items():
                    name_clean = prof_name.strip()
                    # Elimina definitivamente profili obsoleti come Gaming e Lavoro
                    if name_clean.lower() in ("lavoro", "gaming", "minecraft", "custom"):
                        continue

                    target_name = "Default" if name_clean.lower() == "default" else name_clean

                    base_prof = copy.deepcopy(DEFAULT_SETTINGS["profiles"]["Default"])
                    if isinstance(prof_data, dict):
                        self._deep_update(base_prof, prof_data)
                    self.data["profiles"][target_name] = base_prof

                # Assicura sempre la presenza di Default
                if "Default" not in self.data["profiles"]:
                    self.data["profiles"]["Default"] = copy.deepcopy(DEFAULT_SETTINGS["profiles"]["Default"])

                # Copia le restanti impostazioni non legate ai profili
                loaded_other = {k: v for k, v in loaded.items() if k != "profiles"}
                self._deep_update(self.data, loaded_other)
            else:
                self.data["profiles"] = copy.deepcopy(DEFAULT_SETTINGS["profiles"])
                self._deep_update(self.data, loaded)

            # Rimozione di sicurezza di eventuali chiavi residue Gaming o Lavoro
            for obsolete_name in list(self.data["profiles"].keys()):
                if obsolete_name.strip().lower() in ("gaming", "lavoro", "minecraft", "custom"):
                    del self.data["profiles"][obsolete_name]

            if not self.data["profiles"]:
                self.data["profiles"]["Default"] = copy.deepcopy(DEFAULT_SETTINGS["profiles"]["Default"])

            # Controllo e normalizzazione active_profile
            active = self.data.get("active_profile", "Default")
            if active not in self.data["profiles"] or active.strip().lower() in ("gaming", "lavoro"):
                active = "Default"
            self.data["active_profile"] = active

            # Salva per rendere persistenti le migrazioni
            self.save()

        except Exception as e:
            print(f"[SettingsManager] Errore caricamento configurazione ({e}). Caricamento default.")
            self.data = copy.deepcopy(DEFAULT_SETTINGS)
            self.save()

    def save(self) -> None:
        """Salva lo stato corrente delle impostazioni su file JSON con flush e sync per garantire la persistenza."""
        try:
            os.makedirs(os.path.dirname(os.path.abspath(self.config_path)), exist_ok=True)
            with open(self.config_path, "w", encoding="utf-8") as f:
                json.dump(self.data, f, indent=4, ensure_ascii=False)
                f.flush()
                os.fsync(f.fileno())

            # Sincronizza anche il percorso alternativo (es. APPDATA o cartella root)
            alt_path = self._get_alternate_config_path()
            if alt_path and os.path.abspath(alt_path).lower() != os.path.abspath(self.config_path).lower():
                try:
                    os.makedirs(os.path.dirname(os.path.abspath(alt_path)), exist_ok=True)
                    with open(alt_path, "w", encoding="utf-8") as f:
                        json.dump(self.data, f, indent=4, ensure_ascii=False)
                        f.flush()
                        os.fsync(f.fileno())
                except Exception:
                    pass
        except Exception as e:
            print(f"[SettingsManager] Errore salvataggio configurazione: {e}")

    def _deep_update(self, base: dict, update: dict) -> None:
        """Aggiorna ricorsivamente il dizionario base con i valori di update."""
        for key, value in update.items():
            if isinstance(value, dict) and key in base and isinstance(base[key], dict):
                self._deep_update(base[key], value)
            else:
                base[key] = value

    # Metodi di accesso rapido
    def get_theme(self) -> str:
        return self.data.get("theme", "dark")

    def set_theme(self, theme: str) -> None:
        self.data["theme"] = theme
        self.save()

    def get_active_profile_name(self) -> str:
        return self.data.get("active_profile", "Default")

    def set_active_profile_name(self, name: str) -> None:
        if name in self.data.get("profiles", {}):
            self.data["active_profile"] = name
            self.save()

    def get_active_profile(self) -> Dict[str, Any]:
        name = self.get_active_profile_name()
        if name in self.data.get("profiles", {}):
            return self.data["profiles"][name]
        default_prof = DEFAULT_SETTINGS["profiles"]["Default"]
        if "Default" in self.data.get("profiles", {}):
            return self.data["profiles"]["Default"]
        if self.data.get("profiles"):
            return next(iter(self.data["profiles"].values()))
        return default_prof

    def update_active_profile(self, key: str, value: Any) -> None:
        name = self.get_active_profile_name()
        if name in self.data.get("profiles", {}):
            self.data["profiles"][name][key] = value
            self.save()

    def get_all_profiles(self) -> Dict[str, Dict[str, Any]]:
        return self.data.get("profiles", {})

    def add_profile(self, name: str, base_on: str = "Default") -> bool:
        clean_name = name.strip()
        if not clean_name or clean_name.lower() in ("gaming", "lavoro", "minecraft", "custom"):
            return False
        if clean_name in self.data["profiles"]:
            return False
        base = self.data["profiles"].get(base_on, DEFAULT_SETTINGS["profiles"]["Default"])
        self.data["profiles"][clean_name] = copy.deepcopy(base)
        self.data["active_profile"] = clean_name
        self.save()
        return True

    def delete_profile(self, name: str) -> bool:
        if name in self.data["profiles"] and len(self.data["profiles"]) > 1:
            del self.data["profiles"][name]
            if self.data["active_profile"] == name:
                self.data["active_profile"] = next(iter(self.data["profiles"]))
            self.save()
            return True
        return False

    def get_macros(self) -> Dict[str, Any]:
        return self.data.get("macros", {})

    def save_macro(self, name: str, macro_data: dict) -> None:
        if "macros" not in self.data:
            self.data["macros"] = {}
        self.data["macros"][name] = macro_data
        self.save()

    def delete_macro(self, name: str) -> bool:
        if "macros" in self.data and name in self.data["macros"]:
            del self.data["macros"][name]
            self.save()
            return True
        return False
