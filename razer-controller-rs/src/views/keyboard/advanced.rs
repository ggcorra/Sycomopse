//! Pagina "Avanzate tasti": SOCD, DKS, mod-tap, toggle e voci Vial.

use super::action::{keyboard_keys, ActionForm, Offer};
use super::keys::legend;
use super::{chip, KbPage, KbUi};
use crate::keyboard::{KbAdvAction, KbSnapshot, KbSocd, KbVial, MODIFIERS};
use crate::ui::theme::{tokens, Theme};
use crate::ui::widgets::{button::Button, text};
use crate::views::common::{section, status};
use eframe::egui::{self, Ui};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// Nomi delle tre famiglie di voci Vial in `setAdvancedKeys`.
const TAP_DANCE: &str = "tapDance";
const COMBOS: &str = "combos";
const OVERRIDES: &str = "keyOverrides";

const SOCD_MODES: [(&str, &str); 5] = [
    ("last-input", "Vince l'ultimo premuto"),
    ("neutral", "Si annullano"),
    ("key-a", "Vince il primo"),
    ("key-b", "Vince il secondo"),
    ("off", "Disattivata"),
];

/// Bit delle opzioni di un key override Vial.
const OVERRIDE_OPTIONS: [(u64, &str); 7] = [
    (128, "Attivo"),
    (1, "Scatta premendo il tasto"),
    (2, "Scatta premendo il modificatore richiesto"),
    (4, "Scatta rilasciando un modificatore escluso"),
    (8, "Basta un solo modificatore"),
    (16, "Non ripristinare il tasto originale"),
    (32, "Resta attivo con altri tasti premuti"),
];

#[derive(Default)]
pub struct Adv {
    socd: (u16, u16, String),
    dks_key: u16,
    dks_keys: [u16; 4],
    dks_triggers: [u8; 4],
    dks_mm: [f64; 2],
    mod_tap: (u16, u16, u16, u32),
    toggle: (u16, u16, u32),
    /// Voci Vial modificate: (famiglia, indice) → voce intera.
    pub vial: BTreeMap<(&'static str, usize), Value>,
    open: Option<(&'static str, usize)>,
    /// Campo azione in modifica (puntatore JSON dentro la voce).
    field: String,
    form: ActionForm,
}

impl Adv {
    #[cfg(test)]
    pub fn open_first_tap_dance(&mut self) {
        self.open = Some((TAP_DANCE, 0));
        self.field = "/onTap".into();
        self.form.kind = "keyboard".into();
    }
}

fn family<'a>(vial: &'a KbVial, name: &str) -> &'a [Value] {
    match name {
        TAP_DANCE => &vial.tap_dance,
        COMBOS => &vial.combos,
        _ => &vial.key_overrides,
    }
}

impl KbUi {
    pub fn vial_entry(&self, name: &'static str, index: usize) -> Option<Value> {
        if let Some(draft) = self.adv.vial.get(&(name, index)) {
            return Some(draft.clone());
        }
        let vial = self.snapshot.advanced_keys.as_ref()?.vial.as_ref()?;
        family(vial, name).get(index).cloned()
    }

    pub fn set_vial_entry(&mut self, name: &'static str, index: usize, entry: Value) {
        self.adv.vial.remove(&(name, index));
        if self.vial_entry(name, index).as_ref() != Some(&entry) {
            self.adv.vial.insert((name, index), entry);
        }
    }

    pub fn vial_payload(&self) -> Value {
        let mut out: Map<String, Value> = Map::new();
        for ((name, _), entry) in &self.adv.vial {
            let list = out.entry(*name).or_insert_with(|| json!([]));
            if let Some(list) = list.as_array_mut() {
                list.push(entry.clone());
            }
        }
        out.into()
    }

    pub(super) fn apply_vial(&mut self) {
        if !self.adv.vial.is_empty() {
            let payload = self.vial_payload();
            self.send("setAdvancedKeys", payload);
        }
    }

    pub(super) fn vial_written(&mut self, request: &Value) {
        self.adv.vial.retain(|(name, index), _| {
            !request
                .get(name)
                .and_then(Value::as_array)
                .is_some_and(|l| l.iter().any(|e| e["index"].as_u64() == Some(*index as u64)))
        });
    }
}

pub fn page(kb: &mut KbUi, ui: &mut Ui, _theme: &Theme) {
    let Some(advanced) = kb.snapshot.advanced_keys.clone() else {
        let _ = text::hint(ui, "I tasti avanzati non sono leggibili.");
        return;
    };
    if let Some(socd) = &advanced.socd {
        socd_section(kb, ui, socd);
    }
    let via_keymap: Vec<(&str, &str)> = [
        (&advanced.dks, "DKS (tasto dinamico)", "dynamic"),
        (&advanced.mod_tap, "Tap / Hold", "tap-hold"),
        (&advanced.toggle, "Tasto on/off", "key-toggle"),
    ]
    .into_iter()
    .filter(|(a, _, _)| a.as_ref().is_some_and(|a| a.via == "keymap"))
    .map(|(_, label, kind)| (label, kind))
    .collect();
    if !via_keymap.is_empty() {
        ui.add_space(tokens::SECTION_GAP);
        section(ui, "Si assegnano ai singoli tasti");
        let _ = text::hint(
            ui,
            "Su questa tastiera sono funzioni dei tasti: scegli il tasto nella pagina Tasti.",
        );
        ui.horizontal_wrapped(|ui| {
            for (label, kind) in via_keymap {
                if ui.add(Button::secondary(label)).clicked() {
                    kb.page = KbPage::Tasti;
                    kb.keys.form = ActionForm::from_value(&json!({ "kind": kind }));
                    // Il livello deve offrire questa azione.
                    let offers = |l: &&String| kb.snapshot.kinds(l).iter().any(|k| k == kind);
                    if !offers(&&kb.keys.layer) {
                        if let Some(layer) = kb.snapshot.layers.iter().find(offers) {
                            kb.keys.layer = layer.clone();
                        }
                    }
                }
            }
        });
    }
    let command = |a: &Option<KbAdvAction>| a.as_ref().filter(|a| a.via == "command").cloned();
    if let Some(dks) = command(&advanced.dks) {
        dks_section(kb, ui, &dks);
    }
    if let Some(mod_tap) = command(&advanced.mod_tap) {
        mod_tap_section(kb, ui, &mod_tap);
    }
    if let Some(toggle) = command(&advanced.toggle) {
        toggle_section(kb, ui, &toggle);
    }
    if let Some(vial) = &advanced.vial {
        vial_sections(kb, ui, vial);
    }
}

/// Scelta di un tasto. `own`: solo quelli che la tastiera ha.
fn key_select(ui: &mut Ui, snapshot: &KbSnapshot, id: impl std::hash::Hash, usage: &mut u16, own: bool) {
    let name = if *usage == 0 {
        "Scegli".to_string()
    } else {
        snapshot.key_name(*usage)
    };
    egui::ComboBox::from_id_salt(id)
        .width(96.0)
        .height(280.0)
        .selected_text(name)
        .show_ui(ui, |ui| {
            if own {
                for key in snapshot.layout.iter().flat_map(|l| &l.keys) {
                    if key.usage != 0 {
                        ui.selectable_value(usage, key.usage, legend(snapshot, key));
                    }
                }
            } else {
                ui.selectable_value(usage, 0, "Nessuno");
                for (name, key, _) in keyboard_keys(snapshot) {
                    ui.selectable_value(usage, key, name);
                }
            }
        });
}

fn mode_name(id: &str) -> &str {
    SOCD_MODES.iter().find(|m| m.0 == id).map_or(id, |m| m.1)
}

fn socd_section(kb: &mut KbUi, ui: &mut Ui, socd: &KbSocd) {
    section(ui, "SOCD: due tasti opposti premuti insieme");
    if let Some(error) = &socd.error {
        status(ui, error, false);
    }
    if !socd.readable {
        let _ = text::hint(
            ui,
            "La tastiera non rilegge le coppie impostate: qui non compaiono.",
        );
    }
    let mut send = None;
    ui.add_enabled_ui(socd.writable, |ui| {
        for (row, pair) in socd.pairs.iter().flatten().enumerate() {
            ui.horizontal_wrapped(|ui| {
                let _ = text::label(
                    ui,
                    &format!(
                        "{} + {}",
                        kb.snapshot.key_name(pair.a),
                        kb.snapshot.key_name(pair.b)
                    ),
                );
                egui::ComboBox::from_id_salt(("kb_socd_pair", row))
                    .width(180.0)
                    .selected_text(mode_name(&pair.mode))
                    .show_ui(ui, |ui| {
                        for mode in &socd.modes {
                            let active = *mode == pair.mode;
                            if ui.selectable_label(active, mode_name(mode)).clicked() && !active {
                                send = Some((pair.a, pair.b, mode.clone()));
                            }
                        }
                    });
                if socd.modes.iter().any(|m| m == "off") && chip(ui, "Rimuovi", false) {
                    send = Some((pair.a, pair.b, "off".into()));
                }
            });
        }
        if socd.readable && socd.pairs.as_ref().is_some_and(Vec::is_empty) {
            let _ = text::hint(ui, "Nessuna coppia impostata.");
        }
        let (a, b, mode) = &mut kb.adv.socd;
        if mode.is_empty() {
            *mode = "last-input".into();
        }
        ui.horizontal_wrapped(|ui| {
            key_select(ui, &kb.snapshot, "kb_socd_a", a, true);
            ui.label("+");
            key_select(ui, &kb.snapshot, "kb_socd_b", b, true);
            egui::ComboBox::from_id_salt("kb_socd_mode")
                .width(180.0)
                .selected_text(mode_name(mode))
                .show_ui(ui, |ui| {
                    for m in socd.modes.iter().filter(|m| *m != "off") {
                        ui.selectable_value(mode, m.clone(), mode_name(m));
                    }
                });
            let ready = *a != 0 && *b != 0 && a != b;
            if ui.add(Button::primary("Aggiungi coppia").enabled(ready)).clicked() {
                send = Some((*a, *b, mode.clone()));
            }
        });
    });
    if let Some((a, b, mode)) = send {
        kb.send(
            "setAdvancedKeys",
            json!({ "socd": [{ "keyA": a, "keyB": b, "mode": mode }] }),
        );
    }
}

/// Intestazione comune delle funzioni scritte con un comando.
fn command_header(ui: &mut Ui, title: &str) {
    ui.add_space(tokens::SECTION_GAP);
    section(ui, title);
    let _ = text::hint(ui, "La tastiera non rilegge questa funzione dopo la scrittura.");
}

fn dks_section(kb: &mut KbUi, ui: &mut Ui, dks: &KbAdvAction) {
    command_header(ui, "DKS (tasto dinamico)");
    let max = dks.max_mm.filter(|m| *m > 0.0).unwrap_or(4.0);
    let mut send = None;
    ui.add_enabled_ui(dks.writable, |ui| {
        let adv = &mut kb.adv;
        let snapshot = &kb.snapshot;
        ui.horizontal_wrapped(|ui| {
            ui.label("Tasto");
            key_select(ui, snapshot, "kb_dks_key", &mut adv.dks_key, true);
            for (i, (mm, label)) in adv.dks_mm.iter_mut().zip(["1ª profondità", "2ª profondità"]).enumerate() {
                if *mm <= 0.0 {
                    *mm = [1.0, 2.5][i];
                }
                ui.label(label);
                ui.add(egui::DragValue::new(mm).range(0.1..=max).speed(0.02).suffix(" mm"));
            }
        });
        for i in 0..4 {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Uscita {}", i + 1));
                key_select(ui, snapshot, ("kb_dks_out", i), &mut adv.dks_keys[i], false);
                ui.label("byte di attivazione");
                ui.add(egui::DragValue::new(&mut adv.dks_triggers[i]));
            });
        }
        let _ = text::hint(
            ui,
            "Il byte di attivazione è quello del firmware SparkLink e si invia così com'è.",
        );
        let ready = adv.dks_key != 0;
        if ui.add(Button::primary("Invia DKS").enabled(ready)).clicked() {
            send = Some(json!({ "dks": [{
                "key": adv.dks_key, "keys": adv.dks_keys, "triggers": adv.dks_triggers,
                "act1Mm": adv.dks_mm[0], "act2Mm": adv.dks_mm[1],
            }] }));
        }
    });
    if let Some(value) = send {
        kb.send("setAdvancedKeys", value);
    }
}

fn mod_tap_section(kb: &mut KbUi, ui: &mut Ui, mod_tap: &KbAdvAction) {
    command_header(ui, "Tap / Hold (mod-tap)");
    let mut send = None;
    ui.add_enabled_ui(mod_tap.writable, |ui| {
        let (key, tap, hold, ms) = &mut kb.adv.mod_tap;
        *ms = if *ms == 0 { 200 } else { *ms };
        ui.horizontal_wrapped(|ui| {
            ui.label("Tasto");
            key_select(ui, &kb.snapshot, "kb_mt_key", key, true);
            ui.label("Tocco");
            key_select(ui, &kb.snapshot, "kb_mt_tap", tap, false);
            ui.label("Tenuto");
            key_select(ui, &kb.snapshot, "kb_mt_hold", hold, false);
            ui.add(egui::DragValue::new(ms).range(50..=2500).suffix(" ms"));
        });
        let ready = *key != 0 && *tap != 0 && *hold != 0;
        if ui.add(Button::primary("Invia Tap / Hold").enabled(ready)).clicked() {
            send = Some(json!({ "modTap": [
                { "key": key, "tap": tap, "hold": hold, "ms": ms }
            ] }));
        }
    });
    if let Some(value) = send {
        kb.send("setAdvancedKeys", value);
    }
}

fn toggle_section(kb: &mut KbUi, ui: &mut Ui, toggle: &KbAdvAction) {
    command_header(ui, "Tasto on/off (toggle)");
    let mut send = None;
    ui.add_enabled_ui(toggle.writable, |ui| {
        let (key, usage, ms) = &mut kb.adv.toggle;
        *ms = if *ms == 0 { 200 } else { *ms };
        ui.horizontal_wrapped(|ui| {
            ui.label("Tasto");
            key_select(ui, &kb.snapshot, "kb_tg_key", key, true);
            ui.label("alterna");
            key_select(ui, &kb.snapshot, "kb_tg_usage", usage, false);
            ui.add(egui::DragValue::new(ms).range(50..=2500).suffix(" ms"));
        });
        let ready = *key != 0 && *usage != 0;
        if ui.add(Button::primary("Invia toggle").enabled(ready)).clicked() {
            send = Some(json!({ "toggle": [{ "key": key, "usage": usage, "ms": ms }] }));
        }
    });
    if let Some(value) = send {
        kb.send("setAdvancedKeys", value);
    }
}

fn vial_sections(kb: &mut KbUi, ui: &mut Ui, vial: &KbVial) {
    if let Some(error) = &vial.error {
        status(ui, error, false);
    }
    let families = [
        (TAP_DANCE, "Tap dance", vial.counts.tap_dance),
        (COMBOS, "Combo", vial.counts.combos),
        (OVERRIDES, "Key override", vial.counts.key_overrides),
    ];
    for (name, title, count) in families {
        if count == 0 {
            continue;
        }
        ui.add_space(tokens::SECTION_GAP);
        section(ui, title);
        ui.horizontal_wrapped(|ui| {
            for index in 0..family(vial, name).len() {
                let mut label = format!("{title} {}", index + 1);
                if kb.adv.vial.contains_key(&(name, index)) {
                    label.push_str("  •");
                }
                let open = kb.adv.open == Some((name, index));
                if chip(ui, &label, open) {
                    kb.adv.open = (!open).then_some((name, index));
                    kb.adv.field.clear();
                }
            }
        });
        if let Some((open, index)) = kb.adv.open {
            if open == name {
                ui.add_enabled_ui(vial.writable, |ui| vial_entry(kb, ui, name, index));
            }
        }
    }
}

fn vial_entry(kb: &mut KbUi, ui: &mut Ui, name: &'static str, index: usize) {
    let Some(mut entry) = kb.vial_entry(name, index) else {
        return;
    };
    let fields: &[(&str, &str)] = match name {
        TAP_DANCE => &[
            ("/onTap", "Tocco"),
            ("/onHold", "Tenuto"),
            ("/onDoubleTap", "Doppio tocco"),
            ("/onTapHold", "Tocco e tenuto"),
        ],
        COMBOS => &[
            ("/input/0", "Tasto 1"),
            ("/input/1", "Tasto 2"),
            ("/input/2", "Tasto 3"),
            ("/input/3", "Tasto 4"),
            ("/output", "Risultato"),
        ],
        _ => &[("/trigger", "Quando premi"), ("/replacement", "Invia invece")],
    };
    ui.horizontal_wrapped(|ui| {
        for (path, label) in fields {
            let action = entry.pointer(path).cloned().unwrap_or(Value::Null);
            let text = format!("{label}: {}", kb.snapshot.action_label(&action));
            if chip(ui, &text, kb.adv.field == *path) {
                kb.adv.field = path.to_string();
                kb.adv.form = ActionForm::from_value(&action);
            }
        }
    });
    let number = |entry: &Value, field: &str| entry.get(field).and_then(Value::as_u64).unwrap_or(0);
    if name == TAP_DANCE {
        ui.horizontal(|ui| {
            ui.label("Tempo di tocco");
            let mut ms = number(&entry, "tappingTerm");
            if ui.add(egui::DragValue::new(&mut ms).range(0..=10000).suffix(" ms")).changed() {
                entry["tappingTerm"] = json!(ms);
            }
        });
    }
    if name == OVERRIDES {
        let layers = kb.snapshot.layers.len().min(16);
        bit_row(ui, &mut entry, "layers", "Livelli", (0..layers).map(|i| {
            (1u64 << i, kb.snapshot.layer_label(&kb.snapshot.layers[i]))
        }));
        let mods = || MODIFIERS.iter().enumerate().map(|(i, n)| (1u64 << i, n.to_string()));
        bit_row(ui, &mut entry, "triggerMods", "Modificatori richiesti", mods());
        bit_row(ui, &mut entry, "negativeModMask", "Modificatori esclusi", mods());
        bit_row(ui, &mut entry, "suppressedMods", "Modificatori nascosti", mods());
        let options = OVERRIDE_OPTIONS.iter().map(|(b, n)| (*b, n.to_string()));
        bit_row(ui, &mut entry, "options", "Opzioni", options);
    }
    if fields.iter().any(|(path, _)| *path == kb.adv.field) {
        ui.add_space(tokens::SPACE_2);
        let layer = kb.snapshot.layers.first().cloned().unwrap_or_default();
        let mut form = std::mem::take(&mut kb.adv.form);
        let offer = Offer {
            kinds: kb.snapshot.kinds(&layer),
            specials: kb.snapshot.specials(&layer),
            snapshot: &kb.snapshot,
            max_mm: 0.0,
        };
        let chosen = form.show(ui, &offer, "Usa nella voce");
        kb.adv.form = form;
        if let (Some(action), Some(target)) = (chosen, entry.pointer_mut(&kb.adv.field)) {
            *target = action;
        }
    } else {
        let _ = text::hint(ui, "Clicca un campo per scegliere il tasto.");
    }
    kb.set_vial_entry(name, index, entry);
}

fn bit_row(
    ui: &mut Ui,
    entry: &mut Value,
    field: &str,
    label: &str,
    bits: impl Iterator<Item = (u64, String)>,
) {
    let mut value = entry.get(field).and_then(Value::as_u64).unwrap_or(0);
    ui.horizontal_wrapped(|ui| {
        let _ = text::caption(ui, label);
        for (bit, name) in bits {
            if chip(ui, &name, value & bit != 0) {
                value ^= bit;
                entry[field] = json!(value);
            }
        }
    });
}
