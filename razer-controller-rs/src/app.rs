//! Stato dell'applicazione, worker hardware, eventi e layout principale.

use crate::device::{
    AnalogButton, AnalogTuning, Device, DeviceInfo, FinalmouseTmr, MouseCard, Nature,
};
use crate::engine::{AutoClicker, MacroPlayer};
use crate::foto::Foto;
use crate::keyboard::{KbCard, KbCmd, KeyboardWorker};
use crate::openmouse::MouseRuntime;
use crate::ui::canvas::MousePhoto;
use crate::views::keyboard::{KbUi, Leave};
use crate::views::luci::LuceEsterna;
use crate::events::{AppEvent, AppSender};
use crate::hook::{start_hook, HookHandle};
use crate::impostazioni::{Bozze, Impostazione};
use crate::input::function_key_code;
use crate::recorder::{start_recorder, RecorderHandle};
use crate::settings::Settings;
use crate::ui::theme::{self as ui_theme, tokens};
use crate::updater::{UpdateDialog, UpdateEvent, UpdateInfo, UpdatePhase};
use eframe::egui;
use serde_json::{json, Map, Value};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Dpi,
    Polling,
    Remap,
    Magnetic,
    Macro,
    Battery,
    Avanzate,
}

/// Schermata principale: selettore dispositivi (stile G HUB), mouse o tastiera.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Picker,
    Mouse,
    Keyboard,
    Cuffie,
    Luci,
}

pub enum DevCmd {
    Connect,
    ConnectKey(String),
    ListCandidates,
    SetDpi(i32),
    SetPolling(i32),
    SetAnalogButton {
        button: usize,
        state: AnalogButton,
    },
    SetFinalmouseClickMode {
        left: i32,
        right: i32,
    },
    SetFinalmouseTmr {
        left: i32,
        right: i32,
        hyst_l: i32,
        hyst_r: i32,
    },
    ReadPolling,
    SetSetting {
        key: String,
        id: String,
        value: Value,
    },
    ReadSettings,
    Battery,
    Shutdown,
}

pub enum DevEvent {
    Status {
        connected: bool,
        product: String,
        info: Option<Box<DeviceInfo>>,
    },
    Battery {
        level: u8,
        raw: u8,
        charging: bool,
    },
    DpiApplied(i32),
    /// DPI letto dal mouse (per esempio dopo il tasto DPI fisico).
    DpiSynced(i32),
    DpiFailed(String),
    PollingApplied(i32),
    PollingFailed(String),
    AnalogApplied {
        button: usize,
        state: AnalogButton,
    },
    FinalmouseApplied(FinalmouseTmr),
    MagneticFailed(String),
    Diagnostics(Vec<String>),
    /// Esito di `SetSetting`/`ReadSettings` con lo stato riletto dal mouse.
    Settings {
        info: Option<Box<DeviceInfo>>,
        error: Option<String>,
    },
    Candidates(Vec<MouseCard>, Nature),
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
                if !crate::input::combo_is_valid(&keys) {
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
    Update(UpdateDialog),
}

pub struct App {
    pub(crate) settings: Settings,
    pub(crate) page: Page,
    pub(crate) toast: Option<(String, Instant)>,
    pub(crate) view: ViewMode,

    pub(crate) kb: KeyboardWorker,
    pub(crate) mouse_cards: Vec<MouseCard>,
    pub(crate) kb_cards: Vec<KbCard>,
    /// Che cos'è ogni dispositivo; `None` finché la prima ricerca è in corso.
    pub(crate) nature: Option<Nature>,
    pub(crate) foto: Foto,
    pub(crate) kb_scanning: bool,
    pub(crate) kb_connecting: Option<String>,
    pub(crate) kb_ui: Option<KbUi>,
    pub(crate) kb_error: Option<String>,
    pub(crate) cuffie: crate::views::cuffie::CuffieUi,
    pub(crate) luci: crate::views::luci::LuciUi,

    dev_tx: Sender<DevCmd>,
    dev_rx: Receiver<DevEvent>,
    pub(crate) device_connected: bool,
    pub(crate) device_product: String,
    pub(crate) device_connecting: bool,
    pub(crate) device_brand: String,
    pub(crate) device_vid: u16,
    pub(crate) device_pid: u16,
    pub(crate) device_key: String,
    pub(crate) dpi_min: i32,
    pub(crate) dpi_max: i32,
    pub(crate) dpi_step: i32,
    pub(crate) polling_rates: Vec<i32>,
    pub(crate) photo: Option<MousePhoto>,
    photo_key: String,
    photo_tx: Sender<(String, Option<MousePhoto>)>,
    photo_rx: Receiver<(String, Option<MousePhoto>)>,
    om_runtime: MouseRuntime,

    pub(crate) dpi: i32,
    pub(crate) dpi_slider: i32,
    pub(crate) pending_dpi: Option<(i32, Instant)>,
    pub(crate) dpi_status: String,
    pub(crate) dpi_status_ok: bool,
    pub(crate) polling: i32,
    pub(crate) polling_status: String,
    pub(crate) polling_status_ok: bool,
    /// Tasti magnetici Logitech (HITS), se il mouse li espone.
    pub(crate) analog: Option<AnalogTuning>,
    /// Tasti TMR del Finalmouse Starlight X, se collegato.
    pub(crate) finalmouse: Option<FinalmouseTmr>,
    pub(crate) magnetic_status: String,
    pub(crate) magnetic_status_ok: bool,
    /// Impostazioni generiche dichiarate dal driver del mouse.
    pub(crate) mouse_settings: Vec<Impostazione>,
    pub(crate) mouse_bozze: Bozze,
    /// Richieste di impostazioni non ancora concluse dal worker.
    pub(crate) mouse_writes: u32,
    pub(crate) mouse_settings_error: Option<String>,
    /// Ultimi valori confermati dal mouse (None = mai letti).
    pub(crate) device_dpi: Option<i32>,
    pub(crate) device_polling: Option<i32>,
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
    /// Icona nell'area di notifica, se il desktop la supporta.
    tray: Option<crate::tray::TrayHandle>,

    pub(crate) battery: Option<(u8, u8, bool)>,
    pub(crate) notify_enabled: bool,
    pub(crate) notify_threshold: i64,
    pub(crate) low_battery_notified: bool,
    last_status_poll: Instant,
    was_focused: bool,

    pub(crate) modal: Option<Modal>,
    pub(crate) pending_update: Option<UpdateInfo>,
    pub(crate) updater_tx: Sender<UpdateEvent>,
    updater_rx: Receiver<UpdateEvent>,
    tx: AppSender,
    rx: Receiver<AppEvent>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, settings: Settings) -> Self {
        ui_theme::install_fonts(&cc.egui_ctx);
        let mut app = Self::build_state(settings);
        app.cuffie.elenca();
        ui_theme::apply_industrial_theme(&cc.egui_ctx, &ui_theme::Theme::resolved());
        app.tray = crate::tray::start(cc.egui_ctx.clone(), app.tx.clone(), crate::build_icon());
        crate::updater::spawn_check(app.updater_tx.clone());
        app
    }

    pub(crate) fn build_state(settings: Settings) -> Self {
        let luci = crate::views::luci::LuciUi::new(settings.path().with_file_name("luci.json"));
        let profiles = settings.profile_names();
        let active_profile = settings.active_profile_name();
        let profile = settings.profile(&active_profile);
        let (dpi, polling, remap) = profile_values(&profile);

        let ac = settings.autoclicker();
        let (notify_enabled, notify_threshold) = settings.notifications();
        let macros = settings.macros();
        let selected_macro = macros.keys().next().cloned().unwrap_or_default();
        let (steps, loops) = macro_contents(macros.get(&selected_macro));

        let (dev_tx, dev_cmd_rx) = channel::<DevCmd>();
        let (dev_event_tx, dev_rx) = channel::<DevEvent>();
        let om_runtime = MouseRuntime::start();
        let worker_runtime = om_runtime.clone();
        std::thread::spawn(move || device_worker(dev_cmd_rx, dev_event_tx, worker_runtime));
        let (photo_tx, photo_rx) = channel::<(String, Option<MousePhoto>)>();
        let (updater_tx, updater_rx) = channel::<UpdateEvent>();
        let (tx, rx) = channel();

        let mappings = Arc::new(RwLock::new(Value::Object(remap.clone())));
        let hotkeys = [
            function_key_code(&settings.hotkey("autoclicker_toggle", "F6")),
            function_key_code(&settings.hotkey("switch_profile", "F7")),
            function_key_code(&settings.hotkey("macro_record_toggle", "F9")),
            function_key_code(&settings.hotkey("macro_play_toggle", "F10")),
        ];
        let hook = start_hook(mappings.clone(), tx.clone(), hotkeys);

        let player = MacroPlayer::new(tx.clone());
        let autoclicker = AutoClicker::new(ac.clone());
        let _ = dev_tx.send(DevCmd::ListCandidates);
        let _ = dev_tx.send(DevCmd::Connect);
        let kb = KeyboardWorker::start(om_runtime.clone());
        kb.send(KbCmd::Scan);

        App {
            settings,
            page: Page::Dpi,
            toast: None,
            view: ViewMode::Picker,

            kb,
            mouse_cards: Vec::new(),
            kb_cards: Vec::new(),
            nature: None,
            foto: Foto::new(om_runtime.clone()),
            kb_scanning: true,
            kb_connecting: None,
            kb_ui: None,
            kb_error: None,
            cuffie: crate::views::cuffie::CuffieUi::new(),
            luci,

            dev_tx,
            dev_rx,
            device_connected: false,
            device_product: "Mouse".into(),
            device_connecting: true,
            device_brand: String::new(),
            device_vid: 0,
            device_pid: 0,
            device_key: String::new(),
            dpi_min: 100,
            dpi_max: 30000,
            dpi_step: 50,
            polling_rates: vec![1000, 500, 125],
            photo: None,
            photo_key: String::new(),
            photo_tx,
            photo_rx,
            om_runtime,

            dpi,
            dpi_slider: dpi.clamp(100, 10000),
            pending_dpi: None,
            dpi_status: "In sincronizzazione".into(),
            dpi_status_ok: true,
            polling,
            polling_status: "In lettura".into(),
            polling_status_ok: true,
            analog: None,
            finalmouse: None,
            magnetic_status: "In lettura".into(),
            magnetic_status_ok: true,
            mouse_settings: Vec::new(),
            mouse_bozze: Bozze::new(),
            mouse_writes: 0,
            mouse_settings_error: None,
            device_dpi: None,
            device_polling: None,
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
            tray: None,

            battery: None,
            notify_enabled,
            notify_threshold,
            low_battery_notified: false,
            last_status_poll: Instant::now(),
            was_focused: true,

            modal: None,
            pending_update: None,
            updater_tx,
            updater_rx,
            tx,
            rx,
        }
    }

    /// Eventi del controllo aggiornamenti e del download in background.
    fn drain_update_events(&mut self) {
        while let Ok(event) = self.updater_rx.try_recv() {
            match event {
                UpdateEvent::Found(info) => {
                    if self.modal.is_none() {
                        self.modal = Some(Modal::Update(UpdateDialog {
                            info,
                            phase: UpdatePhase::Available,
                        }));
                    } else {
                        self.pending_update = Some(info);
                    }
                }
                UpdateEvent::Downloading => {
                    if let Some(Modal::Update(dialog)) = self.modal.as_mut() {
                        if !matches!(dialog.phase, UpdatePhase::Installing) {
                            dialog.phase = UpdatePhase::Downloading;
                        }
                    }
                }
                UpdateEvent::Installing => {
                    if let Some(Modal::Update(dialog)) = self.modal.as_mut() {
                        dialog.phase = UpdatePhase::Installing;
                    }
                }
                UpdateEvent::Error(message) => {
                    if let Some(Modal::Update(dialog)) = self.modal.as_mut() {
                        dialog.phase = UpdatePhase::Error(message);
                    }
                }
                UpdateEvent::Restarting => {
                    self.shutdown_threads();
                    std::process::exit(0);
                }
            }
        }
    }

    // ---------------------------------------------------------------------
    // WORKER HARDWARE
    // ---------------------------------------------------------------------
    fn drain_device_events(&mut self) {
        while let Ok((key, photo)) = self.photo_rx.try_recv() {
            if key == self.photo_key && self.device_connected {
                self.photo = photo;
            }
        }
        while let Ok(event) = self.dev_rx.try_recv() {
            match event {
                DevEvent::Status {
                    connected,
                    product,
                    info,
                } => {
                    let was_connected = self.device_connected;
                    self.device_connected = connected;
                    self.device_connecting = false;
                    if !product.is_empty() {
                        self.device_product = product;
                    }

                    if connected {
                        if let Some(info) = info {
                            self.apply_device_info(&info);
                            let key = info.key.clone();
                            let name = info.name.clone();
                            self.photo = None;
                            self.photo_key = key.clone();
                            let runtime = self.om_runtime.clone();
                            let tx = self.photo_tx.clone();
                            std::thread::spawn(move || {
                                let photo = crate::openmouse::load_photo(&runtime, &key, &name);
                                let _ = tx.send((key, photo));
                            });
                        }
                        if !was_connected {
                            self.toast = Some((
                                format!("Mouse connesso: {}", self.device_product),
                                Instant::now(),
                            ));
                        }
                    } else {
                        self.device_dpi = None;
                        self.device_polling = None;
                        self.dpi_status = "Non connesso".into();
                        self.dpi_status_ok = false;
                        self.polling_status = "Non connesso".into();
                        self.polling_status_ok = false;
                        self.analog = None;
                        self.finalmouse = None;
                        self.magnetic_status = "Non connesso".into();
                        self.magnetic_status_ok = false;
                        self.clear_mouse_settings();
                        if self.page == Page::Magnetic {
                            self.page = Page::Dpi;
                        }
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
                    self.dpi = value;
                    self.dpi_slider = value.min(10000);
                    self.device_dpi = Some(value);
                    if self.device_connected {
                        self.dpi_status = format!("{value} DPI");
                        self.dpi_status_ok = true;
                    }
                }
                DevEvent::DpiSynced(value) => {
                    if !self.device_connected || self.pending_dpi.is_some() || value <= 0 {
                        continue;
                    }
                    let min = self.dpi_min.max(1);
                    let max = self.dpi_max.max(min);
                    let value = value.clamp(min, max);
                    if self.device_dpi != Some(value) || self.dpi != value {
                        self.dpi = value;
                        self.dpi_slider = value.min(10000);
                        self.device_dpi = Some(value);
                        self.dpi_status = format!("{value} DPI");
                        self.dpi_status_ok = true;
                        self.settings.update_active_profile("dpi", json!(value));
                    }
                }
                DevEvent::DpiFailed(message) => {
                    self.dpi_status = message;
                    self.dpi_status_ok = false;
                }
                DevEvent::PollingApplied(rate) => {
                    self.device_polling = Some(rate);
                    self.polling = normalize_polling(rate);
                    if self.device_connected {
                        self.polling_status = format!("{rate} Hz");
                        self.polling_status_ok = true;
                    }
                }
                DevEvent::PollingFailed(message) => {
                    self.polling_status = message;
                    self.polling_status_ok = false;
                }
                DevEvent::AnalogApplied { button, state } => {
                    if let Some(analog) = self.analog.as_mut() {
                        if let Some(slot) = analog.buttons.get_mut(button) {
                            *slot = state;
                        }
                    }
                    self.magnetic_status = "Applicato".into();
                    self.magnetic_status_ok = true;
                }
                DevEvent::FinalmouseApplied(tmr) => {
                    self.finalmouse = Some(tmr);
                    self.magnetic_status = "Applicato".into();
                    self.magnetic_status_ok = true;
                }
                DevEvent::MagneticFailed(message) => {
                    self.magnetic_status = message;
                    self.magnetic_status_ok = false;
                }
                DevEvent::Diagnostics(lines) => {
                    for line in lines {
                        eprintln!("[Dispositivo] {line}");
                    }
                }
                DevEvent::Settings { info, error } => self.apply_settings(info, error),
                DevEvent::Candidates(cards, nature) => {
                    self.mouse_cards = cards;
                    self.nature = Some(nature);
                }
            }
        }
        self.kb_events();
    }

    /// Copia nel modello UI i dati letti dal driver OpenMouse.
    fn apply_device_info(&mut self, info: &DeviceInfo) {
        self.device_product = info.name.clone();
        self.device_brand = info.brand.clone();
        self.device_vid = info.vendor_id;
        self.device_pid = info.product_id;
        self.device_key = info.key.clone();
        self.dpi_min = info.dpi_min.max(1);
        self.dpi_max = info.dpi_max.max(self.dpi_min);
        self.dpi_step = info.dpi_step.max(1);
        self.polling_rates = polling_rate_choices(&info.supported_polling_rates, info.polling_rate);
        if let Some(level) = info.battery_percent {
            self.battery = Some((level, level, info.charging));
            if info.charging {
                self.low_battery_notified = false;
            }
        } else {
            self.battery = None;
        }
        self.pending_dpi = None;
        if info.dpi > 0 {
            self.dpi = info.dpi;
            self.dpi_slider = info.dpi.min(10000);
            self.device_dpi = Some(info.dpi);
            self.dpi_status = format!("{} DPI", info.dpi);
            self.dpi_status_ok = true;
        } else {
            self.device_dpi = None;
            self.dpi_status = "Non disponibile".into();
            self.dpi_status_ok = false;
        }
        if info.polling_rate > 0 {
            self.polling = info.polling_rate;
            self.device_polling = Some(info.polling_rate);
            self.polling_status = format!("{} Hz", info.polling_rate);
            self.polling_status_ok = true;
        } else {
            self.device_polling = None;
            self.polling_status = "Non disponibile".into();
            self.polling_status_ok = false;
        }
        self.analog = info.analog.clone();
        self.finalmouse = info.finalmouse.clone();
        self.mouse_settings = info.settings.clone();
        if self.page == Page::Avanzate && !self.has_advanced() {
            self.page = Page::Dpi;
        }
        if self.analog.is_some() || self.finalmouse.is_some() {
            self.magnetic_status = "Valori letti dal mouse".into();
            self.magnetic_status_ok = true;
        } else {
            self.magnetic_status = String::new();
            self.magnetic_status_ok = true;
            if self.page == Page::Magnetic {
                self.page = Page::Dpi;
            }
        }
    }

    /// Il mouse collegato dichiara impostazioni fuori dalla pagina Illuminazione.
    pub(crate) fn has_advanced(&self) -> bool {
        self.mouse_settings
            .iter()
            .any(|voce| voce.group != "Illuminazione")
    }

    fn clear_mouse_settings(&mut self) {
        self.mouse_settings.clear();
        self.mouse_bozze.clear();
        self.mouse_settings_error = None;
        if self.page == Page::Avanzate {
            self.page = Page::Dpi;
        }
    }

    pub(crate) fn write_mouse_setting(&mut self, id: String, value: Value) {
        if !self.device_connected {
            return;
        }
        self.mouse_writes += 1;
        self.mouse_settings_error = None;
        let key = self.device_key.clone();
        let _ = self.dev_tx.send(DevCmd::SetSetting { key, id, value });
    }

    pub(crate) fn read_mouse_settings(&mut self) {
        if self.device_connected {
            self.mouse_writes += 1;
            let _ = self.dev_tx.send(DevCmd::ReadSettings);
        }
    }

    pub(crate) fn apply_settings(&mut self, info: Option<Box<DeviceInfo>>, error: Option<String>) {
        self.mouse_writes = self.mouse_writes.saturating_sub(1);
        if let Some(info) = info.filter(|info| self.device_connected && info.key == self.device_key) {
            // Un DPI appena scelto e non ancora inviato non va sovrascritto.
            let pending = self.pending_dpi;
            let dpi = self.device_dpi;
            self.apply_device_info(&info);
            if let Some((value, _)) = pending {
                self.dpi = value;
                self.pending_dpi = pending;
            } else if info.dpi > 0 && dpi != Some(info.dpi) {
                self.settings.update_active_profile("dpi", json!(info.dpi));
            }
        }
        if let Some(message) = error {
            self.toast = Some((format!("Mouse: {message}"), Instant::now()));
            self.mouse_settings_error = Some(message);
        }
    }

    /// Periferiche con luci pilotate dall'app (non da OpenRGB).
    pub(crate) fn luci_esterne(&self) -> Vec<LuceEsterna> {
        let mut esterne = Vec::new();
        let impostazioni: Vec<Impostazione> = self
            .mouse_settings
            .iter()
            .filter(|voce| voce.group == "Illuminazione")
            .cloned()
            .collect();
        if self.device_connected && !impostazioni.is_empty() {
            esterne.push(LuceEsterna {
                chiave: "mouse".into(),
                nome: self.short_name(),
                impostazioni,
            });
        }
        esterne.extend(self.kb_ui.as_ref().and_then(KbUi::external_light));
        esterne
    }

    /// Inoltra una modifica chiesta dalla pagina Illuminazione al suo worker.
    pub(crate) fn applica_luce(&mut self, chiave: &str, id: String, value: Value) {
        if chiave == "mouse" {
            self.write_mouse_setting(id, value);
        } else if let Some(kb) = self.kb_ui.as_mut().filter(|_| chiave == "tastiera") {
            kb.set_external_light(&id, &value);
            self.kb_flush();
        }
    }

    /// Il mouse collegato ha tasti magnetici regolabili.
    pub(crate) fn has_magnetic(&self) -> bool {
        self.analog.is_some() || self.finalmouse.is_some()
    }

    pub(crate) fn set_analog_button(&mut self, button: usize, state: AnalogButton) {
        self.magnetic_status = "Invio".into();
        self.magnetic_status_ok = true;
        let _ = self.dev_tx.send(DevCmd::SetAnalogButton { button, state });
    }

    pub(crate) fn set_finalmouse_click_mode(&mut self, left: i32, right: i32) {
        self.magnetic_status = "Invio".into();
        self.magnetic_status_ok = true;
        let _ = self
            .dev_tx
            .send(DevCmd::SetFinalmouseClickMode { left, right });
    }

    pub(crate) fn set_finalmouse_tmr(&mut self, left: i32, right: i32, hyst_l: i32, hyst_r: i32) {
        self.magnetic_status = "Invio".into();
        self.magnetic_status_ok = true;
        let _ = self.dev_tx.send(DevCmd::SetFinalmouseTmr {
            left,
            right,
            hyst_l,
            hyst_r,
        });
    }

    /// Tasti e posizioni del mouse collegato (sagoma generica se sconosciuto).
    pub(crate) fn mouse_layout(&self) -> &'static crate::ui::layouts::MouseLayout {
        crate::ui::layouts::for_device(&self.device_key, &self.device_product)
    }

    /// Nome breve per la barra laterale e la scheda dispositivo.
    pub(crate) fn short_name(&self) -> String {
        let name = self.device_product.trim();
        if name.is_empty() || name.eq_ignore_ascii_case("mouse") {
            return "Mouse".into();
        }
        let brand = self.device_brand.trim();
        let mut rest = name;
        if !brand.is_empty()
            && name.len() > brand.len()
            && name[..brand.len()].eq_ignore_ascii_case(brand)
        {
            rest = name[brand.len()..].trim_start_matches([' ', '-', '_']);
        }
        let mut out = String::new();
        for word in rest.split_whitespace().take(3) {
            let extra = word.chars().count() + usize::from(!out.is_empty());
            if !out.is_empty() && out.chars().count() + extra > 18 {
                break;
            }
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(word);
        }
        if out.is_empty() {
            name.chars().take(18).collect()
        } else {
            out
        }
    }

    pub(crate) fn poll_battery_hardware(&mut self) {
        let _ = self.dev_tx.send(DevCmd::Battery);
    }

    /// Torna al selettore dispositivi e rilegge mouse e tastiere.
    pub(crate) fn open_picker(&mut self) {
        self.view = ViewMode::Picker;
        self.kb_error = None;
        self.kb_connecting = None;
        self.kb_scanning = true;
        self.kb.send(KbCmd::Scan);
        let _ = self.dev_tx.send(DevCmd::ListCandidates);
        self.cuffie.elenca();
    }

    /// Apre la pagina del mouse indicato nella scheda del selettore.
    pub(crate) fn pick_mouse(&mut self, key: &str) {
        self.page = Page::Dpi;
        self.view = ViewMode::Mouse;
        if key != self.device_key {
            self.clear_mouse_settings();
            self.device_connecting = true;
            self.polling_status = "Connessione in corso".into();
            self.polling_status_ok = true;
            let _ = self.dev_tx.send(DevCmd::ConnectKey(key.to_string()));
        }
    }

    /// Connette la tastiera scelta nel selettore dispositivi.
    pub(crate) fn pick_keyboard(&mut self, key: &str) {
        if self.kb_connecting.is_some() {
            return;
        }
        if let Some(kb) = self.kb_ui.as_ref() {
            // Già collegata: si torna alle pagine, senza perdere le bozze.
            if kb.snapshot.key == key {
                self.view = ViewMode::Keyboard;
                return;
            }
            self.kb.send(KbCmd::Disconnect(kb.snapshot.key.clone()));
            self.kb_ui = None;
        }
        self.kb_error = None;
        self.kb_connecting = Some(key.to_string());
        self.kb.send(KbCmd::Connect(key.to_string()));
    }

    /// Rilegge lo stato dal mouse: ogni 2 s con la finestra attiva, ogni 30 s
    /// in background. Serve anche a vedere il DPI cambiato dal tasto fisico.
    fn tick_status(&mut self, ctx: &egui::Context) {
        let focused = ctx.input(|input| input.focused);
        let gained = focused && !self.was_focused;
        self.was_focused = focused;
        let interval = if focused {
            Duration::from_secs(2)
        } else {
            Duration::from_secs(30)
        };
        if gained || self.last_status_poll.elapsed() >= interval {
            if self.pending_dpi.is_some()
                || self.recording
                || self.playing
                || self.ac_running
            {
                return;
            }
            self.last_status_poll = Instant::now();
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
                AppEvent::InputBlocked => {
                    self.toast = Some((
                        crate::input::BLOCKED_MESSAGE.into(),
                        Instant::now(),
                    ));
                }
                AppEvent::TrayQuit => self.quit_now(),
            }
        }
    }

    // ---------------------------------------------------------------------
    // AZIONI
    // ---------------------------------------------------------------------
    pub(crate) fn request_dpi(&mut self, value: i32) {
        let min = self.dpi_min.max(1);
        let max = self.dpi_max.max(min);
        let value = value.clamp(min, max);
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
        self.dpi_status = dpi_status_text(value, self.device_connected);
        self.dpi_status_ok = true;
    }

    pub(crate) fn change_polling(&mut self, rate: i32) {
        let rate = normalize_polling(rate);
        self.settings
            .update_active_profile("polling_rate", json!(rate));
        self.polling_status = polling_status_text(rate, self.device_connected);
        self.polling_status_ok = true;
        if self.device_connected {
            // Il valore mostrato cambia solo quando il mouse lo conferma.
            let _ = self.dev_tx.send(DevCmd::SetPolling(rate));
        } else {
            self.polling = rate;
        }
    }

    pub(crate) fn read_polling(&mut self) {
        self.polling_status = "In lettura".into();
        self.polling_status_ok = true;
        let _ = self.dev_tx.send(DevCmd::ReadPolling);
    }

    pub(crate) fn retry_connection(&mut self) {
        self.device_connecting = true;
        self.polling_status = "Connessione in corso".into();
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
        let (dpi, saved_polling, remap) = profile_values(&profile);
        let min = self.dpi_min.max(1);
        let max = self.dpi_max.max(min);
        let dpi = dpi.clamp(min, max);
        self.dpi = dpi;
        self.dpi_slider = dpi.min(10000);
        self.remap = remap;
        self.publish_mappings();

        if self.device_connected {
            let _ = self.dev_tx.send(DevCmd::SetDpi(dpi));
            let _ = self.dev_tx.send(DevCmd::SetPolling(saved_polling));
        } else {
            self.polling = saved_polling;
        }
        self.dpi_status = dpi_status_text(dpi, self.device_connected);
        self.polling_status = polling_status_text(saved_polling, self.device_connected);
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
        self.publish_mappings();
    }

    /// Copia la rimappatura corrente nel blocco letto dal hook.
    fn publish_mappings(&self) {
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
            if !self.ensure_input_ready() {
                return;
            }
            self.ac_running = self.autoclicker.start();
        }
    }

    /// Controlla che l'iniezione sia disponibile prima di avviare clic
    /// automatico o macro, con un avviso chiaro se manca.
    fn ensure_input_ready(&mut self) -> bool {
        if crate::input::ensure_devices().is_ok() {
            return true;
        }
        self.toast = Some((crate::input::UNAVAILABLE_MESSAGE.into(), Instant::now()));
        false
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
        if !self.ensure_input_ready() {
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
        if steps.is_empty() || !self.ensure_input_ready() {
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

    /// Vero quando il hook mouse e' installato e riceve gli eventi.
    pub(crate) fn hook_running(&self) -> bool {
        self.hook.is_running()
    }

    /// Vero quando un valore mostrato differisce da quello confermato dal mouse.
    pub(crate) fn is_dirty(&self) -> bool {
        if !self.device_connected {
            return false;
        }
        let dpi = self.device_dpi.is_some_and(|value| value != self.dpi);
        let polling = self.device_polling.is_some_and(|value| value != self.polling);
        dpi || polling
    }

    /// Riporta DPI e polling ai valori confermati dal mouse.
    pub(crate) fn revert_to_device(&mut self) {
        if !self.device_connected {
            self.toast = Some((
                "Mouse non collegato: nessun valore da ripristinare.".into(),
                Instant::now(),
            ));
            return;
        }
        let Some(dpi) = self.device_dpi else {
            self.toast = Some((
                "Il mouse non ha ancora riportato i DPI.".into(),
                Instant::now(),
            ));
            return;
        };
        let polling = self.device_polling.unwrap_or(self.polling);
        self.dpi = dpi;
        self.dpi_slider = dpi.min(10000);
        self.polling = polling;
        self.pending_dpi = None;
        self.settings.update_active_profile("dpi", json!(dpi));
        self.settings
            .update_active_profile("polling_rate", json!(polling));
        self.dpi_status = format!("{dpi} DPI");
        self.polling_status = format!("{polling} Hz");
        self.dpi_status_ok = true;
        self.polling_status_ok = true;
        self.toast = Some(("Valori riportati a quelli del mouse.".into(), Instant::now()));
    }

    /// Scorciatoie: 1-5 cambiano sezione, Ctrl+Z ripristina i valori del mouse.
    fn shortcuts(&mut self, ctx: &egui::Context) {
        if self.view != ViewMode::Mouse || ctx.wants_keyboard_input() {
            return;
        }
        let keys = [
            egui::Key::Num1,
            egui::Key::Num2,
            egui::Key::Num3,
            egui::Key::Num4,
            egui::Key::Num5,
        ];
        let (revert, section) = ctx.input(|input| {
            let command = input.modifiers.command;
            let mut section = None;
            for (index, key) in keys.iter().enumerate() {
                if input.key_pressed(*key) {
                    section = Some(index);
                    break;
                }
            }
            (
                command && input.key_pressed(egui::Key::Z),
                section,
            )
        });
        if let Some(index) = section {
            self.page = match index {
                0 => Page::Dpi,
                1 => Page::Polling,
                2 => Page::Remap,
                3 => Page::Macro,
                _ => Page::Battery,
            };
        }
        if revert {
            self.revert_to_device();
        }
    }

    // ---------------------------------------------------------------------
    // LAYOUT
    // ---------------------------------------------------------------------
    fn show_toast(&mut self, ctx: &egui::Context) {
        let Some((text, at)) = self.toast.clone() else {
            return;
        };
        let age = at.elapsed().as_secs_f32();
        if age > tokens::motion::TOAST_DURATION {
            self.toast = None;
            return;
        }
        crate::ui::widgets::toast::toast(ctx, &text, age);
    }
}

impl App {
    /// Chiusura totale: ferma i thread e termina il processo.
    fn quit_now(&mut self) -> ! {
        self.shutdown_threads();
        std::thread::sleep(Duration::from_millis(120));
        crate::tray::exit_now()
    }

    /// Ferma tutti i thread prima della chiusura del processo.
    fn shutdown_threads(&mut self) {
        self.autoclicker.stop();
        self.player.stop();
        self.recorder = None;
        self.hook.stop();
        self.kb.send(KbCmd::Shutdown);
        self.cuffie.chiudi();
        self.luci.chiudi();
        let _ = self.dev_tx.send(DevCmd::Shutdown);
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Senza area di notifica la X chiude l'app: prima si chiede delle bozze
        // della tastiera.
        let hides = self.tray.is_some() && crate::tray::can_hide_window();
        if !hides && ctx.input(|i| i.viewport().close_requested()) {
            if let Some(kb) = self.kb_ui.as_mut().filter(|kb| !kb.unsaved().is_empty()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                kb.leaving = Some(Leave::Quit);
                self.view = ViewMode::Keyboard;
            }
        }
        // La X non chiude: manda l'app nell'area di notifica. Il menu
        // dell'icona ha la voce "Chiudi", che termina il processo. Dove la
        // finestra non si può ripristinare (Wayland nativo) la X chiude l'app.
        if let Some(tray) = &self.tray {
            if crate::tray::can_hide_window() && ctx.input(|i| i.viewport().close_requested()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                tray.hide_window(ctx);
            }
        }

        self.drain_device_events();
        self.drain_update_events();
        self.drain_app_events();
        let audio_attivo = self.cuffie.aggiorna();
        let luci_attive = self.luci.aggiorna();
        self.tick_status(ctx);
        self.tick_pending_dpi();
        self.refresh_ac_state();
        self.shortcuts(ctx);

        crate::ui::shell::draw(self, ctx);
        self.kb_flush();
        self.modals_ui(ctx);
        if self.modal.is_none() {
            if let Some(info) = self.pending_update.take() {
                self.modal = Some(Modal::Update(UpdateDialog {
                    info,
                    phase: UpdatePhase::Available,
                }));
            }
        }
        self.show_toast(ctx);

        // Un risveglio al secondo riceve gli eventi del worker hardware e la
        // batteria; piu' frequente solo quando c'e' qualcosa da mostrare.
        let busy = self.toast.is_some()
            || audio_attivo
            || luci_attive
            || self.device_connecting
            || self.pending_dpi.is_some()
            || self.kb_scanning
            || self.mouse_writes > 0
            || self.kb_connecting.is_some()
            || self.kb_ui.as_ref().is_some_and(|ui| ui.busy())
            || matches!(self.modal, Some(Modal::Update(_)));
        ctx.request_repaint_after(Duration::from_millis(if busy { 250 } else { 1000 }));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.shutdown_threads();
    }
}

pub(crate) fn normalize_polling(rate: i32) -> i32 {
    if rate > 0 {
        rate
    } else {
        1000
    }
}

/// Frequenze da mostrare: quelle del mouse, con l'attuale sempre presente.
fn polling_rate_choices(supported: &[i32], current: i32) -> Vec<i32> {
    let mut out: Vec<i32> = supported.iter().copied().filter(|rate| *rate > 0).collect();
    if out.is_empty() {
        out = vec![1000, 500, 125];
    }
    if current > 0 && !out.contains(&current) {
        out.push(current);
    }
    out.sort_unstable_by(|a, b| b.cmp(a));
    out.dedup();
    out
}

pub(crate) fn truncate_chars(text: &str, max: usize) -> String {
    if text.chars().count() > max {
        format!("{}...", text.chars().take(max).collect::<String>())
    } else {
        text.to_string()
    }
}

fn profile_values(profile: &Value) -> (i32, i32, Map<String, Value>) {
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
    (dpi, polling, remap)
}

fn dpi_status_text(value: i32, connected: bool) -> String {
    if connected {
        format!("{value} DPI")
    } else {
        format!("{value} DPI · salvato")
    }
}

fn polling_status_text(rate: i32, connected: bool) -> String {
    if connected {
        "In applicazione".into()
    } else {
        format!("{rate} Hz")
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
fn device_worker(rx: Receiver<DevCmd>, tx: Sender<DevEvent>, runtime: MouseRuntime) {
    let mut device = Device::new(runtime);
    let mut last_connected = false;

    let send_status = |device: &Device, tx: &Sender<DevEvent>, connected: bool| {
        let _ = tx.send(DevEvent::Status {
            connected,
            product: device.product_name.clone(),
            info: if connected {
                device.info.clone().map(Box::new)
            } else {
                None
            },
        });
        let _ = tx.send(DevEvent::Diagnostics(device.last_scan.clone()));
    };

    while let Ok(cmd) = rx.recv() {
        match cmd {
            DevCmd::Shutdown => {
                device.disconnect();
                break;
            }
            DevCmd::Connect => match device.connect() {
                Ok(()) => {
                    last_connected = true;
                    send_status(&device, &tx, true);
                }
                Err(_) => {
                    last_connected = false;
                    send_status(&device, &tx, false);
                }
            },
            DevCmd::ConnectKey(key) => match device.connect_key(Some(&key)) {
                Ok(()) => {
                    last_connected = true;
                    send_status(&device, &tx, true);
                }
                Err(error) => {
                    last_connected = false;
                    let _ = tx.send(DevEvent::DpiFailed(format!(
                        "Mouse non connesso: {error}"
                    )));
                    send_status(&device, &tx, false);
                }
            },
            DevCmd::ListCandidates => {
                let nature = device.classifica().clone();
                // Senza risposta restano comunque le tastiere.
                let cards = device.list_candidates().unwrap_or_default();
                let _ = tx.send(DevEvent::Candidates(cards, nature));
            }
            DevCmd::SetDpi(value) => {
                if !device.is_connected {
                    let _ = tx.send(DevEvent::DpiFailed("DPI non inviati".into()));
                    continue;
                }
                match device.set_dpi(value, value) {
                    Ok(applied) => {
                        let _ = tx.send(DevEvent::DpiApplied(applied));
                    }
                    Err(_) => {
                        let _ = tx.send(DevEvent::DpiFailed("Invio DPI non riuscito".into()));
                    }
                }
            }
            DevCmd::SetPolling(rate) => {
                if !device.is_connected || rate <= 0 {
                    let _ = tx.send(DevEvent::PollingFailed(
                        "Frequenza non inviata".into(),
                    ));
                    continue;
                }
                match device.set_polling_rate(rate as u32) {
                    Ok(applied) => {
                        let _ = tx.send(DevEvent::PollingApplied(applied));
                    }
                    Err(_) => {
                        let _ = tx.send(DevEvent::PollingFailed(
                            "Modifica non riuscita".into(),
                        ));
                    }
                }
            }
            DevCmd::SetAnalogButton { button, state } => {
                if !device.is_connected {
                    let _ = tx.send(DevEvent::MagneticFailed("Mouse non connesso".into()));
                    continue;
                }
                match device.set_analog_button(button, state) {
                    Ok(applied) => {
                        let _ = tx.send(DevEvent::AnalogApplied {
                            button,
                            state: applied,
                        });
                    }
                    Err(error) => {
                        let _ = tx.send(DevEvent::MagneticFailed(format!(
                            "Modifica non riuscita: {error}"
                        )));
                    }
                }
            }
            DevCmd::SetFinalmouseClickMode { left, right } => {
                if !device.is_connected {
                    let _ = tx.send(DevEvent::MagneticFailed("Mouse non connesso".into()));
                    continue;
                }
                match device.set_finalmouse_click_mode(left, right) {
                    Ok(applied) => {
                        let _ = tx.send(DevEvent::FinalmouseApplied(applied));
                    }
                    Err(error) => {
                        let _ = tx.send(DevEvent::MagneticFailed(format!(
                            "Modifica non riuscita: {error}"
                        )));
                    }
                }
            }
            DevCmd::SetFinalmouseTmr {
                left,
                right,
                hyst_l,
                hyst_r,
            } => {
                if !device.is_connected {
                    let _ = tx.send(DevEvent::MagneticFailed("Mouse non connesso".into()));
                    continue;
                }
                match device.set_finalmouse_tmr(left, right, hyst_l, hyst_r) {
                    Ok(applied) => {
                        let _ = tx.send(DevEvent::FinalmouseApplied(applied));
                    }
                    Err(error) => {
                        let _ = tx.send(DevEvent::MagneticFailed(format!(
                            "Modifica non riuscita: {error}"
                        )));
                    }
                }
            }
            DevCmd::ReadPolling => {
                if !device.is_connected {
                    match device.connect() {
                        Ok(()) => {
                            last_connected = true;
                            send_status(&device, &tx, true);
                        }
                        Err(_) => {
                            last_connected = false;
                            send_status(&device, &tx, false);
                            let _ = tx.send(DevEvent::PollingFailed(
                                "Lettura non riuscita".into(),
                            ));
                        }
                    }
                }
                if device.is_connected {
                    match device.refresh_status() {
                        Ok(info) => {
                            if info.dpi > 0 {
                                let _ = tx.send(DevEvent::DpiSynced(info.dpi));
                            }
                            if info.polling_rate > 0 {
                                let _ = tx.send(DevEvent::PollingApplied(info.polling_rate));
                            } else {
                                let _ = tx.send(DevEvent::PollingFailed(
                                    "Non disponibile".into(),
                                ));
                            }
                        }
                        Err(_) => {
                            let _ = tx.send(DevEvent::PollingFailed(
                                "Lettura non riuscita".into(),
                            ));
                            let _ = tx.send(DevEvent::Diagnostics(device.last_scan.clone()));
                        }
                    }
                }
            }
            DevCmd::SetSetting { key, id, value } => {
                let result = if device.key() == Some(key.as_str()) {
                    device.set_setting(&id, &value)
                } else {
                    Err(crate::device::DeviceError::NotConnected)
                };
                // Si rilegge anche dopo un errore: la UI torna ai valori veri.
                let _ = tx.send(settings_event(
                    &mut device,
                    result.map_err(|e| format!("Modifica non riuscita: {e}")),
                ));
            }
            DevCmd::ReadSettings => {
                let _ = tx.send(settings_event(&mut device, Ok(())));
            }
            DevCmd::Battery => {
                if !device.is_connected {
                    let _ = device.connect();
                    if device.is_connected {
                        last_connected = true;
                        send_status(&device, &tx, true);
                    } else if last_connected {
                        last_connected = false;
                        send_status(&device, &tx, false);
                    }
                }
                if device.is_connected {
                    if let Ok(info) = device.refresh_status() {
                        if info.dpi > 0 {
                            let _ = tx.send(DevEvent::DpiSynced(info.dpi));
                        }
                        if let Some(level) = info.battery_percent {
                            let _ = tx.send(DevEvent::Battery {
                                level,
                                raw: level,
                                charging: info.charging,
                            });
                        }
                    }
                }
            }
        }
    }
}

fn settings_event(device: &mut Device, written: Result<(), String>) -> DevEvent {
    let (info, read_error) = match device.rileggi() {
        Ok(info) => (Some(Box::new(info)), None),
        Err(e) => (None, Some(format!("Lettura non riuscita: {e}"))),
    };
    DevEvent::Settings {
        info,
        error: written.err().or(read_error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn shortcut_requires_every_key_to_be_valid() {
        let mut edit = ButtonEdit {
            button_id: "button_x1".into(),
            kind: 2,
            target: 0,
            keys: "ctrl+c".into(),
            interval: 40,
            macro_name: String::new(),
            error: None,
        };
        assert!(edit.to_config().is_some());
        edit.keys = "ctrl+nonvalido".into();
        assert!(edit.to_config().is_none());
        edit.keys = " + ".into();
        assert!(edit.to_config().is_none());
    }

    #[test]
    fn renders_all_pages_without_panicking() {
        let path = std::env::temp_dir().join(format!(
            "razer_settings_test_{}.json",
            std::process::id()
        ));
        let settings = Settings::load(path.clone());
        let mut app = App::build_state(settings);
        app.device_product = "Razer Viper V3 HyperSpeed".into();
        app.device_brand = "Razer".into();
        app.device_vid = 0x1532;
        app.device_pid = 0x00B8;
        app.polling_rates = vec![8000, 4000, 2000, 1000, 500, 250, 125];
        app.dpi_min = 100;
        app.dpi_max = 8500;
        app.dpi_step = 100;
        app.photo = Some(MousePhoto {
            filename: "test.png".into(),
            width: 2,
            height: 2,
            rgba: Arc::new(vec![255; 2 * 2 * 4]),
            crop: (0, 0, 1, 1),
        });

        let ctx = egui::Context::default();
        // I font devono essere registrati prima del primo frame.
        ui_theme::install_fonts(&ctx);
        ui_theme::apply_industrial_theme(&ctx, &ui_theme::Theme::resolved());
        app.analog = Some(AnalogTuning {
            max_actuation: 10,
            max_rapid_trigger: 5,
            max_haptics: 5,
            buttons: vec![
                AnalogButton {
                    actuation: 5,
                    rapid_trigger: 2,
                    haptics: 3,
                    rapid_trigger_enabled: true,
                };
                2
            ],
        });
        for width in [1280.0, 1600.0] {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::pos2(0.0, 0.0),
                    egui::vec2(width, 900.0),
                )),
                ..Default::default()
            };
            for page in [
                Page::Dpi,
                Page::Polling,
                Page::Remap,
                Page::Magnetic,
                Page::Macro,
                Page::Battery,
            ] {
                app.page = page;
                let _ = ctx.run(input.clone(), |ctx| {
                    crate::ui::shell::draw(&mut app, ctx);
                    app.modals_ui(ctx);
                    app.show_toast(ctx);
                });
            }
        }
        app.analog = None;
        app.finalmouse = Some(FinalmouseTmr {
            click_mode_l: 1,
            click_mode_r: 1,
            release_l: 0,
            release_r: 0,
            intent_l: None,
            intent_r: None,
            thr_l: 20,
            thr_r: 20,
            hyst_l: 220,
            hyst_r: 220,
        });
        app.page = Page::Magnetic;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(1600.0, 900.0),
            )),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            crate::ui::shell::draw(&mut app, ctx);
            app.modals_ui(ctx);
            app.show_toast(ctx);
        });
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(1280.0, 900.0),
            )),
            ..Default::default()
        };

        let modals = [
            Modal::NewProfile(String::new()),
            Modal::NewProfile("FPS".to_string()),
            Modal::DeleteProfile("Gaming".to_string()),
            Modal::SaveMacro(String::new()),
            Modal::DeleteMacro("Esempio clic rapido".to_string()),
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
