//! Pagina "Luci" (effetto, colore tasto per tasto, zone) e la tastiera come
//! periferica esterna della pagina Illuminazione.

use super::keys::legend;
use super::{board, chip, KbUi};
use crate::impostazioni::{campione_colore, Impostazione, Opzione};
use crate::keyboard::{KbColor, KbPerKey, KbRgb, KbRgbCatalog, KbZones};
use crate::ui::theme::{tokens, Theme};
use crate::ui::widgets::{
    badge::{self, Tone},
    button::{Button, Size},
    text,
};
use crate::views::common::{section, status};
use crate::views::luci::LuceEsterna;
use eframe::egui::{self, Ui};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

const DIRECTIONS: [(&str, &str); 6] = [
    ("left", "Sinistra"),
    ("right", "Destra"),
    ("up", "Su"),
    ("down", "Giù"),
    ("in", "Verso il centro"),
    ("out", "Verso l'esterno"),
];

#[derive(Default)]
pub struct Lights {
    /// Effetto modificato ma non applicato.
    pub rgb: Option<KbRgb>,
    /// Colori per tasto in bozza, per indice del LED.
    pub per_key: BTreeMap<i32, [u8; 3]>,
    pub zones: BTreeMap<String, [u8; 3]>,
    pub brush: Option<[u8; 3]>,
    pub eyedropper: bool,
    /// Ultimo effetto chiesto dalla pagina Illuminazione e non ancora confermato.
    pub external: Option<KbRgb>,
}

impl Lights {
    pub fn count(&self) -> usize {
        usize::from(self.rgb.is_some()) + self.per_key.len() + self.zones.len()
    }

    pub fn discard(&mut self) {
        self.rgb = None;
        self.per_key.clear();
        self.zones.clear();
    }

    pub fn written(&mut self, action: &str, request: &Value) {
        match action {
            "setRgb" => {
                let sent = |rgb: &KbRgb| serde_json::to_value(rgb).ok().as_ref() == Some(request);
                if self.rgb.as_ref().is_some_and(sent) {
                    self.rgb = None;
                }
                if self.external.as_ref().is_some_and(sent) {
                    self.external = None;
                }
            }
            "setPerKeyRgb" => self.per_key.clear(),
            _ => self.zones.clear(),
        }
    }
}

/// Porta luminosità e velocità nei limiti dichiarati: fuori il driver rifiuta.
fn clamp(rgb: &mut KbRgb, catalog: &KbRgbCatalog) {
    for (value, range) in [
        (&mut rgb.brightness, &catalog.brightness),
        (&mut rgb.speed, &catalog.speed),
    ] {
        if range.max > range.min {
            *value = (*value).clamp(range.min, range.max);
        }
    }
}

fn effect_name(effect: &crate::keyboard::KbEffect) -> String {
    if effect.fisso() {
        "Statico".into()
    } else {
        effect.name.clone()
    }
}

impl KbUi {
    pub fn set_rgb_draft(&mut self, rgb: KbRgb) {
        self.lights.rgb = (Some(&rgb) != self.snapshot.rgb.as_ref()).then_some(rgb);
    }

    fn device_light(&self, light: i32) -> Option<[u8; 3]> {
        let per_key = self.snapshot.per_key_rgb.as_ref()?;
        per_key.colors.get(&light.to_string()).map(KbColor::rgb)
    }

    pub fn paint_light(&mut self, light: i32, color: [u8; 3]) {
        if self.device_light(light) == Some(color) {
            self.lights.per_key.remove(&light);
        } else {
            self.lights.per_key.insert(light, color);
        }
    }

    /// `{all}` se ogni tasto ha lo stesso colore, altrimenti i soli cambiati.
    pub fn per_key_payload(&self) -> Value {
        let drafts = &self.lights.per_key;
        let keys = self.snapshot.per_key_rgb.as_ref().map_or(0, |p| p.keys.len());
        let hex = |c: &[u8; 3]| KbColor::from_rgb(*c).hex();
        if let Some(first) = drafts.values().next() {
            if drafts.len() == keys && drafts.values().all(|c| c == first) {
                return json!({ "all": hex(first) });
            }
        }
        let colors: Map<String, Value> = drafts
            .iter()
            .map(|(light, c)| (light.to_string(), json!(hex(c))))
            .collect();
        json!({ "colors": colors })
    }

    /// Tutte le zone, con i colori in bozza.
    pub fn zones_payload(&self) -> Value {
        let zones: Vec<Value> = self
            .snapshot
            .light_zones
            .iter()
            .flat_map(|z| &z.zones)
            .map(|zone| {
                let color = self
                    .lights
                    .zones
                    .get(&zone.id)
                    .map_or(zone.color, |c| KbColor::from_rgb(*c));
                json!({ "id": zone.id, "color": color.hex() })
            })
            .collect();
        json!({ "zones": zones })
    }

    pub(super) fn apply_lights(&mut self) {
        if let Some(mut rgb) = self.lights.rgb.clone() {
            if let Some(catalog) = &self.snapshot.rgb_catalog {
                clamp(&mut rgb, catalog);
            }
            self.lights.rgb = Some(rgb.clone());
            self.send("setRgb", json!(rgb));
        }
        if !self.lights.per_key.is_empty() {
            let payload = self.per_key_payload();
            self.send("setPerKeyRgb", payload);
        }
        if !self.lights.zones.is_empty() {
            let payload = self.zones_payload();
            self.send("setLightZones", payload);
        }
    }

    /// La tastiera nella pagina Illuminazione.
    pub fn external_light(&self) -> Option<LuceEsterna> {
        let catalog = self.snapshot.rgb_catalog.as_ref()?;
        let rgb = self.snapshot.rgb.as_ref()?;
        if !self.snapshot.can_write("rgb") || catalog.effects.is_empty() {
            return None;
        }
        let voce = |id: &str, label: &str, kind: &str, value: Value| Impostazione {
            id: id.into(),
            group: "Illuminazione".into(),
            label: label.into(),
            kind: kind.into(),
            value,
            writable: true,
            ..Default::default()
        };
        let mut mode = voce("rgb.mode", "Effetto", "select", json!(rgb.effect));
        mode.options = catalog
            .effects
            .iter()
            .map(|e| Opzione {
                value: json!(e.id),
                label: effect_name(e),
            })
            .collect();
        let color = &rgb.color;
        let color = json!({ "r": color.r, "g": color.g, "b": color.b });
        let mut impostazioni = vec![mode, voce("rgb.color", "Colore", "color", color)];
        let range = &catalog.brightness;
        if range.max > range.min {
            let mut luce = voce("rgb.brightness", "Luminosità", "range", json!(rgb.brightness));
            luce.min = Some(range.min.into());
            luce.max = Some(range.max.into());
            luce.step = Some(1.0);
            impostazioni.push(luce);
        }
        Some(LuceEsterna {
            chiave: "tastiera".into(),
            nome: self.snapshot.display_name(),
            impostazioni,
        })
    }

    /// Cambio arrivato dalla pagina Illuminazione: diventa un `setRgb`.
    pub fn set_external_light(&mut self, id: &str, value: &Value) {
        let base = self.lights.external.clone().or_else(|| self.snapshot.rgb.clone());
        let (Some(mut rgb), Some(catalog)) = (base, self.snapshot.rgb_catalog.as_ref()) else {
            return;
        };
        let number = || value.as_f64().map(|v| v.round() as i32);
        match id {
            "rgb.mode" => rgb.effect = number().unwrap_or(rgb.effect),
            "rgb.brightness" => rgb.brightness = number().unwrap_or(rgb.brightness),
            "rgb.color" => {
                let Ok(color) = serde_json::from_value(value.clone()) else {
                    return;
                };
                rgb.color = color;
                rgb.colorful = false;
            }
            _ => return,
        }
        clamp(&mut rgb, catalog);
        self.lights.external = Some(rgb.clone());
        self.send("setRgb", json!(rgb));
    }
}

pub fn page(kb: &mut KbUi, ui: &mut Ui, theme: &Theme) {
    if let Some(error) = kb.snapshot.rgb_error.clone() {
        status(ui, &error, false);
    }
    match (kb.snapshot.rgb_catalog.clone(), kb.snapshot.rgb.clone()) {
        (Some(catalog), Some(device)) => effect_editor(kb, ui, theme, &catalog, device),
        _ => {
            let _ = text::hint(ui, "Questa tastiera non permette di scegliere un effetto.");
        }
    }
    if let Some(per_key) = kb.snapshot.per_key_rgb.clone() {
        per_key_editor(kb, ui, theme, &per_key);
    }
    if let Some(zones) = kb.snapshot.light_zones.clone() {
        zone_editor(kb, ui, theme, &zones);
    }
}

fn swatch(ui: &mut Ui, theme: &Theme, label: &str, color: &mut [u8; 3]) -> bool {
    ui.horizontal(|ui| {
        let changed = campione_colore(ui, theme, color);
        let _ = text::label(ui, label);
        changed
    })
    .inner
}

fn effect_editor(
    kb: &mut KbUi,
    ui: &mut Ui,
    theme: &Theme,
    catalog: &KbRgbCatalog,
    device: KbRgb,
) {
    section(ui, "Effetto");
    let writable = kb.snapshot.can_write("rgb");
    if !writable {
        let _ = badge::status(ui, "Sola lettura", Tone::Warning);
    }
    let mut rgb = kb.lights.rgb.clone().unwrap_or(device);
    let before = rgb.clone();
    ui.add_enabled_ui(writable, |ui| {
        ui.horizontal_wrapped(|ui| {
            for effect in &catalog.effects {
                if chip(ui, &effect_name(effect), rgb.effect == effect.id) {
                    rgb.effect = effect.id;
                }
            }
        });
        let Some(effect) = catalog.effect(rgb.effect) else {
            return;
        };
        let controls = &effect.controls;
        ui.add_space(tokens::SPACE_3);
        if controls.colorful {
            ui.checkbox(&mut rgb.colorful, "Multicolore");
        }
        if controls.color && !(controls.colorful && rgb.colorful) {
            let mut color = rgb.color.rgb();
            if swatch(ui, theme, "Colore", &mut color) {
                rgb.color = KbColor::from_rgb(color);
            }
            if controls.color2 {
                let mut color = rgb.color2.unwrap_or_default().rgb();
                if swatch(ui, theme, "Secondo colore", &mut color) {
                    rgb.color2 = Some(KbColor::from_rgb(color));
                }
            }
        }
        for (value, range, label, shown) in [
            (&mut rgb.brightness, &catalog.brightness, "Luminosità", controls.brightness),
            (&mut rgb.speed, &catalog.speed, "Velocità", controls.speed),
        ] {
            if shown && range.max > range.min {
                let _ = text::label(ui, label);
                ui.add(
                    egui::Slider::new(value, range.min..=range.max)
                        .clamping(egui::SliderClamping::Edits),
                );
            }
        }
        if !controls.direction.is_empty() {
            ui.horizontal_wrapped(|ui| {
                let _ = text::caption(ui, "Direzione");
                for direction in &controls.direction {
                    let name = DIRECTIONS
                        .iter()
                        .find(|d| d.0 == direction)
                        .map_or(direction.as_str(), |d| d.1);
                    if chip(ui, name, rgb.direction == *direction) {
                        rgb.direction = direction.clone();
                    }
                }
            });
        }
    });
    if rgb != before {
        kb.set_rgb_draft(rgb);
    }
}

fn per_key_editor(kb: &mut KbUi, ui: &mut Ui, theme: &Theme, per_key: &KbPerKey) {
    ui.add_space(tokens::SECTION_GAP);
    section(ui, "Colore di ogni tasto");
    if let Some(error) = &per_key.error {
        status(ui, error, false);
    }
    if !per_key.writable {
        let reason = per_key.blocked_reason.as_deref();
        let _ = text::hint(ui, reason.unwrap_or("I colori per tasto non si possono scrivere."));
    }
    let _ = text::hint(
        ui,
        match per_key.source.as_str() {
            "device" => "Colori letti dalla tastiera.",
            "mirror" => "La tastiera non li rilegge: si mostrano gli ultimi inviati dall'app.",
            _ => "La tastiera non rilegge i colori: i tasti senza colore non sono noti.",
        },
    );
    let _ = text::hint(ui, "Per vederli può servire l'effetto personalizzato della tastiera.");
    let mut brush = kb.lights.brush.unwrap_or([255, 0, 0]);
    ui.horizontal_wrapped(|ui| {
        swatch(ui, theme, "Pennello", &mut brush);
        if chip(ui, "Contagocce", kb.lights.eyedropper) {
            kb.lights.eyedropper = !kb.lights.eyedropper;
        }
        let fill = Button::secondary("Riempi tutto")
            .size(Size::Small)
            .enabled(per_key.writable);
        if ui.add(fill).clicked() {
            for key in &per_key.keys {
                // Anche i tasti già di quel colore: così si manda `all`.
                kb.lights.per_key.insert(key.light, brush);
            }
        }
    });
    kb.lights.brush = Some(brush);
    ui.add_space(tokens::SPACE_2);
    let Some(layout) = kb.snapshot.layout.as_ref() else {
        return;
    };
    let lit = |light: Option<i32>| light.filter(|l| per_key.keys.iter().any(|k| k.light == *l));
    let hit = board::show(ui, theme, layout, |key| {
        let name = legend(&kb.snapshot, key);
        let Some(light) = lit(key.light) else {
            return board::Face {
                label: name,
                dim: true,
                tip: "Questo tasto non ha un LED proprio".into(),
                ..Default::default()
            };
        };
        let color = kb
            .lights
            .per_key
            .get(&light)
            .copied()
            .or_else(|| kb.device_light(light));
        board::Face {
            label: name.clone(),
            fill: color.map(|[r, g, b]| egui::Color32::from_rgb(r, g, b)),
            draft: kb.lights.per_key.contains_key(&light),
            bright: true,
            tip: name,
            ..Default::default()
        }
    });
    let under = |index: Option<usize>| index.and_then(|i| layout.keys.get(i)).and_then(|k| lit(k.light));
    if kb.lights.eyedropper {
        if let Some(light) = under(hit.clicked) {
            let drafted = kb.lights.per_key.get(&light).copied();
            if let Some(color) = drafted.or_else(|| kb.device_light(light)) {
                kb.lights.brush = Some(color);
                kb.lights.eyedropper = false;
            }
        }
    } else if let Some(light) = under(hit.pressed.or(hit.clicked)).filter(|_| per_key.writable) {
        kb.paint_light(light, brush);
    }
}

fn zone_editor(kb: &mut KbUi, ui: &mut Ui, theme: &Theme, zones: &KbZones) {
    ui.add_space(tokens::SECTION_GAP);
    section(ui, "Zone di luce");
    if let Some(error) = &zones.error {
        status(ui, error, false);
    }
    ui.add_enabled_ui(zones.writable, |ui| {
        for zone in &zones.zones {
            let draft = kb.lights.zones.get(&zone.id).copied();
            let mut color = draft.unwrap_or_else(|| zone.color.rgb());
            if swatch(ui, theme, &zone.name, &mut color) {
                if color == zone.color.rgb() {
                    kb.lights.zones.remove(&zone.id);
                } else {
                    kb.lights.zones.insert(zone.id.clone(), color);
                }
            }
        }
    });
}
