//! Editor di un'azione (`KeyAction`): serve ai tasti, alla manopola e alle
//! voci Vial. Le azioni restano JSON, così ciò che l'app non conosce (`raw`)
//! si conserva.

use super::chip;
use crate::keyboard::{KbSnapshot, KbSpecial, MODIFIERS, MOUSE_ACTIONS};
use crate::ui::tokens;
use crate::ui::widgets::{
    button::{Button, Size},
    input, text,
};
use eframe::egui::{self, Key, Ui};
use serde_json::{json, Value};

const KINDS: [(&str, &str); 12] = [
    ("default", "Predefinito"),
    ("disabled", "Disabilita"),
    ("keyboard", "Tasto"),
    ("consumer", "Media"),
    ("system", "Sistema"),
    ("mouse", "Mouse"),
    ("macro", "Macro"),
    ("layer", "Livello"),
    ("tap-hold", "Tap / Hold"),
    ("key-toggle", "On/off"),
    ("dynamic", "Dinamico (DKS)"),
    ("special", "Speciale"),
];

const MACRO_MODES: [(&str, &str); 4] = [
    ("once", "Una volta"),
    ("repeat", "Ripeti"),
    ("toggle", "Avvia/ferma"),
    ("while-held", "Finché premuto"),
];

const STAGES: [(&str, &str); 3] = [("none", "—"), ("tap", "Tocco"), ("hold", "Tieni")];
const DEPTHS: [&str; 4] = ["Scende 1", "Scende 2", "Risale 2", "Risale 1"];

/// Cosa può offrire l'editor nel punto in cui è usato.
pub struct Offer<'a> {
    pub snapshot: &'a KbSnapshot,
    pub kinds: Vec<String>,
    pub specials: &'a [KbSpecial],
    /// Corsa massima per le profondità DKS.
    pub max_mm: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ActionForm {
    pub kind: String,
    pub usage: u16,
    pub modifiers: u8,
    pub consumer: u64,
    pub system: u64,
    pub mouse: String,
    pub macro_index: u64,
    pub macro_mode: String,
    pub repeat: u32,
    pub layer: u64,
    pub layer_mode: String,
    pub tap: u16,
    pub hold: u16,
    pub ms: u32,
    pub depths: [f64; 4],
    /// (tasto, fase a ciascuna profondità)
    pub dks: Vec<(u16, [String; 4])>,
    pub special: i64,
    pub special_label: String,
    search: String,
    /// Campo tasto a cui va la scelta (tap/hold, righe DKS).
    field: usize,
    capturing: bool,
}

/// Valori di partenza sensati per ogni tipo di azione.
impl Default for ActionForm {
    fn default() -> Self {
        Self {
            kind: "default".into(),
            usage: 0,
            modifiers: 0,
            consumer: 0,
            system: 0,
            mouse: "left".into(),
            macro_index: 0,
            macro_mode: "once".into(),
            repeat: 1,
            layer: 0,
            layer_mode: "momentary".into(),
            tap: 0,
            hold: 0,
            ms: 200,
            depths: [0.6, 2.4, 2.4, 0.6],
            dks: Vec::new(),
            special: 0,
            special_label: String::new(),
            search: String::new(),
            field: 0,
            capturing: false,
        }
    }
}

impl ActionForm {
    pub fn from_value(action: &Value) -> Self {
        let num = |name: &str| action.get(name).and_then(Value::as_u64).unwrap_or(0);
        let text = |name: &str| action.get(name).and_then(Value::as_str).unwrap_or("");
        let kind = action.get("kind").and_then(Value::as_str).unwrap_or("default");
        let mut form = Self {
            kind: kind.to_string(),
            ..Self::default()
        };
        match kind {
            "keyboard" => {
                form.usage = num("usage") as u16;
                form.modifiers = num("modifiers") as u8;
            }
            "key-toggle" => form.usage = num("usage") as u16,
            "consumer" => form.consumer = num("usage"),
            "system" => form.system = num("usage"),
            "mouse" => form.mouse = text("action").into(),
            "macro" => {
                form.macro_index = num("index");
                form.macro_mode = text("mode").into();
                form.repeat = num("repeat").max(1) as u32;
            }
            "layer" => {
                form.layer = num("layer");
                form.layer_mode = text("mode").into();
            }
            "tap-hold" => {
                form.tap = num("tap") as u16;
                form.hold = num("hold") as u16;
                form.ms = num("ms") as u32;
            }
            "dynamic" => {
                if let Some(depths) = action.get("depths").and_then(Value::as_array) {
                    for (to, from) in form.depths.iter_mut().zip(depths) {
                        *to = from.as_f64().unwrap_or(*to);
                    }
                }
                for key in action.get("keys").and_then(Value::as_array).into_iter().flatten() {
                    let usage = key.get("usage").and_then(Value::as_u64).unwrap_or(0) as u16;
                    let stages = std::array::from_fn(|i| {
                        key.get("stages")
                            .and_then(|s| s.get(i))
                            .and_then(Value::as_str)
                            .unwrap_or("none")
                            .to_string()
                    });
                    form.dks.push((usage, stages));
                }
            }
            "special" => {
                form.special = action.get("code").and_then(Value::as_i64).unwrap_or(0);
                form.special_label = text("label").into();
            }
            _ => {}
        }
        form
    }

    /// L'azione da scrivere, o il motivo per cui manca qualcosa.
    pub fn to_value(&self) -> Result<Value, &'static str> {
        let key = |usage: u16| (usage != 0).then_some(usage).ok_or("Scegli il tasto.");
        Ok(match self.kind.as_str() {
            "default" => json!({ "kind": "default" }),
            "disabled" => json!({ "kind": "disabled" }),
            "keyboard" => {
                if self.usage == 0 && self.modifiers == 0 {
                    return Err("Scegli un tasto o un modificatore.");
                }
                json!({ "kind": "keyboard", "usage": self.usage, "modifiers": self.modifiers })
            }
            "consumer" if self.consumer != 0 => {
                json!({ "kind": "consumer", "usage": self.consumer })
            }
            "system" if self.system != 0 => json!({ "kind": "system", "usage": self.system }),
            "mouse" => json!({ "kind": "mouse", "action": self.mouse }),
            "macro" => json!({
                "kind": "macro", "index": self.macro_index,
                "mode": self.macro_mode, "repeat": self.repeat.max(1),
            }),
            "layer" => {
                json!({ "kind": "layer", "layer": self.layer, "mode": self.layer_mode })
            }
            "tap-hold" => json!({
                "kind": "tap-hold", "tap": key(self.tap)?, "hold": key(self.hold)?, "ms": self.ms,
            }),
            "key-toggle" => json!({ "kind": "key-toggle", "usage": key(self.usage)? }),
            "dynamic" => {
                let keys: Vec<Value> = self
                    .dks
                    .iter()
                    .filter(|(usage, _)| *usage != 0)
                    .map(|(usage, stages)| json!({ "usage": usage, "stages": stages }))
                    .collect();
                if keys.is_empty() {
                    return Err("Aggiungi almeno un tasto DKS.");
                }
                let depths: Vec<f64> = self.depths.iter().map(|d| round2(*d)).collect();
                json!({ "kind": "dynamic", "depths": depths, "keys": keys })
            }
            "special" if !self.special_label.is_empty() || self.special != 0 => {
                json!({ "kind": "special", "code": self.special, "label": self.special_label })
            }
            _ => return Err("Scegli che cosa deve fare il tasto."),
        })
    }

    /// Disegna l'editor; ritorna l'azione quando l'utente preme `button`.
    pub fn show(&mut self, ui: &mut Ui, offer: &Offer, button: &str) -> Option<Value> {
        let snapshot = offer.snapshot;
        ui.horizontal_wrapped(|ui| {
            for (id, label) in KINDS {
                if offer.kinds.iter().any(|k| k == id) && chip(ui, label, self.kind == id) {
                    self.kind = id.into();
                    self.field = 0;
                    self.capturing = false;
                }
            }
        });
        if !offer.kinds.contains(&self.kind) {
            let _ = text::hint(ui, "Scegli il tipo di azione.");
            return None;
        }
        ui.add_space(tokens::SPACE_2);
        match self.kind.as_str() {
            "default" => {
                let _ = text::hint(ui, "La funzione di fabbrica del tasto.");
            }
            "disabled" => {
                let _ = text::hint(ui, "Il tasto non invia nulla.");
            }
            "keyboard" => {
                ui.horizontal_wrapped(|ui| {
                    for (bit, name) in MODIFIERS.iter().enumerate() {
                        if chip(ui, name, self.modifiers & (1 << bit) != 0) {
                            self.modifiers ^= 1 << bit;
                        }
                    }
                    if chip(ui, "Nessun tasto", self.usage == 0) {
                        self.usage = 0;
                    }
                });
                ui.add_space(tokens::SPACE_1);
                self.capture(ui);
                if let Some(usage) = key_grid(ui, snapshot, &mut self.search, self.usage) {
                    self.usage = usage;
                }
            }
            "key-toggle" => {
                let _ = text::hint(ui, "Un tocco preme il tasto, il successivo lo rilascia.");
                self.capture(ui);
                if let Some(usage) = key_grid(ui, snapshot, &mut self.search, self.usage) {
                    self.usage = usage;
                }
            }
            "consumer" => catalog_chips(ui, snapshot, "consumer", &mut self.consumer),
            "system" => catalog_chips(ui, snapshot, "system", &mut self.system),
            "mouse" => {
                ui.horizontal_wrapped(|ui| {
                    for (id, label) in MOUSE_ACTIONS {
                        if chip(ui, label, self.mouse == id) {
                            self.mouse = id.into();
                        }
                    }
                });
            }
            "macro" => self.macro_fields(ui, snapshot),
            "layer" => {
                ui.horizontal_wrapped(|ui| {
                    for (index, layer) in snapshot.layers.iter().enumerate() {
                        let label = snapshot.layer_label(layer);
                        if chip(ui, &label, self.layer == index as u64) {
                            self.layer = index as u64;
                        }
                    }
                });
                ui.add_space(tokens::SPACE_1);
                ui.horizontal_wrapped(|ui| {
                    for (id, label) in [("momentary", "Finché premuto"), ("toggle", "Alterna")] {
                        if chip(ui, label, self.layer_mode == id) {
                            self.layer_mode = id.into();
                        }
                    }
                });
            }
            "tap-hold" => {
                ui.horizontal_wrapped(|ui| {
                    let tap = format!("Tocco: {}", key_text(snapshot, self.tap));
                    let hold = format!("Tenuto: {}", key_text(snapshot, self.hold));
                    for (index, label) in [tap, hold].iter().enumerate() {
                        if chip(ui, label, self.field == index) {
                            self.field = index;
                        }
                    }
                    ui.label("dopo");
                    ui.add(egui::DragValue::new(&mut self.ms).range(50..=2500).suffix(" ms"));
                });
                self.capture(ui);
                let current = if self.field == 0 { self.tap } else { self.hold };
                if let Some(usage) = key_grid(ui, snapshot, &mut self.search, current) {
                    self.set_field(usage);
                }
            }
            "dynamic" => self.dynamic_fields(ui, offer),
            "special" => {
                ui.horizontal_wrapped(|ui| {
                    for special in offer.specials {
                        if chip(ui, &special.label, self.special == special.code
                            && self.special_label == special.label)
                        {
                            self.special = special.code;
                            self.special_label = special.label.clone();
                        }
                    }
                });
            }
            _ => {}
        }
        ui.add_space(tokens::SPACE_3);
        let value = self.to_value();
        let mut chosen = None;
        ui.horizontal_wrapped(|ui| {
            let add = Button::primary(button).enabled(value.is_ok());
            if ui.add(add).clicked() {
                chosen = value.clone().ok();
            }
            match &value {
                Ok(action) => {
                    let _ = text::label(ui, &snapshot.action_label(action));
                }
                Err(missing) => {
                    let _ = text::hint(ui, missing);
                }
            }
        });
        chosen
    }

    fn set_field(&mut self, usage: u16) {
        match self.kind.as_str() {
            "tap-hold" if self.field == 0 => self.tap = usage,
            "tap-hold" => self.hold = usage,
            "dynamic" => {
                if let Some(key) = self.dks.get_mut(self.field) {
                    key.0 = usage;
                }
            }
            _ => self.usage = usage,
        }
    }

    /// Scelta del tasto premendolo sulla tastiera del computer.
    fn capture(&mut self, ui: &mut Ui) {
        if let Some((usage, modifiers)) = capture_button(ui, &mut self.capturing) {
            self.set_field(usage);
            if self.kind == "keyboard" {
                self.modifiers = modifiers;
            }
        }
    }

    fn macro_fields(&mut self, ui: &mut Ui, snapshot: &KbSnapshot) {
        let count = snapshot
            .macro_limits
            .as_ref()
            .map(|l| l.slots)
            .filter(|n| *n > 0)
            .unwrap_or_else(|| snapshot.macros.as_ref().map_or(0, Vec::len));
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("kb_action_macro")
                .selected_text(format!("Macro {}", self.macro_index + 1))
                .show_ui(ui, |ui| {
                    for index in 0..count as u64 {
                        let written = snapshot.macros.iter().flatten().any(|m| {
                            m.index as u64 == index && !m.events.is_empty()
                        });
                        let note = if written { "" } else { " (vuota)" };
                        let label = format!("Macro {}{note}", index + 1);
                        ui.selectable_value(&mut self.macro_index, index, label);
                    }
                });
            for (id, label) in MACRO_MODES {
                if chip(ui, label, self.macro_mode == id) {
                    self.macro_mode = id.into();
                }
            }
            if self.macro_mode == "repeat" {
                ui.add(egui::DragValue::new(&mut self.repeat).range(1..=65535).suffix(" volte"));
            }
        });
    }

    fn dynamic_fields(&mut self, ui: &mut Ui, offer: &Offer) {
        let max = if offer.max_mm > 0.0 { offer.max_mm } else { 4.0 };
        let _ = text::hint(
            ui,
            "Fino a quattro tasti inviati a quattro profondità della stessa pressione.",
        );
        ui.horizontal_wrapped(|ui| {
            for (depth, label) in self.depths.iter_mut().zip(DEPTHS) {
                ui.label(label);
                ui.add(
                    egui::DragValue::new(depth)
                        .range(0.1..=max)
                        .speed(0.02)
                        .fixed_decimals(2)
                        .suffix(" mm"),
                );
            }
        });
        let mut remove = None;
        for (row, (usage, stages)) in self.dks.iter_mut().enumerate() {
            ui.horizontal_wrapped(|ui| {
                let label = format!("Tasto {}: {}", row + 1, key_text(offer.snapshot, *usage));
                if chip(ui, &label, self.field == row) {
                    self.field = row;
                }
                for (i, stage) in stages.iter_mut().enumerate() {
                    let shown = STAGES.iter().find(|s| s.0 == stage).map_or("—", |s| s.1);
                    egui::ComboBox::from_id_salt(("kb_dks", row, i))
                        .width(64.0)
                        .selected_text(shown)
                        .show_ui(ui, |ui| {
                            for (id, name) in STAGES {
                                ui.selectable_value(stage, id.to_string(), name);
                            }
                        });
                }
                if chip(ui, "Togli", false) {
                    remove = Some(row);
                }
            });
        }
        if let Some(row) = remove {
            self.dks.remove(row);
            self.field = 0;
        }
        if self.dks.len() < 4 && chip(ui, "Aggiungi tasto DKS", false) {
            self.field = self.dks.len();
            let none = || "none".to_string();
            self.dks.push((0, ["tap".into(), none(), none(), none()]));
        }
        if self.field < self.dks.len() {
            self.capture(ui);
            let current = self.dks[self.field].0;
            if let Some(usage) = key_grid(ui, offer.snapshot, &mut self.search, current) {
                self.set_field(usage);
            }
        }
    }
}

fn round2(n: f64) -> f64 {
    (n * 100.0).round() / 100.0
}

fn key_text(snapshot: &KbSnapshot, usage: u16) -> String {
    if usage == 0 {
        "—".into()
    } else {
        snapshot.key_name(usage)
    }
}

/// Tasti assegnabili: (nome, codice HID, parole di ricerca).
pub fn keyboard_keys(snapshot: &KbSnapshot) -> Vec<(String, u16, String)> {
    let mut keys: Vec<(String, u16, String)> = snapshot
        .catalog_of("keyboard")
        .filter(|e| e.action.get("modifiers").and_then(Value::as_u64).unwrap_or(0) == 0)
        .filter_map(|e| {
            let usage = e.action.get("usage").and_then(Value::as_u64)? as u16;
            let search = format!("{} {}", e.name, e.aliases.join(" ")).to_lowercase();
            (usage != 0).then(|| (e.name.clone(), usage, search))
        })
        .collect();
    // Senza catalogo restano i tasti presenti sulla tastiera.
    if keys.is_empty() {
        for key in snapshot.layout.iter().flat_map(|l| &l.keys) {
            if key.usage != 0 && !keys.iter().any(|k| k.1 == key.usage) {
                keys.push((key.label.clone(), key.usage, key.label.to_lowercase()));
            }
        }
    }
    keys
}

/// Elenco dei tasti con ricerca.
pub fn key_grid(ui: &mut Ui, snapshot: &KbSnapshot, search: &mut String, current: u16) -> Option<u16> {
    let width = ui.available_width().min(320.0);
    let _ = input::text_input(ui, search, "Cerca tasto (per esempio A, F5, enter)", width);
    ui.add_space(tokens::SPACE_1);
    let query = search.trim().to_lowercase();
    let mut chosen = None;
    egui::ScrollArea::vertical()
        .id_salt("kb_key_grid")
        .max_height(132.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (name, usage, words) in keyboard_keys(snapshot) {
                    if (query.is_empty() || words.contains(&query))
                        && chip(ui, &name, usage == current)
                    {
                        chosen = Some(usage);
                    }
                }
            });
        });
    chosen
}

fn catalog_chips(ui: &mut Ui, snapshot: &KbSnapshot, kind: &str, current: &mut u64) {
    egui::ScrollArea::vertical()
        .id_salt(("kb_catalog", kind.to_string()))
        .max_height(160.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for entry in snapshot.catalog_of(kind) {
                    let usage = entry.action.get("usage").and_then(Value::as_u64).unwrap_or(0);
                    if chip(ui, &entry.name, *current == usage) {
                        *current = usage;
                    }
                }
            });
        });
}

/// Pulsante "premi un tasto"; ritorna (codice HID, modificatori) quando arriva.
pub fn capture_button(ui: &mut Ui, capturing: &mut bool) -> Option<(u16, u8)> {
    let label = if *capturing {
        "Premi il tasto… (clic per annullare)"
    } else {
        "Rileva premendo"
    };
    if ui.add(Button::secondary(label).size(Size::Small)).clicked() {
        *capturing = !*capturing;
    }
    ui.add_space(tokens::SPACE_1);
    if !*capturing {
        return None;
    }
    let found = ui.input_mut(|input| {
        let mut found = None;
        input.events.retain(|event| {
            let pressed = captured(event);
            found = found.or(pressed);
            pressed.is_none()
        });
        found
    });
    if found.is_some() {
        *capturing = false;
    }
    found
}

/// Codice HID e modificatori (Ctrl, Shift, Alt) di un evento di egui.
pub fn captured(event: &egui::Event) -> Option<(u16, u8)> {
    match event {
        egui::Event::Key {
            key,
            physical_key,
            pressed: true,
            repeat: false,
            modifiers,
        } => {
            let bits = u8::from(modifiers.ctrl)
                | u8::from(modifiers.shift) << 1
                | u8::from(modifiers.alt) << 2;
            Some((hid_usage(physical_key.unwrap_or(*key))?, bits))
        }
        // egui trasforma Ctrl+C/X/V in eventi degli appunti.
        egui::Event::Copy => Some((6, 1)),
        egui::Event::Cut => Some((27, 1)),
        egui::Event::Paste(_) => Some((25, 1)),
        _ => None,
    }
}

fn hid_usage(key: Key) -> Option<u16> {
    use Key::*;
    const LETTERS: [Key; 26] = [
        A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
    ];
    const DIGITS: [Key; 10] = [Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8, Num9, Num0];
    const F1_12: [Key; 12] = [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12];
    const F13_24: [Key; 12] = [F13, F14, F15, F16, F17, F18, F19, F20, F21, F22, F23, F24];
    for (first, table) in [
        (4, &LETTERS[..]),
        (30, &DIGITS[..]),
        (58, &F1_12[..]),
        (104, &F13_24[..]),
    ] {
        if let Some(i) = table.iter().position(|k| *k == key) {
            return Some(first + i as u16);
        }
    }
    Some(match key {
        Enter => 40,
        Escape => 41,
        Backspace => 42,
        Tab => 43,
        Space => 44,
        Minus => 45,
        Equals | Plus => 46,
        OpenBracket => 47,
        CloseBracket => 48,
        Backslash | Pipe => 49,
        Semicolon | Colon => 51,
        Quote => 52,
        Backtick => 53,
        Comma => 54,
        Period => 55,
        Slash | Questionmark => 56,
        Insert => 73,
        Home => 74,
        PageUp => 75,
        Delete => 76,
        End => 77,
        PageDown => 78,
        ArrowRight => 79,
        ArrowLeft => 80,
        ArrowDown => 81,
        ArrowUp => 82,
        _ => return None,
    })
}
