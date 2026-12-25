//! Pagina "Tasti": ogni livello, ogni tasto, ogni tipo di azione.

use super::action::{ActionForm, Offer};
use super::{board, chip, KbUi};
use crate::keyboard::{KbPhysicalKey, KbSnapshot};
use crate::ui::theme::Theme;
use crate::ui::tokens;
use crate::ui::widgets::{
    badge::{self, Tone},
    button::{Button, Size},
    text,
};
use eframe::egui::Ui;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub struct Keys {
    pub layer: String,
    pub selection: BTreeSet<i32>,
    pub multi: bool,
    /// Per livello: slot → azione da scrivere.
    pub drafts: BTreeMap<String, BTreeMap<i32, Value>>,
    pub form: ActionForm,
}

/// Legenda del tasto fisico; alcuni layout la lasciano vuota.
pub fn legend(snapshot: &KbSnapshot, key: &KbPhysicalKey) -> String {
    if !key.label.is_empty() {
        key.label.clone()
    } else if key.usage != 0 {
        snapshot.key_name(key.usage)
    } else {
        String::new()
    }
}

impl KbUi {
    /// L'azione mostrata: la bozza, altrimenti quella della tastiera.
    pub fn key_action(&self, layer: &str, slot: i32) -> Value {
        self.keys
            .drafts
            .get(layer)
            .and_then(|d| d.get(&slot))
            .cloned()
            .unwrap_or_else(|| self.snapshot.device_action(layer, slot))
    }

    /// Mette in bozza un'azione; tornare al valore della tastiera la toglie.
    pub fn set_key(&mut self, layer: &str, slot: i32, action: Value) {
        let drafts = self.keys.drafts.entry(layer.to_string()).or_default();
        if action == self.snapshot.device_action(layer, slot) {
            drafts.remove(&slot);
        } else {
            drafts.insert(slot, action);
        }
        if drafts.is_empty() {
            self.keys.drafts.remove(layer);
        }
    }

    /// `setKeymap` di un livello: la mappa intera con sopra le bozze.
    pub fn keymap_payload(&self, layer: &str) -> Value {
        let mut slots = serde_json::Map::new();
        if let Some(map) = self.snapshot.keymaps.get(layer) {
            slots.extend(map.slots.iter().map(|(k, v)| (k.clone(), v.clone())));
        }
        for (slot, action) in self.keys.drafts.get(layer).into_iter().flatten() {
            slots.insert(slot.to_string(), action.clone());
        }
        json!({ "layer": layer, "slots": slots })
    }

    pub(super) fn apply_keys(&mut self) {
        let layers: Vec<String> = self.keys.drafts.keys().cloned().collect();
        for layer in layers {
            let payload = self.keymap_payload(&layer);
            self.send("setKeymap", payload);
        }
    }

    /// Tasti che dopo `setKeymap` non fanno ciò che si era chiesto: alcuni
    /// driver scartano in silenzio parti di un'azione (per esempio i
    /// modificatori).
    pub fn kept_differently(&self, request: &Value) -> Vec<String> {
        let layer = request["layer"].as_str().unwrap_or_default();
        let Some(drafts) = self.keys.drafts.get(layer) else {
            return Vec::new();
        };
        drafts
            .iter()
            .filter(|(slot, asked)| {
                let got = self.snapshot.device_action(layer, **slot);
                let differs = |(name, value): (&String, &Value)| {
                    got.get(name).is_some_and(|g| g != value)
                };
                let kind = asked["kind"].as_str().unwrap_or_default();
                !matches!(kind, "default" | "raw")
                    && asked.as_object().is_some_and(|a| a.iter().any(differs))
            })
            .map(|(slot, _)| {
                let key = self.snapshot.layout.as_ref().and_then(|l| l.key_for_slot(*slot));
                key.map_or_else(|| slot.to_string(), |k| legend(&self.snapshot, k))
            })
            .collect()
    }

    pub fn assign(&mut self, action: &Value) {
        let layer = self.keys.layer.clone();
        for slot in self.keys.selection.clone() {
            self.set_key(&layer, slot, action.clone());
        }
    }

    fn key_slots(&self) -> Vec<i32> {
        self.snapshot
            .layout
            .iter()
            .flat_map(|l| &l.keys)
            .map(|k| k.slot)
            .filter(|s| *s >= 0)
            .collect()
    }

    fn select_key(&mut self, slot: i32, add: bool) {
        if add {
            if !self.keys.selection.remove(&slot) {
                self.keys.selection.insert(slot);
            }
        } else {
            self.keys.selection = BTreeSet::from([slot]);
        }
        // L'editor parte da ciò che il tasto fa adesso.
        if let Some(slot) = self.keys.selection.iter().next().copied() {
            if self.keys.selection.len() == 1 {
                let action = self.key_action(&self.keys.layer, slot);
                self.keys.form = ActionForm::from_value(&action);
            }
        }
    }
}

/// Messaggio quando la mappa dei tasti non c'è.
fn unavailable(kb: &KbUi, ui: &mut Ui) -> bool {
    let snapshot = &kb.snapshot;
    if snapshot.definition.as_ref().is_some_and(|d| d.needed) {
        let _ = text::label(ui, "Serve la definizione della tastiera");
        let _ = text::hint(
            ui,
            "Le tastiere VIA e Vial non dicono da sole come sono fatte. Caricala nella pagina \
             Impostazioni, sezione «Definizione VIA / Vial».",
        );
        return true;
    }
    if snapshot.layout.is_none() || !snapshot.supports("keymap") {
        let _ = text::label(ui, "Questa tastiera non permette di rimappare i tasti dall'app.");
        if let Some(reason) = snapshot.caps.get("keymap").and_then(|c| c.blocked_reason.as_ref()) {
            let _ = text::hint(ui, &format!("Motivo indicato dal driver: {reason}"));
        }
        return true;
    }
    false
}

pub fn page(kb: &mut KbUi, ui: &mut Ui, theme: &Theme) {
    if unavailable(kb, ui) {
        return;
    }
    let layers = kb.snapshot.layers.clone();
    if layers.len() > 1 {
        ui.horizontal_wrapped(|ui| {
            for layer in &layers {
                let mut label = kb.snapshot.layer_label(layer);
                if let Some(drafts) = kb.keys.drafts.get(layer) {
                    label = format!("{label}  •{}", drafts.len());
                }
                if chip(ui, &label, kb.keys.layer == *layer) && kb.keys.layer != *layer {
                    kb.keys.layer = layer.clone();
                    kb.keys.selection.clear();
                }
            }
        });
        ui.add_space(tokens::SPACE_2);
    }
    let layer = kb.keys.layer.clone();
    let writable = kb.snapshot.can_write_layer(&layer);
    if !writable {
        let _ = badge::status(ui, "Livello in sola lettura", Tone::Warning);
    }
    let Some(layout) = kb.snapshot.layout.as_ref() else {
        return;
    };
    let hit = board::show(ui, theme, layout, |key| {
        if key.slot < 0 {
            return board::Face {
                label: legend(&kb.snapshot, key),
                dim: true,
                tip: "Questo tasto non si può rimappare".into(),
                ..Default::default()
            };
        }
        let action = kb.key_action(&layer, key.slot);
        let kind = action.get("kind").and_then(Value::as_str).unwrap_or("default");
        let physical = legend(&kb.snapshot, key);
        let text = kb.snapshot.action_label(&action);
        let same = kind == "keyboard"
            && action.get("usage").and_then(Value::as_u64) == Some(u64::from(key.usage))
            && action.get("modifiers").and_then(Value::as_u64).unwrap_or(0) == 0;
        let label = if kind == "default" || same {
            physical.clone()
        } else if text.starts_with('▽') {
            "▽".into()
        } else {
            text.clone()
        };
        board::Face {
            label,
            selected: kb.keys.selection.contains(&key.slot),
            draft: kb.keys.drafts.get(&layer).is_some_and(|d| d.contains_key(&key.slot)),
            bright: kind != "default" && !same,
            tip: format!("{physical}: {text}"),
            ..Default::default()
        }
    });
    let clicked = hit.clicked.and_then(|i| layout.keys.get(i)).map(|k| k.slot);
    if let Some(slot) = clicked.filter(|s| *s >= 0) {
        let add = kb.keys.multi || ui.input(|i| i.modifiers.command || i.modifiers.shift);
        kb.select_key(slot, add);
    }

    let resettable = kb.snapshot.kinds(&layer).iter().any(|k| k == "default") && writable;
    ui.add_space(tokens::SPACE_2);
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut kb.keys.multi, "Selezione multipla (anche con Ctrl o Shift)");
        if ui.add(Button::secondary("Tutti").size(Size::Small)).clicked() {
            kb.keys.selection = kb.key_slots().into_iter().collect();
        }
        if ui.add(Button::secondary("Nessuno").size(Size::Small)).clicked() {
            kb.keys.selection.clear();
        }
        if resettable {
            let enabled = !kb.keys.selection.is_empty();
            let selected = Button::secondary("Ripristina selezione").size(Size::Small);
            if ui.add(selected.enabled(enabled)).clicked() {
                kb.assign(&json!({ "kind": "default" }));
                kb.keys.form = ActionForm::from_value(&json!({ "kind": "default" }));
            }
            let whole = Button::secondary("Ripristina livello").size(Size::Small);
            if ui.add(whole).clicked() {
                for slot in kb.key_slots() {
                    kb.set_key(&layer, slot, json!({ "kind": "default" }));
                }
            }
        }
    });
    if !resettable && writable {
        let _ = text::hint(
            ui,
            "Questa tastiera non ha l'azione «predefinito»: per tornare indietro usa il Backup.",
        );
    }
    ui.add_space(tokens::SPACE_3);
    editor(kb, ui, &layer, writable);
}

fn editor(kb: &mut KbUi, ui: &mut Ui, layer: &str, writable: bool) {
    let selected: Vec<i32> = kb.keys.selection.iter().copied().collect();
    let Some(&first) = selected.first() else {
        let _ = text::hint(
            ui,
            "Clicca un tasto per cambiare cosa fa. Il punto arancione indica le modifiche \
             non ancora applicate.",
        );
        return;
    };
    if selected.len() == 1 {
        let key = kb.snapshot.layout.as_ref().and_then(|l| l.key_for_slot(first));
        let name = key.map_or_else(String::new, |k| legend(&kb.snapshot, k));
        let current = kb.key_action(layer, first);
        let _ = text::h2(ui, &format!("Tasto {name}"));
        let _ = text::caption(ui, &format!("Ora: {}", kb.snapshot.action_label(&current)));
        if current.get("kind").and_then(Value::as_str) == Some("raw") {
            let _ = text::hint(
                ui,
                "Funzione che l'app non sa modificare: resta com'è finché non ne scegli un'altra.",
            );
        }
    } else {
        let _ = text::h2(ui, &format!("{} tasti selezionati", selected.len()));
    }
    ui.add_space(tokens::SPACE_2);
    let max_mm = kb
        .snapshot
        .advanced_keys
        .as_ref()
        .and_then(|a| a.dks.as_ref())
        .and_then(|d| d.max_mm)
        .unwrap_or(0.0);
    let mut form = std::mem::take(&mut kb.keys.form);
    let offer = Offer {
        kinds: kb.snapshot.kinds(layer),
        specials: kb.snapshot.specials(layer),
        snapshot: &kb.snapshot,
        max_mm,
    };
    let chosen = ui
        .add_enabled_ui(writable, |ui| form.show(ui, &offer, "Assegna"))
        .inner;
    kb.keys.form = form;
    if let Some(action) = chosen {
        kb.assign(&action);
    }
}
