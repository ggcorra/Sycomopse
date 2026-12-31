//! Pagina "Impostazioni": voci del driver, manopola, forma dei tasti, modello e
//! definizione VIA/Vial.

use super::action::{ActionForm, Offer};
use super::{chip, KbPage, KbUi};
use crate::impostazioni::{self, Bozze, Impostazione};
use crate::ui::theme::{tokens, Theme};
use crate::ui::widgets::{button::Button, text};
use crate::views::common::section;
use eframe::egui::{self, Ui};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// Larghezza massima delle righe: oltre, etichetta e controllo si allontanano troppo.
const WIDTH: f32 = 640.0;

/// Sottocartella, accanto alle impostazioni, con le definizioni VIA.
pub const DEFINITIONS: &str = "definizioni-via";

const PARTS: [(&str, &str); 3] = [
    ("counterClockwise", "Gira a sinistra"),
    ("clockwise", "Gira a destra"),
    ("press", "Pressione"),
];

#[derive(Default)]
pub struct Prefs {
    pub drafts: Bozze,
    /// (manopola, livello, parte) → azione.
    pub encoder: BTreeMap<(usize, String, &'static str), Value>,
    layer: usize,
    target: Option<(usize, &'static str)>,
    form: ActionForm,
    rows: u32,
    cols: u32,
}

impl KbUi {
    /// Le voci da mostrare qui: quelle con una pagina propria stanno lì.
    pub fn panel_settings(&self) -> Vec<Impostazione> {
        let polling = KbPage::Polling.visible(&self.snapshot);
        let magnetic = self.snapshot.magnetic.is_some();
        self.snapshot
            .settings
            .iter()
            .filter(|s| !(polling && s.id == "pollingRate"))
            .filter(|s| {
                !(magnetic
                    && matches!(
                        s.id.as_str(),
                        "deadZonePress" | "deadZoneRelease" | "globalActuation"
                    ))
            })
            .cloned()
            .collect()
    }

    fn knob_slot(&self, knob: usize, part: &str) -> Option<i32> {
        let knob = self.snapshot.encoder.as_ref()?.knobs.get(knob)?;
        match part {
            "counterClockwise" => Some(knob.counter_clockwise),
            "clockwise" => knob.clockwise,
            _ => knob.press,
        }
    }

    /// I `setEncoder` in bozza: uno per manopola e livello.
    pub fn encoder_payloads(&self) -> Vec<Value> {
        let mut out: BTreeMap<(usize, &str), Map<String, Value>> = BTreeMap::new();
        for ((knob, layer, part), action) in &self.prefs.encoder {
            out.entry((*knob, layer.as_str()))
                .or_insert_with(|| {
                    Map::from_iter([
                        ("index".to_string(), json!(knob)),
                        ("layer".to_string(), json!(layer)),
                    ])
                })
                .insert(part.to_string(), action.clone());
        }
        out.into_values().map(Value::Object).collect()
    }

    pub(super) fn apply_encoder(&mut self) {
        for payload in self.encoder_payloads() {
            self.send("setEncoder", payload);
        }
    }

    pub(super) fn encoder_written(&mut self, request: &Value) {
        let index = request.get("index").and_then(Value::as_u64);
        let layer = request.get("layer").and_then(Value::as_str);
        self.prefs
            .encoder
            .retain(|(k, l, _), _| Some(*k as u64) != index || Some(l.as_str()) != layer);
    }
}

pub fn page(kb: &mut KbUi, ui: &mut Ui, theme: &Theme) {
    ui.set_max_width(ui.available_width().min(WIDTH));
    let needed = kb.snapshot.definition.as_ref().is_some_and(|d| d.needed);
    if needed {
        definition(kb, ui);
    }
    let list = kb.panel_settings();
    if list.is_empty() && !needed {
        let _ = text::hint(ui, "Questa tastiera non dichiara altre impostazioni.");
    } else if !list.is_empty() {
        let busy = kb.busy();
        let change = impostazioni::pannello(ui, theme, &list, &mut kb.prefs.drafts, busy);
        if let Some((id, value)) = change {
            kb.send("setSetting", json!({ "id": id, "value": value }));
        }
    }
    encoder(kb, ui);
    shapes(kb, ui);
    models(kb, ui);
    if !needed && kb.snapshot.definition.is_some() {
        definition(kb, ui);
    }
}

fn encoder(kb: &mut KbUi, ui: &mut Ui) {
    let Some(encoder) = kb.snapshot.encoder.clone() else {
        return;
    };
    ui.add_space(tokens::SECTION_GAP);
    section(ui, "Manopola");
    if let Some(note) = &encoder.note {
        let _ = text::hint(ui, note);
    }
    if !encoder.writable {
        let _ = text::hint(
            ui,
            encoder
                .blocked_reason
                .as_deref()
                .unwrap_or("La manopola non si può rimappare."),
        );
    }
    if encoder.knobs.is_empty() {
        return;
    }
    let layers = kb.snapshot.layers.clone();
    kb.prefs.layer = kb.prefs.layer.min(layers.len().saturating_sub(1));
    let Some(layer) = layers.get(kb.prefs.layer).cloned() else {
        return;
    };
    if layers.len() > 1 {
        ui.horizontal_wrapped(|ui| {
            for (i, name) in layers.iter().enumerate() {
                if chip(ui, &kb.snapshot.layer_label(name), i == kb.prefs.layer) {
                    kb.prefs.layer = i;
                    kb.prefs.target = None;
                }
            }
        });
    }
    let writable = encoder.writable && kb.snapshot.can_write_layer(&layer);
    for knob in 0..encoder.knobs.len() {
        if encoder.knobs.len() > 1 {
            let _ = text::label(ui, &format!("Manopola {}", knob + 1));
        }
        for (part, label) in PARTS {
            let Some(slot) = kb.knob_slot(knob, part) else {
                continue;
            };
            let draft = kb.prefs.encoder.get(&(knob, layer.clone(), part)).cloned();
            let changed = draft.is_some();
            let action = draft.unwrap_or_else(|| kb.snapshot.device_action(&layer, slot));
            ui.horizontal_wrapped(|ui| {
                let _ = text::caption(ui, label);
                let mut name = kb.snapshot.action_label(&action);
                if changed {
                    name.push_str("  •");
                }
                let active = kb.prefs.target == Some((knob, part));
                if chip(ui, &name, active) && writable {
                    kb.prefs.target = Some((knob, part));
                    kb.prefs.form = ActionForm::from_value(&action);
                }
            });
        }
    }
    let Some((knob, part)) = kb.prefs.target.filter(|_| writable) else {
        if writable {
            let _ = text::hint(ui, "Clicca un'azione per cambiarla.");
        }
        return;
    };
    ui.add_space(tokens::SPACE_2);
    let mut form = std::mem::take(&mut kb.prefs.form);
    let offer = Offer {
        kinds: kb.snapshot.kinds(&layer),
        specials: kb.snapshot.specials(&layer),
        snapshot: &kb.snapshot,
        max_mm: 0.0,
    };
    let chosen = form.show(ui, &offer, "Assegna alla manopola");
    kb.prefs.form = form;
    if let (Some(action), Some(slot)) = (chosen, kb.knob_slot(knob, part)) {
        let key = (knob, layer.clone(), part);
        if action == kb.snapshot.device_action(&layer, slot) {
            kb.prefs.encoder.remove(&key);
        } else {
            kb.prefs.encoder.insert(key, action);
        }
    }
}

fn shapes(kb: &mut KbUi, ui: &mut Ui) {
    let Some(shapes) = kb.snapshot.key_shapes.clone() else {
        return;
    };
    ui.add_space(tokens::SECTION_GAP);
    section(ui, "Forma dei tasti");
    let _ = text::hint(
        ui,
        "Lo stesso firmware vale per ANSI e ISO: scegli quella della tua tastiera.",
    );
    ui.horizontal_wrapped(|ui| {
        for shape in &shapes.options {
            let label = format!("{} ({})", shape.shape.to_uppercase(), shape.id);
            let active = shapes.current.as_deref() == Some(&shape.id);
            if chip(ui, &label, active) && !active {
                kb.send("setKeyShape", json!({ "id": shape.id }));
            }
        }
    });
}

fn models(kb: &mut KbUi, ui: &mut Ui) {
    let Some(models) = kb.snapshot.model_choices.clone() else {
        return;
    };
    ui.add_space(tokens::SECTION_GAP);
    section(ui, "Modello");
    let _ = text::hint(
        ui,
        "La tastiera ha un nome generico: indica il modello per avere il layout giusto.",
    );
    ui.horizontal_wrapped(|ui| {
        for model in &models.options {
            let active = models.chosen.as_deref() == Some(&model.id);
            if chip(ui, &model.model, active) && !active {
                kb.send("chooseModel", json!({ "id": model.id }));
            }
        }
        if models.chosen.is_some() && chip(ui, "Nessuno in particolare", false) {
            kb.send("chooseModel", json!({ "id": null }));
        }
    });
}

fn definition(kb: &mut KbUi, ui: &mut Ui) {
    ui.add_space(tokens::SECTION_GAP);
    section(ui, "Definizione VIA / Vial");
    let needed = kb.snapshot.definition.as_ref().is_some_and(|d| d.needed);
    let _ = text::hint(
        ui,
        if needed {
            "Senza definizione l'app non sa come sono fatti i tasti. Le tastiere Vial la \
             contengono già; per le VIA serve il file JSON del produttore."
        } else {
            "Definizione caricata. Puoi sostituirla."
        },
    );
    if ui
        .add(Button::primary("Leggi dalla tastiera (Vial)"))
        .clicked()
    {
        kb.send("setDefinition", json!({ "fromKeyboard": true }));
    }
    ui.add_space(tokens::SPACE_2);
    let folder = kb.folder.join(DEFINITIONS);
    let _ = text::caption(ui, "File JSON VIA: copiali in questa cartella.");
    ui.add(egui::Label::new(folder.display().to_string()).wrap());
    let mut files: Vec<_> = std::fs::read_dir(&folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")))
        .collect();
    files.sort();
    if files.is_empty() && ui.add(Button::secondary("Crea la cartella")).clicked() {
        if let Err(e) = std::fs::create_dir_all(&folder) {
            kb.status = Some((format!("Cartella non creata: {e}"), false));
        }
    }
    ui.horizontal_wrapped(|ui| {
        for file in files {
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            if chip(ui, &name, false) {
                match std::fs::read_to_string(&file) {
                    Ok(text) => kb.send("setDefinition", json!({ "json": text })),
                    Err(e) => kb.status = Some((format!("File non letto: {e}"), false)),
                }
            }
        }
    });
    ui.add_space(tokens::SPACE_2);
    let _ = text::caption(
        ui,
        "In mancanza del file si può usare una griglia generica (righe × colonne della matrice).",
    );
    ui.horizontal_wrapped(|ui| {
        if kb.prefs.rows == 0 {
            (kb.prefs.rows, kb.prefs.cols) = (5, 15);
        }
        ui.add(egui::DragValue::new(&mut kb.prefs.rows).range(1..=32).suffix(" righe"));
        ui.add(egui::DragValue::new(&mut kb.prefs.cols).range(1..=32).suffix(" colonne"));
        if chip(ui, "Usa la griglia", false) {
            let grid = json!({ "rows": kb.prefs.rows, "cols": kb.prefs.cols });
            kb.send("setDefinition", grid);
        }
    });
}
