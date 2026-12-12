//! Stato dell'applicazione, worker hardware, eventi e layout principale.

use crate::device::{new_device, Device};
use crate::engine::{AutoClicker, MacroPlayer};
use crate::events::{AppEvent, AppSender};
use crate::hook::{start_hook, HookHandle};
use crate::input::function_key_vk;
use crate::recorder::{start_recorder, RecorderHandle};
use crate::settings::Settings;
use crate::theme::{self, Colors};
use eframe::egui;
use serde_json::{json, Map, Value};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use crate::views::ui::{nav_row, secondary_button, status_dot};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Dpi,
    Polling,
    Remap,
    Macro,
    Battery,
}

pub enum DevCmd {
    Connect,
    SetDpi(i32),
    SetPolling(i32),
    ReadPolling,
    Battery,
    Shutdown,
}

pub enum DevEvent {
    Status {
        connected: bool,
        message: String,
        product: String,
    },
    Battery {
        level: u8,
        raw: u8,
        charging: bool,
    },
    DpiApplied(i32),
    PollingApplied(i32),
    PollingFailed(String),
    Diagnostics(Vec<String>),
}

pub struct ButtonEdit {
    pub button_id: String,
    pub kind: usize,
    pub target: usize,
    pub keys: String,
    pub interval: i64,
    pub macro_name: String,
    pub error: Option<String>,
}

impl ButtonEdit {
    pub fn from_config(button_id: &str, cfg: &Value, _macros: &[String]) -> Self {
        let kind = match cfg.get("type").and_then(Value::as_str).unwrap_or("default") {
            "mouse_remap" => 1,
            "key_combo" => 2,
            "rapid_fire" => 3,
            "macro" => 4,
            "dpi_cycle" => 5,
            _ => 0,
        };
        let target = match cfg
            .get("target_button")
            .and_then(Value::as_str)
            .unwrap_or("left")
        {
            "right" => 1,
            "middle" => 2,
            "x1" => 3,
            "x2" => 4,
            _ => 0,
        };
        let keys = cfg
            .get("keys")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join("+")
            })
            .unwrap_or_default();

        ButtonEdit {
            button_id: button_id.to_string(),
            kind,
            target,
            keys,
            interval: cfg.get("interval_ms").and_then(Value::as_i64).unwrap_or(40),
            macro_name: cfg
                .get("macro_name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            error: None,
        }
    }

    pub fn to_config(&self) -> Option<Value> {
        const TARGETS: [&str; 5] = ["left", "right", "middle", "x1", "x2"];
        match self.kind {
            0 => Some(json!({"type": "default"})),
            1 => Some(json!({
                "type": "mouse_remap",
                "target_button": TARGETS[self.target.min(4)]
            })),
            2 => {
                let keys: Vec<String> = self
                    .keys
                    .split('+')
                    .map(|key| key.trim().to_lowercase())
                    .filter(|key| !key.is_empty())
                    .collect();
                if keys.is_empty() {
                    None
                } else {
                    Some(json!({
                        "type": "key_combo",
                        "keys": keys,
                        "label": self.keys.trim()
                    }))
                }
            }
            3 => Some(json!({
                "type": "rapid_fire",
                "target_button": TARGETS[self.target.min(4)],
                "interval_ms": self.interval.max(10)
            })),
            4 => Some(json!({"type": "macro", "macro_name": self.macro_name})),
            _ => Some(json!({"type": "dpi_cycle", "action": "cycle"})),
        }
    }
}

pub enum Modal {
    NewProfile(String),
    DeleteProfile(String),
    SaveMacro(String),
    DeleteMacro(String),
    EditButton(ButtonEdit),
}

pub struct App {
    pub(crate) settings: Settings,
    pub(crate) colors: Colors,
    pub(crate) page: Page,
    pub(crate) toast: Option<(String, Instant)>,

    dev_tx: Sender<DevCmd>,
    dev_rx: Receiver<DevEvent>,
    pub(crate) device_connected: bool,
    pub(crate) device_message: String,
    pub(crate) device_product: String,
    pub(crate) device_connecting: bool,
    pub(crate) device_scan: Vec<String>,
    applied_on_connect: bool,

    pub(crate) dpi: i32,
    pub(crate) dpi_slider: i32,
    pub(crate) pending_dpi: Option<(i32, Instant)>,
    pub(crate) dpi_status: String,
    pub(crate) dpi_status_ok: bool,
    pub(crate) polling: i32,
    pub(crate) polling_status: String,
    pub(crate) polling_status_ok: bool,
    pub(crate) active_profile: String,
    pub(crate) profiles: Vec<String>,
    pub(crate) remap: Map<String, Value>,
    pub(crate) macros: Map<String, Value>,
    pub(crate) selected_macro: String,
    pub(crate) steps: Vec<Value>,

    pub(crate) autoclicker: AutoClicker,
    pub(crate) ac_running: bool,
    pub(crate) ac_interval: i64,
    pub(crate) ac_randomize: bool,
    pub(crate) ac_jitter: i64,
    pub(crate) ac_button: usize,
    pub(crate) player: MacroPlayer,
    pub(crate) recorder: Option<RecorderHandle>,
    pub(crate) recording: bool,
    pub(crate) playing: bool,
    pub(crate) loops: i64,
    pub(crate) infinite: bool,
    pub(crate) capture_moves: bool,

    mappings: Arc<RwLock<Value>>,
    hook: HookHandle,

    pub(crate) battery: Option<(u8, u8, bool)>,
    pub(crate) notify_enabled: bool,
    pub(crate) notify_threshold: i64,
    pub(crate) low_battery_notified: bool,
    last_battery_poll: Instant,

    pub(crate) modal: Option<Modal>,
    tx: AppSender,
    rx: Receiver<AppEvent>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, settings: Settings) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        let app = Self::build(settings);
        theme::apply(&cc.egui_ctx, &app.colors);
        app
    }

    fn build(settings: Settings) -> Self {
        let colors = Colors::from_name(&settings.theme());

        let profiles = settings.profile_names();
        let active_profile = settings.active_profile_name();
        let profile = settings.profile(&active_profile);
        let dpi = profile.get("dpi").and_then(Value::as_i64).unwrap_or(1600) as i32;
        let polling = normalize_polling(
            profile
                .get("polling_rate")
                .and_then(Value::as_i64)
                .unwrap_or(1000) as i32,
        );
        let remap = profile
            .get("remapping")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();

        let ac = settings.autoclicker();
        let (notify_enabled, notify_threshold) = settings.notifications();
        let macros = settings.macros();
        let selected_macro = macros.keys().next().cloned().unwrap_or_default();
        let (steps, loops) = macro_contents(macros.get(&selected_macro));

        let (dev_tx, dev_cmd_rx) = channel::<DevCmd>();
        let (dev_event_tx, dev_rx) = channel::<DevEvent>();
        std::thread::spawn(move || device_worker(dev_cmd_rx, dev_event_tx));
        let (tx, rx) = channel();

        let mappings = Arc::new(RwLock::new(Value::Object(remap.clone())));
        let hotkeys = [
            function_key_vk(&settings.hotkey("autoclicker_toggle", "F6")),
            function_key_vk(&settings.hotkey("switch_profile", "F7")),
            function_key_vk(&settings.hotkey("macro_record_toggle", "F9")),
            function_key_vk(&settings.hotkey("macro_play_toggle", "F10")),
        ];
        let hook = start_hook(mappings.clone(), tx.clone(), hotkeys);

        let player = MacroPlayer::new(tx.clone());
        let autoclicker = AutoClicker::new(ac.clone());
        let _ = dev_tx.send(DevCmd::Connect);
        let _ = dev_tx.send(DevCmd::Battery);

        App {
            settings,
            colors,
            page: Page::Dpi,
            toast: None,

            dev_tx,
            dev_rx,
            device_connected: false,
            device_message: "In Ricerca Hardware...".into(),
            device_product: "Razer Viper V3 HyperSpeed".into(),
            device_connecting: true,
            device_scan: Vec::new(),
            applied_on_connect: false,

            dpi,
            dpi_slider: dpi.clamp(100, 10000),
            pending_dpi: None,
            dpi_status: "Protocollo: In sincronizzazione".into(),
            dpi_status_ok: true,
            polling,
            polling_status: "Lettura della frequenza dal mouse in corso...".into(),
            polling_status_ok: true,
            active_profile,
            profiles,
            remap,
            macros,
            selected_macro,
            steps,

            autoclicker,
            ac_running: false,
            ac_interval: ac.interval_ms,
            ac_randomize: ac.randomize,
            ac_jitter: ac.jitter_ms,
            ac_button: match ac.button.as_str() {
                "right" => 1,
                "middle" => 2,
                _ => 0,
            },
            player,
            recorder: None,
            recording: false,
            playing: false,
            loops: if loops <= 0 { 1 } else { loops },
            infinite: loops <= 0,
            capture_moves: false,

            mappings,
            hook,

            battery: None,
            notify_enabled,
            notify_threshold,
            low_battery_notified: false,
            last_battery_poll: Instant::now(),

            modal: None,
            tx,
            rx,
        }
    }

    // ---------------------------------------------------------------------
    // WORKER HARDWARE
    // ---------------------------------------------------------------------
    fn drain_device_events(&mut self) {
        while let Ok(event) = self.dev_rx.try_recv() {
            match event {
                DevEvent::Status {
                    connected,
                    message,
                    product,
                } => {
                    let was_connected = self.device_connected;
                    self.device_connected = connected;
                    self.device_connecting = false;
                    self.device_message = message.clone();
                    if !product.is_empty() {
                        self.device_product = product;
                    }

                    if connected {
                        self.dpi_status = "Protocollo: Connesso a livello hardware".into();
                        self.dpi_status_ok = true;
                        if !was_connected {
                            self.polling_status = "Lettura della frequenza dal mouse...".into();
                            self.polling_status_ok = true;
                        }
                        if !self.applied_on_connect {
                            self.applied_on_connect = true;
                            let _ = self.dev_tx.send(DevCmd::SetDpi(self.dpi));
                            let _ = self.dev_tx.send(DevCmd::SetPolling(self.polling));
                        }
                    } else {
                        let short = truncate_chars(&message, 70);
                        self.dpi_status = format!("Non connesso ({short})");
                        self.dpi_status_ok = false;
                        self.polling_status = format!("Non connesso ({short})");
                        self.polling_status_ok = false;
                    }

                    if !was_connected && connected {
                        self.toast = Some((
                            "Mouse Razer connesso via HyperSpeed 2.4 GHz".into(),
                            Instant::now(),
                        ));
                    }
                }
                DevEvent::Battery {
                    level,
                    raw,
                    charging,
                } => {
                    self.battery = Some((level, raw, charging));
                    if charging {
                        self.low_battery_notified = false;
                    } else if self.notify_enabled
                        && !self.low_battery_notified
                        && level as i64 <= self.notify_threshold
                    {
                        self.low_battery_notified = true;
                        self.toast = Some((
                            format!(
                                "Batteria del mouse al {level}%. Collega il cavo per ricaricare."
                            ),
                            Instant::now(),
                        ));
                    }
                }
                DevEvent::DpiApplied(value) => {
                    if self.device_connected {
                        self.dpi_status = format!("DPI {value} applicato al mouse.");
                        self.dpi_status_ok = true;
                    }
                }
                DevEvent::PollingApplied(rate) => {
                    self.polling = normalize_polling(rate);
                    if self.device_connected {
                        self.polling_status =
                            format!("Frequenza attuale applicata: {rate} Hz (letta dal mouse)");
                        self.polling_status_ok = true;
                    }
                }
                DevEvent::PollingFailed(message) => {
                    self.polling_status = message;
                    self.polling_status_ok = false;
                }
                DevEvent::Diagnostics(lines) => {
                    self.device_scan = lines;
                }
            }
        }
    }

    pub(crate) fn poll_battery_hardware(&mut self) {
        let _ = self.dev_tx.send(DevCmd::Battery);
    }

    fn tick_battery(&mut self) {
        if self.last_battery_poll.elapsed() >= Duration::from_secs(30) {
            self.last_battery_poll = Instant::now();
            self.poll_battery_hardware();
        }
    }

    // ---------------------------------------------------------------------
    // EVENTI DEI THREAD DI BACKGROUND
    // ---------------------------------------------------------------------
    fn drain_app_events(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                AppEvent::ToggleAutoclicker => self.toggle_autoclicker(),
                AppEvent::NextProfile => self.cycle_profile(),
                AppEvent::ToggleRecord => {
                    if self.recording {
                        self.stop_recording();
                    } else {
                        self.start_recording();
                    }
                }
                AppEvent::TogglePlay => self.toggle_play(),
                AppEvent::PlayMacro(name) => self.play_macro_by_name(&name),
                AppEvent::RecordedStep(step) => {
                    if self.recording {
                        self.steps.push(step);
                    }
                }
                AppEvent::MacroFinished => {
                    self.playing = false;
                }
            }
        }
    }

    // ---------------------------------------------------------------------
    // AZIONI
    // ---------------------------------------------------------------------
    pub(crate) fn request_dpi(&mut self, value: i32) {
        let value = value.clamp(100, 30000);
        self.dpi = value;
        self.dpi_slider = value.min(10000);
        self.pending_dpi = Some((value, Instant::now()));
    }

    fn tick_pending_dpi(&mut self) {
        let Some((value, at)) = self.pending_dpi else {
            return;
        };
        if at.elapsed() < Duration::from_millis(150) {
            return;
        }
        self.pending_dpi = None;
        self.settings.update_active_profile("dpi", json!(value));
        if self.device_connected {
            let _ = self.dev_tx.send(DevCmd::SetDpi(value));
        }
        if self.device_connected {
            self.dpi_status = format!("DPI {value} applicato al mouse.");
            self.dpi_status_ok = true;
        } else {
            self.dpi_status = format!("DPI {value} salvato (modalità software).");
            self.dpi_status_ok = true;
        }
    }

    pub(crate) fn change_polling(&mut self, rate: i32) {
        let rate = normalize_polling(rate);
        self.settings
            .update_active_profile("polling_rate", json!(rate));
        if self.device_connected {
            // Il valore mostrato cambia solo quando il mouse lo conferma.
            self.polling_status = format!("Applicazione di {rate} Hz in corso...");
            self.polling_status_ok = true;
            let _ = self.dev_tx.send(DevCmd::SetPolling(rate));
        } else {
            self.polling = rate;
            self.polling_status = format!("Frequenza {rate} Hz salvata (mouse non connesso).");
            self.polling_status_ok = true;
        }
    }

    pub(crate) fn read_polling(&mut self) {
        self.polling_status = "Lettura della frequenza dal mouse...".into();
        self.polling_status_ok = true;
        let _ = self.dev_tx.send(DevCmd::ReadPolling);
    }

    pub(crate) fn retry_connection(&mut self) {
        self.device_connecting = true;
        self.device_message = "Nuovo tentativo di connessione...".into();
        self.polling_status = "Connessione al mouse in corso...".into();
        self.polling_status_ok = true;
        let _ = self.dev_tx.send(DevCmd::Connect);
    }

    pub(crate) fn apply_profile(&mut self, name: &str) {
        if !self.profiles.iter().any(|p| p == name) {
            return;
        }
        self.settings.set_active_profile_name(name);
        self.active_profile = name.to_string();
        self.pending_dpi = None;

        let profile = self.settings.profile(name);
        self.dpi = profile
            .get("dpi")
            .and_then(Value::as_i64)
            .unwrap_or(1600) as i32;
        self.dpi_slider = self.dpi.clamp(100, 10000);
        let saved_polling = normalize_polling(
            profile
                .get("polling_rate")
                .and_then(Value::as_i64)
                .unwrap_or(1000) as i32,
        );
        self.remap = profile
            .get("remapping")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();

        if let Ok(mut guard) = self.mappings.write() {
            *guard = Value::Object(self.remap.clone());
        }

        if self.device_connected {
            let _ = self.dev_tx.send(DevCmd::SetDpi(self.dpi));
            let _ = self.dev_tx.send(DevCmd::SetPolling(saved_polling));
            self.dpi_status = format!("DPI {} applicato al mouse.", self.dpi);
            self.polling_status = format!("Applicazione di {saved_polling} Hz in corso...");
        } else {
            self.polling = saved_polling;
            self.dpi_status = format!("DPI {} salvato (modalità software).", self.dpi);
            self.polling_status = format!("Frequenza {saved_polling} Hz salvata (mouse non connesso).");
        }
        self.dpi_status_ok = true;
        self.polling_status_ok = true;
    }

    pub(crate) fn cycle_profile(&mut self) {
        if self.profiles.is_empty() {
            return;
        }
        let current = self
            .profiles
            .iter()
            .position(|p| p == &self.active_profile)
            .unwrap_or(0);
        let next = (current + 1) % self.profiles.len();
        let name = self.profiles[next].clone();
        self.apply_profile(&name);
        self.toast = Some((
            format!("Profilo attivato: {} (DPI {})", name, self.dpi),
            Instant::now(),
        ));
    }

    pub(crate) fn add_profile(&mut self, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let base = self.active_profile.clone();
        if self.settings.add_profile(name, &base) {
            self.profiles = self.settings.profile_names();
            self.apply_profile(name);
            self.toast = Some((format!("Profilo '{name}' creato"), Instant::now()));
        } else {
            self.toast = Some((format!("Il profilo '{name}' esiste già"), Instant::now()));
        }
    }

    pub(crate) fn delete_profile(&mut self, name: &str) {
        if self.settings.delete_profile(name) {
            self.profiles = self.settings.profile_names();
            let active = self.settings.active_profile_name();
            self.apply_profile(&active);
            self.toast = Some((format!("Profilo '{name}' eliminato"), Instant::now()));
        } else {
            self.toast = Some((
                "Impossibile eliminare l'unico profilo rimasto.".into(),
                Instant::now(),
            ));
        }
    }

    pub(crate) fn set_mapping(&mut self, button_id: &str, config: Value) {
        self.remap.insert(button_id.to_string(), config);
        self.settings
            .update_active_profile("remapping", Value::Object(self.remap.clone()));
        if let Ok(mut guard) = self.mappings.write() {
            *guard = Value::Object(self.remap.clone());
        }
    }

    pub(crate) fn save_autoclicker_config(&mut self) {
        let cfg = crate::settings::AutoConfig {
            interval_ms: self.ac_interval.max(5),
            randomize: self.ac_randomize,
            jitter_ms: self.ac_jitter.max(0),
            button: match self.ac_button {
                1 => "right".into(),
                2 => "middle".into(),
                _ => "left".into(),
            },
        };
        self.autoclicker.set_config(cfg.clone());
        self.settings.set_autoclicker(&cfg);
    }

    pub(crate) fn toggle_autoclicker(&mut self) {
        if self.autoclicker.is_running() {
            self.autoclicker.stop();
            self.ac_running = false;
        } else {
            self.save_autoclicker_config();
            self.autoclicker.start();
            self.ac_running = true;
        }
    }

    fn refresh_ac_state(&mut self) {
        self.ac_running = self.autoclicker.is_running();
    }

    pub(crate) fn start_recording(&mut self) {
        if self.recording {
            return;
        }
        self.steps.clear();
        self.recorder = Some(start_recorder(self.tx.clone(), self.capture_moves));
        self.recording = true;
        self.toast = Some(("Registrazione macro avviata".into(), Instant::now()));
    }

    pub(crate) fn stop_recording(&mut self) {
        if let Some(recorder) = self.recorder.take() {
            let steps = recorder.stop();
            if !steps.is_empty() {
                self.steps = steps;
            }
        }
        self.recording = false;
        self.toast = Some((
            format!("Registrazione terminata: {} azioni", self.steps.len()),
            Instant::now(),
        ));
    }

    pub(crate) fn toggle_play(&mut self) {
        if self.playing {
            self.player.stop();
            self.playing = false;
            return;
        }
        if self.steps.is_empty() {
            self.toast = Some(("Nessuna sequenza di azioni da riprodurre.".into(), Instant::now()));
            return;
        }
        let loops = if self.infinite { -1 } else { self.loops.max(1) };
        if self.player.play(self.steps.clone(), loops) {
            self.playing = true;
        }
    }

    fn play_macro_by_name(&mut self, name: &str) {
        let Some(macro_data) = self.macros.get(name) else {
            return;
        };
        let (steps, loops) = macro_contents(Some(macro_data));
        if steps.is_empty() {
            return;
        }
        if self.player.play(steps, if loops <= 0 { -1 } else { loops }) {
            self.playing = true;
            self.toast = Some((format!("Macro '{name}' in esecuzione"), Instant::now()));
        }
    }

    pub(crate) fn load_macro(&mut self, name: &str) {
        let Some(data) = self.macros.get(name) else {
            return;
        };
        let (steps, loops) = macro_contents(Some(data));
        self.selected_macro = name.to_string();
        self.steps = steps;
        self.infinite = loops <= 0;
        self.loops = if loops <= 0 { 1 } else { loops };
    }

    pub(crate) fn save_macro(&mut self, name: &str) {
        let name = name.trim();
        if name.is_empty() || self.steps.is_empty() {
            return;
        }
        let loops = if self.infinite { -1 } else { self.loops.max(1) };
        let object = json!({
            "name": name,
            "loop_count": loops,
            "actions": self.steps.clone(),
        });
        self.settings.save_macro(name, object);
        self.macros = self.settings.macros();
        self.selected_macro = name.to_string();
        self.toast = Some((format!("Macro '{name}' salvata"), Instant::now()));
    }

    pub(crate) fn delete_macro(&mut self, name: &str) {
        if self.settings.delete_macro(name) {
            self.macros = self.settings.macros();
            if self.selected_macro == name {
                self.selected_macro = self.macros.keys().next().cloned().unwrap_or_default();
                let data = self.macros.get(&self.selected_macro).cloned();
                let (steps, loops) = macro_contents(data.as_ref());
                self.steps = steps;
                self.infinite = loops <= 0;
            }
            self.toast = Some((format!("Macro '{name}' eliminata"), Instant::now()));
        }
    }

    pub(crate) fn toggle_theme(&mut self, ctx: &egui::Context) {
        let new_theme = if self.settings.theme() == "light" {
            "dark"
        } else {
            "light"
        };
        self.settings.set_theme(new_theme);
        self.colors = Colors::from_name(new_theme);
        theme::apply(ctx, &self.colors);
    }

    // ---------------------------------------------------------------------
    // LAYOUT
    // ---------------------------------------------------------------------
    fn sidebar(&mut self, ui: &mut egui::Ui) {
        let c = self.colors;
        let full = ui.max_rect();

        ui.add_space(20.0);
        ui.horizontal(|ui| {
            ui.add_space(18.0);
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new("RAZER CONTROL")
                        .size(17.0)
                        .strong()
                        .color(c.accent),
                );
                ui.add_space(1.0);
                ui.label(
                    egui::RichText::new("VIPER V3 HYPERSPEED")
                        .size(9.5)
                        .strong()
                        .color(c.text_tertiary),
                );
            });
        });
        ui.add_space(22.0);
        ui.horizontal(|ui| {
            ui.add_space(18.0);
            ui.label(
                egui::RichText::new("MENU")
                    .size(9.5)
                    .strong()
                    .color(c.text_tertiary),
            );
        });
        ui.add_space(8.0);

        let items = [
            ("🎯  DPI & Profili", Page::Dpi),
            ("⚡  Polling Rate", Page::Polling),
            ("🖱️  Rimappatura Tasti", Page::Remap),
            ("🎬  Macro & Autoclicker", Page::Macro),
            ("🔋  Batteria & Info", Page::Battery),
        ];

        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 10.0).max(0.0));
                for (label, page) in items {
                    if nav_row(ui, &c, label, self.page == page) {
                        self.page = page;
                    }
                    ui.add_space(3.0);
                }
            });
        });

        let remaining = (ui.available_height() - 76.0).max(12.0);
        ui.add_space(remaining);
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 12.0).max(0.0));
                let label = if c.dark { "☀️ Tema chiaro" } else { "🌙 Tema scuro" };
                if secondary_button(ui, &c, label).clicked() {
                    self.toggle_theme(ui.ctx());
                }
                ui.add_space(6.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new("v2.0.0")
                            .size(9.5)
                            .color(c.text_tertiary),
                    );
                });
            });
        });
        ui.add_space(10.0);

        ui.painter().vline(
            full.right() - 0.5,
            full.y_range(),
            egui::Stroke::new(1.0_f32, c.border),
        );
    }

    fn topbar(&mut self, ui: &mut egui::Ui) {
        let c = self.colors;
        let full = ui.max_rect();
        ui.horizontal_centered(|ui| {
            ui.add_space(18.0);
            let (color, text) = if self.device_connected {
                (c.green, "Connesso · 2.4 GHz HyperSpeed".to_string())
            } else if self.device_connecting {
                (c.orange, "Ricerca hardware...".to_string())
            } else {
                (c.red, "Modalità software".to_string())
            };

            egui::Frame::NONE
                .fill(egui::Color32::from_rgba_unmultiplied(
                    color.r(),
                    color.g(),
                    color.b(),
                    20,
                ))
                .stroke(egui::Stroke::new(
                    1.0_f32,
                    egui::Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 70),
                ))
                .corner_radius(egui::CornerRadius::same(10))
                .inner_margin(egui::Margin::symmetric(10, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        status_dot(ui, color);
                        ui.label(egui::RichText::new(text).size(11.5).strong().color(color));
                    });
                });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(18.0);
                egui::Frame::NONE
                    .fill(c.badge_bg)
                    .corner_radius(egui::CornerRadius::same(8))
                    .inner_margin(egui::Margin::symmetric(10, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("Profilo")
                                    .size(10.5)
                                    .color(c.text_tertiary),
                            );
                            ui.label(
                                egui::RichText::new(&self.active_profile)
                                    .size(11.5)
                                    .strong()
                                    .color(c.accent),
                            );
                        });
                    });
            });
        });

        ui.painter().hline(
            full.x_range(),
            full.bottom() - 0.5,
            egui::Stroke::new(1.0_f32, c.border),
        );
    }

    fn statusbar(&mut self, ui: &mut egui::Ui) {
        let c = self.colors;
        let (dot, text) = if self.device_connected {
            (c.green, format!("{} connesso", self.device_product))
        } else if self.device_connecting {
            (c.orange, "Ricerca del dispositivo".to_string())
        } else {
            (
                c.red,
                truncate_chars(&self.device_message, 90),
            )
        };

        ui.horizontal_centered(|ui| {
            ui.add_space(14.0);
            status_dot(ui, dot);
            ui.add_space(2.0);
            ui.label(egui::RichText::new(text).size(11.0).color(c.text_secondary));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(14.0);
                ui.label(
                    egui::RichText::new(format!("Polling {} Hz", self.polling))
                        .size(11.0)
                        .color(c.text_secondary),
                );
                ui.add_space(16.0);
                ui.label(
                    egui::RichText::new(format!("DPI {}", self.dpi))
                        .size(11.0)
                        .color(c.text_secondary),
                );
            });
        });
    }

    fn content(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Frame::NONE
                    .inner_margin(egui::Margin {
                        left: 32,
                        right: 32,
                        top: 26,
                        bottom: 32,
                    })
                    .show(ui, |ui| {
                        let available = ui.available_width();
                        let width = available.min(940.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            ui.add_space(((available - width) * 0.5).max(0.0));
                            ui.vertical(|ui| {
                                ui.set_width(width);
                                match self.page {
                                    Page::Dpi => self.page_dpi(ui),
                                    Page::Polling => self.page_polling(ui),
                                    Page::Remap => self.page_remap(ui),
                                    Page::Macro => self.page_macro(ui),
                                    Page::Battery => self.page_battery(ui),
                                }
                            });
                        });
                    });
            });
    }

    fn show_toast(&mut self, ctx: &egui::Context) {
        let Some((text, at)) = self.toast.clone() else {
            return;
        };
        if at.elapsed() > Duration::from_secs(4) {
            self.toast = None;
            return;
        }
        egui::Area::new(egui::Id::new("app_toast"))
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -38.0])
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(self.colors.group_bg)
                    .stroke(egui::Stroke::new(1.0_f32, self.colors.border))
                    .corner_radius(egui::CornerRadius::same(12))
                    .inner_margin(egui::Margin::symmetric(16, 10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            status_dot(ui, self.colors.accent);
                            ui.label(
                                egui::RichText::new(text)
                                    .size(12.5)
                                    .color(self.colors.text),
                            );
                        });
                    });
            });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_device_events();
        self.drain_app_events();
        self.tick_battery();
        self.tick_pending_dpi();
        self.refresh_ac_state();

        let c = self.colors;
        let page = self.page;

        egui::TopBottomPanel::bottom("status_bar")
            .exact_height(28.0)
            .frame(
                egui::Frame::NONE
                    .fill(c.window_bg)
                    .inner_margin(egui::Margin::ZERO)
                    .stroke(egui::Stroke::new(1.0_f32, c.border)),
            )
            .show(ctx, |ui| self.statusbar(ui));

        egui::SidePanel::left("sidebar")
            .exact_width(228.0)
            .resizable(false)
            .frame(
                egui::Frame::NONE
                    .fill(c.sidebar_bg)
                    .inner_margin(egui::Margin::ZERO),
            )
            .show(ctx, |ui| self.sidebar(ui));

        egui::TopBottomPanel::top("topbar")
            .exact_height(50.0)
            .frame(
                egui::Frame::NONE
                    .fill(c.topbar_bg)
                    .inner_margin(egui::Margin::ZERO),
            )
            .show(ctx, |ui| self.topbar(ui));

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(c.window_bg))
            .show(ctx, |ui| self.content(ui));

        let _ = page;
        self.modals_ui(ctx);
        self.show_toast(ctx);

        ctx.request_repaint_after(Duration::from_millis(100));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.autoclicker.stop();
        self.player.stop();
        self.recorder = None;
        self.hook.stop();
        let _ = self.dev_tx.send(DevCmd::Shutdown);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_all_pages_without_panicking() {
        let path = std::env::temp_dir().join(format!(
            "razer_settings_test_{}.json",
            std::process::id()
        ));
        let settings = Settings::load(path.clone());
        let mut app = App::build(settings);

        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(1020.0, 680.0),
            )),
            ..Default::default()
        };

        for page in [
            Page::Dpi,
            Page::Polling,
            Page::Remap,
            Page::Macro,
            Page::Battery,
        ] {
            app.page = page;
            let _ = ctx.run(input.clone(), |ctx| {
                egui::TopBottomPanel::bottom("test_status").show(ctx, |ui| app.statusbar(ui));
                egui::SidePanel::left("test_sidebar").show(ctx, |ui| app.sidebar(ui));
                egui::TopBottomPanel::top("test_topbar").show(ctx, |ui| app.topbar(ui));
                egui::CentralPanel::default().show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        match app.page {
                            Page::Dpi => app.page_dpi(ui),
                            Page::Polling => app.page_polling(ui),
                            Page::Remap => app.page_remap(ui),
                            Page::Macro => app.page_macro(ui),
                            Page::Battery => app.page_battery(ui),
                        }
                    });
                });
                app.modals_ui(ctx);
                app.show_toast(ctx);
            });
        }

        let modals = [
            Modal::NewProfile(String::new()),
            Modal::NewProfile("FPS".to_string()),
            Modal::DeleteProfile("Gaming".to_string()),
            Modal::SaveMacro(String::new()),
            Modal::DeleteMacro("Esempio Rapid Fire".to_string()),
            Modal::EditButton(ButtonEdit::from_config(
                "button_x1",
                &serde_json::json!({
                    "type": "key_combo",
                    "keys": ["ctrl", "c"],
                    "label": "Copia"
                }),
                &[],
            )),
        ];

        for modal in modals {
            app.modal = Some(modal);
            let _ = ctx.run(input.clone(), |ctx| {
                egui::CentralPanel::default().show(ctx, |_ui| {});
                app.modals_ui(ctx);
            });
        }

        let _ = std::fs::remove_file(path);
    }
}

pub(crate) fn normalize_polling(rate: i32) -> i32 {
    match rate {
        125 | 500 | 1000 => rate,
        _ => 1000,
    }
}

fn truncate_chars(text: &str, max: usize) -> String {
    if text.chars().count() > max {
        format!("{}...", text.chars().take(max).collect::<String>())
    } else {
        text.to_string()
    }
}

fn macro_contents(data: Option<&Value>) -> (Vec<Value>, i64) {
    let Some(data) = data else {
        return (Vec::new(), 1);
    };
    let steps = data
        .get("actions")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let loops = data.get("loop_count").and_then(Value::as_i64).unwrap_or(1);
    (steps, loops)
}

/// Thread che possiede il dispositivo HID e risponde ai comandi della GUI.
fn device_worker(rx: Receiver<DevCmd>, tx: Sender<DevEvent>) {
    let mut device: Device = new_device();
    let mut last_connected = false;

    while let Ok(cmd) = rx.recv() {
        match cmd {
            DevCmd::Shutdown => {
                device.disconnect();
                break;
            }
            DevCmd::Connect => match device.connect() {
                Ok(()) => {
                    last_connected = true;
                    let _ = tx.send(DevEvent::Status {
                        connected: true,
                        message: "Connesso Hardware (2.4 GHz HyperSpeed)".into(),
                        product: device.product_name.clone(),
                    });
                    let _ = tx.send(DevEvent::Diagnostics(device.last_scan.clone()));
                    match device.get_polling_rate() {
                        Ok(rate) => {
                            let _ = tx.send(DevEvent::PollingApplied(rate as i32));
                        }
                        Err(e) => {
                            let _ = tx.send(DevEvent::PollingFailed(format!(
                                "Lettura non riuscita: {e}"
                            )));
                        }
                    }
                }
                Err(e) => {
                    last_connected = false;
                    let _ = tx.send(DevEvent::Status {
                        connected: false,
                        message: e.to_string(),
                        product: device.product_name.clone(),
                    });
                    let _ = tx.send(DevEvent::Diagnostics(device.last_scan.clone()));
                }
            },
            DevCmd::SetDpi(value) => match device.set_dpi(value, value) {
                Ok(()) => {
                    let _ = tx.send(DevEvent::DpiApplied(value));
                    last_connected = true;
                }
                Err(e) => {
                    let _ = tx.send(DevEvent::Status {
                        connected: device.is_connected,
                        message: e.to_string(),
                        product: device.product_name.clone(),
                    });
                    last_connected = device.is_connected;
                }
            },
            DevCmd::SetPolling(rate) => match device.set_polling_rate(rate as u32) {
                Ok(()) => {
                    let _ = tx.send(DevEvent::PollingApplied(rate));
                    last_connected = true;
                }
                Err(e) => {
                    let message = e.to_string();
                    if !device.is_connected {
                        let _ = tx.send(DevEvent::Status {
                            connected: false,
                            message: message.clone(),
                            product: device.product_name.clone(),
                        });
                        let _ = tx.send(DevEvent::Diagnostics(device.last_scan.clone()));
                    }
                    let _ = tx.send(DevEvent::PollingFailed(message));
                    last_connected = device.is_connected;
                }
            },
            DevCmd::ReadPolling => {
                if !device.is_connected {
                    match device.connect() {
                        Ok(()) => {
                            last_connected = true;
                            let _ = tx.send(DevEvent::Status {
                                connected: true,
                                message: "Connesso Hardware (2.4 GHz HyperSpeed)".into(),
                                product: device.product_name.clone(),
                            });
                            let _ = tx.send(DevEvent::Diagnostics(device.last_scan.clone()));
                        }
                        Err(e) => {
                            last_connected = false;
                            let message = e.to_string();
                            let _ = tx.send(DevEvent::Status {
                                connected: false,
                                message: message.clone(),
                                product: device.product_name.clone(),
                            });
                            let _ = tx.send(DevEvent::PollingFailed(format!(
                                "Lettura non riuscita: {message}"
                            )));
                            let _ = tx.send(DevEvent::Diagnostics(device.last_scan.clone()));
                        }
                    }
                }
                if device.is_connected {
                    match device.get_polling_rate() {
                        Ok(rate) => {
                            last_connected = true;
                            let _ = tx.send(DevEvent::PollingApplied(rate as i32));
                        }
                        Err(e) => {
                            last_connected = device.is_connected;
                            let _ = tx.send(DevEvent::PollingFailed(format!(
                                "Lettura non riuscita: {e}"
                            )));
                            let _ = tx.send(DevEvent::Diagnostics(device.last_scan.clone()));
                        }
                    }
                }
            },
            DevCmd::Battery => {
                if !device.is_connected {
                    let _ = device.connect();
                }
                if device.is_connected {
                    match device.get_battery_status() {
                        Ok(status) => {
                            last_connected = true;
                            let _ = tx.send(DevEvent::Battery {
                                level: status.level,
                                raw: status.raw,
                                charging: status.charging,
                            });
                            let _ = tx.send(DevEvent::Status {
                                connected: true,
                                message: "Connesso Hardware (2.4 GHz HyperSpeed)".into(),
                                product: device.product_name.clone(),
                            });
                        }
                        Err(e) => {
                            let _ = tx.send(DevEvent::Status {
                                connected: device.is_connected,
                                message: e.to_string(),
                                product: device.product_name.clone(),
                            });
                        }
                    }
                } else if last_connected {
                    last_connected = false;
                    let _ = tx.send(DevEvent::Status {
                        connected: false,
                        message: "Dispositivo non connesso".into(),
                        product: device.product_name.clone(),
                    });
                }
            }
        }
    }
}
