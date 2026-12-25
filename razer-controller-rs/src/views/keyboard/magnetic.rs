//! Pagina "Magnetici": attuazione e Rapid Trigger tasto per tasto.

use super::keys::legend;
use super::{board, chip, KbUi};
use crate::keyboard::{KbMagKey, KbMagnetic};
use crate::ui::theme::{self, Theme};
use crate::ui::tokens;
use crate::ui::widgets::{
    badge::{self, Tone},
    text,
};
use crate::views::common::section;
use eframe::egui::{self, Ui};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub struct Mag {
    pub selection: BTreeSet<i32>,
    /// Per slot: solo i campi cambiati, con i nomi di `setMagnetic`.
    pub drafts: BTreeMap<i32, Map<String, Value>>,
    pub global: Map<String, Value>,
    /// Tipo di switch per i tasti indicati.
    pub axis: Option<(Vec<i32>, i64)>,
    /// Pressione e rilascio si regolano separatamente.
    pub separate: bool,
}

impl Mag {
    pub fn count(&self) -> usize {
        self.drafts.len() + self.global.len() + usize::from(self.axis.is_some())
    }

    pub fn discard(&mut self) {
        self.drafts.clear();
        self.global.clear();
        self.axis = None;
    }

    /// `setMagnetic` con le sole parti cambiate.
    pub fn payload(&self) -> Value {
        let mut out = Map::new();
        if !self.drafts.is_empty() {
            let slots = self
                .drafts
                .iter()
                .map(|(slot, patch)| (slot.to_string(), Value::Object(patch.clone())))
                .collect::<Map<_, _>>();
            out.insert("slots".into(), slots.into());
        }
        if !self.global.is_empty() {
            out.insert("global".into(), self.global.clone().into());
        }
        if let Some((slots, axis)) = &self.axis {
            out.insert("switchAxis".into(), json!({ "slots": slots, "axis": axis }));
        }
        out.into()
    }
}

/// I valori di un tasto con sopra la bozza.
pub fn effective(device: &KbMagKey, patch: Option<&Map<String, Value>>) -> KbMagKey {
    let mut key = device.clone();
    let Some(patch) = patch else {
        return key;
    };
    let number = |name: &str, old: f64| patch.get(name).and_then(Value::as_f64).unwrap_or(old);
    let flag = |name: &str, old: bool| patch.get(name).and_then(Value::as_bool).unwrap_or(old);
    key.actuation_mm = number("actuationMm", key.actuation_mm);
    key.rt_press_mm = number("rtPressMm", key.rt_press_mm);
    key.rt_release_mm = number("rtReleaseMm", key.rt_release_mm);
    key.rapid_trigger = flag("rapidTrigger", key.rapid_trigger);
    key.continuous = flag("continuous", key.continuous);
    key
}

impl KbUi {
    fn magnetic(&self) -> Option<&KbMagnetic> {
        self.snapshot.magnetic.as_ref()
    }

    pub fn magnetic_key(&self, slot: i32) -> Option<KbMagKey> {
        let device = self.magnetic()?.slots.get(&slot.to_string())?;
        Some(effective(device, self.mag.drafts.get(&slot)))
    }

    /// Cambia un campo sui tasti selezionati che si possono modificare.
    pub fn set_magnetic(&mut self, field: &str, value: Value) {
        let Some(mag) = self.snapshot.magnetic.as_ref() else {
            return;
        };
        for slot in &self.mag.selection {
            let Some(device) = mag.slots.get(&slot.to_string()).filter(|k| !k.locked) else {
                continue;
            };
            let patch = self.mag.drafts.entry(*slot).or_default();
            // Indicare una distanza RT lo accende; spegnerlo le scarta.
            if field == "rtPressMm" || field == "rtReleaseMm" {
                if !effective(device, Some(patch)).rapid_trigger {
                    patch.insert("rapidTrigger".into(), json!(true));
                }
            } else if field == "rapidTrigger" && value == json!(false) {
                for name in ["rtPressMm", "rtReleaseMm", "continuous"] {
                    patch.remove(name);
                }
            }
            let now = effective(device, Some(&Map::from_iter([(field.into(), value.clone())])));
            if now == *device {
                patch.remove(field);
            } else {
                patch.insert(field.into(), value.clone());
            }
            if patch.is_empty() {
                self.mag.drafts.remove(slot);
            }
        }
    }

    pub fn set_magnetic_global(&mut self, field: &str, value: f64, device: Option<f64>) {
        if device == Some(value) {
            self.mag.global.remove(field);
        } else {
            self.mag.global.insert(field.into(), json!(value));
        }
    }

    pub(super) fn apply_magnetic(&mut self) {
        if self.mag.count() > 0 {
            let payload = self.mag.payload();
            self.send("setMagnetic", payload);
        }
    }

    /// Seleziona i tasti magnetici il cui codice HID soddisfa il criterio.
    pub fn select_magnetic(&mut self, wanted: impl Fn(u16) -> bool) {
        let Some(mag) = self.snapshot.magnetic.as_ref() else {
            return;
        };
        self.mag.selection = self
            .snapshot
            .layout
            .iter()
            .flat_map(|l| &l.keys)
            .filter(|k| wanted(k.usage))
            .filter(|k| mag.slots.get(&k.slot.to_string()).is_some_and(|m| !m.locked))
            .map(|k| k.slot)
            .collect();
    }
}

/// Cursore di una distanza; ritorna il nuovo valore.
fn distance(
    ui: &mut Ui,
    label: &str,
    value: f64,
    (min, max, step): (f64, f64, f64),
    percent: bool,
) -> Option<f64> {
    let step = if step > 0.0 { step } else { 0.01 };
    let mut new = value.clamp(min, max.max(min));
    let _ = text::label(ui, label);
    let slider = egui::Slider::new(&mut new, min..=max.max(min))
        .step_by(step)
        .fixed_decimals(if percent { 0 } else { 2 })
        .suffix(if percent { " %" } else { " mm" })
        // I valori letti possono stare fra due passi: non vanno riscritti.
        .clamping(egui::SliderClamping::Edits);
    ui.spacing_mut().slider_width = (ui.available_width() - 100.0).clamp(120.0, 320.0);
    let changed = ui.add(slider).changed();
    ui.add_space(tokens::SPACE_1);
    (changed && (new - value).abs() > step / 4.0).then(|| (new * 100.0).round() / 100.0)
}

pub fn page(kb: &mut KbUi, ui: &mut Ui, theme: &Theme) {
    let Some(mag) = kb.snapshot.magnetic.clone() else {
        let _ = text::hint(ui, "I dati dei tasti magnetici non sono leggibili.");
        return;
    };
    let percent = mag.unit == "percent";
    if !mag.writable {
        let _ = badge::status(ui, "Sola lettura", Tone::Warning);
        if let Some(reason) = &mag.blocked_reason {
            let _ = text::hint(ui, reason);
        }
    }
    if let Some(error) = &mag.error {
        crate::views::common::status(ui, error, false);
    }
    if percent {
        let _ = text::hint(
            ui,
            "La tastiera non dichiara la corsa degli switch: i valori sono in percentuale.",
        );
    }

    if let Some(layout) = kb.snapshot.layout.as_ref() {
        let hit = board::show(ui, theme, layout, |key| {
            let name = legend(&kb.snapshot, key);
            let Some(value) = kb.magnetic_key(key.slot) else {
                return board::Face {
                    label: name,
                    dim: true,
                    tip: "Non è un tasto magnetico".into(),
                    ..Default::default()
                };
            };
            let shown = if percent {
                format!("{:.0}%", value.actuation_mm)
            } else {
                format!("{:.2}", value.actuation_mm)
            };
            let rt = if value.rapid_trigger { " RT" } else { "" };
            let mut tip = format!("{name}: attuazione {shown}");
            if value.rapid_trigger {
                tip += &format!(
                    ", Rapid Trigger {:.2}/{:.2}",
                    value.rt_press_mm, value.rt_release_mm
                );
            }
            if value.locked {
                tip = format!("{name}: ha una funzione che l'app non può modificare");
            }
            board::Face {
                label: shown,
                corner: format!("{name}{rt}"),
                selected: kb.mag.selection.contains(&key.slot),
                draft: kb.mag.drafts.contains_key(&key.slot),
                dim: value.locked,
                bright: true,
                tip,
                ..Default::default()
            }
        });
        // Qui il clic aggiunge o toglie: di solito si regolano più tasti.
        if let Some(key) = hit.clicked.and_then(|i| layout.keys.get(i)) {
            let slot = key.slot;
            let editable = mag.slots.get(&slot.to_string()).is_some_and(|k| !k.locked);
            if editable && !kb.mag.selection.remove(&slot) {
                kb.mag.selection.insert(slot);
            }
        }
    }

    ui.add_space(tokens::SPACE_2);
    ui.horizontal_wrapped(|ui| {
        let _ = text::caption(ui, "Seleziona:");
        if chip(ui, "Tutti", false) {
            kb.select_magnetic(|_| true);
        }
        if chip(ui, "Nessuno", false) {
            kb.mag.selection.clear();
        }
        if chip(ui, "WASD", false) {
            kb.select_magnetic(|u| matches!(u, 26 | 4 | 22 | 7));
        }
        if chip(ui, "Lettere", false) {
            kb.select_magnetic(|u| (4..=29).contains(&u));
        }
        if chip(ui, "Numeri", false) {
            kb.select_magnetic(|u| (30..=39).contains(&u));
        }
        if chip(ui, "Frecce", false) {
            kb.select_magnetic(|u| (79..=82).contains(&u));
        }
        let _ = text::hint(ui, "Clicca i tasti per aggiungerli o toglierli.");
    });
    ui.add_space(tokens::SPACE_3);

    ui.columns(2, |columns| {
        columns[0].add_enabled_ui(mag.writable, |ui| selected_controls(kb, ui, &mag, percent));
        columns[1].add_enabled_ui(mag.writable, |ui| global_controls(kb, ui, theme, &mag));
    });
    if let Some(note) = &mag.note {
        ui.add_space(tokens::SPACE_2);
        let _ = text::hint(ui, &format!("Nota del driver: {note}"));
    }
    if let Some(reason) = kb.snapshot.calibration.as_ref().and_then(|c| c.blocked_reason.as_ref()) {
        let _ = text::hint(ui, &format!("Calibrazione: {reason}"));
    }
}

fn selected_controls(kb: &mut KbUi, ui: &mut Ui, mag: &KbMagnetic, percent: bool) {
    section(ui, "Tasti selezionati");
    let values: Vec<KbMagKey> = kb
        .mag
        .selection
        .iter()
        .filter_map(|slot| kb.magnetic_key(*slot))
        .collect();
    let Some(first) = values.first().cloned() else {
        let _ = text::hint(ui, "Nessun tasto selezionato.");
        return;
    };
    let count = values.len();
    let differ = values.iter().any(|v| *v != first);
    let _ = text::caption(
        ui,
        &if differ {
            format!("{count} tasti con valori diversi: si mostra il primo.")
        } else {
            format!("{count} tasti")
        },
    );
    let travel = &mag.travel;
    let range = (travel.min, travel.max, travel.step);
    let rt_range = (travel.rt_min, travel.rt_max, travel.step);
    if mag.supports.actuation {
        if let Some(v) = distance(ui, "Punto di attuazione", first.actuation_mm, range, percent) {
            kb.set_magnetic("actuationMm", json!(v));
        }
    }
    if !mag.supports.rapid_trigger {
        return;
    }
    let mut rt = first.rapid_trigger;
    if ui.checkbox(&mut rt, "Rapid Trigger").changed() {
        kb.set_magnetic("rapidTrigger", json!(rt));
    }
    if !first.rapid_trigger {
        return;
    }
    let initial = |v: f64| if v > 0.0 { v } else { if percent { 8.0 } else { 0.3 } };
    let separate = kb.mag.separate || first.rt_press_mm != first.rt_release_mm;
    let label = if separate { "Sensibilità in pressione" } else { "Sensibilità" };
    if let Some(v) = distance(ui, label, initial(first.rt_press_mm), rt_range, percent) {
        kb.set_magnetic("rtPressMm", json!(v));
        if !separate {
            kb.set_magnetic("rtReleaseMm", json!(v));
        }
    }
    if mag.supports.separate_release {
        let mut wanted = separate;
        if ui.checkbox(&mut wanted, "Rilascio separato").changed() {
            kb.mag.separate = wanted;
            if !wanted {
                kb.set_magnetic("rtReleaseMm", json!(initial(first.rt_press_mm)));
            }
        }
        if wanted {
            let release = initial(first.rt_release_mm);
            if let Some(v) = distance(ui, "Sensibilità in rilascio", release, rt_range, percent) {
                kb.set_magnetic("rtReleaseMm", json!(v));
            }
        }
    }
    if mag.supports.continuous {
        let mut continuous = first.continuous;
        if ui
            .checkbox(&mut continuous, "Continuo (fino al rilascio completo)")
            .changed()
        {
            kb.set_magnetic("continuous", json!(continuous));
        }
    }
}

fn global_controls(kb: &mut KbUi, ui: &mut Ui, theme: &Theme, mag: &KbMagnetic) {
    let supports = &mag.supports;
    if !(supports.dead_zones || supports.global_actuation || supports.switch_axis) {
        return;
    }
    section(ui, "Tutta la tastiera");
    if let Some(global) = mag.global.as_ref() {
        if let Some(error) = &global.error {
            crate::views::common::status(ui, error, false);
        }
        let zone = (global.dead_zone_min, global.dead_zone_max, 0.01);
        let travel = (mag.travel.min, mag.travel.max, mag.travel.step);
        let rows = [
            ("pressDeadMm", "Zona morta superiore", global.press_dead_mm, zone, supports.dead_zones),
            (
                "releaseDeadMm",
                "Zona morta inferiore",
                global.release_dead_mm,
                zone,
                supports.dead_zones,
            ),
            (
                "actuationMm",
                "Attuazione globale",
                global.actuation_mm,
                travel,
                supports.global_actuation,
            ),
        ];
        ui.add_enabled_ui(global.writable, |ui| {
            for (field, label, device, range, supported) in rows {
                if !supported {
                    continue;
                }
                let value = kb
                    .mag
                    .global
                    .get(field)
                    .and_then(Value::as_f64)
                    .or(device)
                    .unwrap_or(range.0);
                if let Some(v) = distance(ui, label, value, range, false) {
                    kb.set_magnetic_global(field, v, device);
                }
            }
        });
    }
    if supports.switch_axis {
        let _ = text::label(ui, "Tipo di switch");
        let chosen = kb.mag.axis.as_ref().map(|a| a.1);
        let name = mag
            .switch_axes
            .iter()
            .find(|a| Some(a.value) == chosen)
            .map_or("Non letto dalla tastiera", |a| a.label.as_str());
        let mut pick = None;
        egui::ComboBox::from_id_salt("kb_axis")
            .width(ui.available_width().min(300.0))
            .selected_text(egui::RichText::new(name).color(theme.text_primary).font(theme::font_small()))
            .show_ui(ui, |ui| {
                for axis in &mag.switch_axes {
                    if ui.selectable_label(Some(axis.value) == chosen, &axis.label).clicked() {
                        pick = Some(axis.value);
                    }
                }
            });
        if let Some(axis) = pick {
            // Senza selezione vale per tutti i tasti.
            let slots = if kb.mag.selection.is_empty() {
                mag.slots.keys().filter_map(|s| s.parse().ok()).filter(|s| *s > 0).collect()
            } else {
                kb.mag.selection.iter().copied().filter(|s| *s > 0).collect()
            };
            kb.mag.axis = Some((slots, axis));
        }
        let _ = text::hint(ui, "Si applica ai tasti selezionati, o a tutti se non ce ne sono.");
    }
}
