//! Impostazioni generiche dichiarate dai driver (tastiere e mouse).
//!
//! I bundle JavaScript descrivono ogni impostazione con lo stesso schema, così
//! la UI le mostra tutte senza conoscere la marca del dispositivo.

use crate::ui::theme::{self, tokens, Theme};
use crate::ui::widgets::{button::Button, input, select::Select, setting_row, text, toggle};
use crate::views::common::section;
use eframe::egui::{
    self, Color32, CornerRadius, FontId, RichText, Stroke, StrokeKind, Ui,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Opzione {
    pub value: Value,
    pub label: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Impostazione {
    pub id: String,
    pub group: String,
    pub label: String,
    /// `bool`, `select`, `range`, `color` o `action`.
    pub kind: String,
    pub value: Value,
    pub options: Vec<Opzione>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    pub unit: Option<String>,
    pub writable: bool,
    pub note: Option<String>,
}

/// Valori numerici modificati ma non ancora inviati, per id.
pub type Bozze = HashMap<String, f64>;

/// Legge un colore scritto come `"#rrggbb"` (mouse) o `{r, g, b}` (tastiere).
fn colore(value: &Value) -> [u8; 3] {
    if let Some(n) = value
        .as_str()
        .and_then(|testo| testo.strip_prefix('#'))
        .and_then(|testo| u32::from_str_radix(testo, 16).ok())
    {
        return [(n >> 16) as u8, (n >> 8) as u8, n as u8];
    }
    let canale = |nome| value.get(nome).and_then(Value::as_u64).unwrap_or(0).min(255) as u8;
    [canale("r"), canale("g"), canale("b")]
}

/// Riscrive il colore nello stesso formato con cui il driver l'ha dato.
pub fn valore_colore(modello: &Value, [r, g, b]: [u8; 3]) -> Value {
    if modello.is_object() {
        json!({ "r": r, "g": g, "b": b })
    } else {
        json!(format!("#{r:02x}{g:02x}{b:02x}"))
    }
}

fn decimali(step: f64) -> usize {
    (0..4)
        .find(|n| {
            let scalato = step * 10f64.powi(*n);
            (scalato - scalato.round()).abs() < 1e-6
        })
        .unwrap_or(3) as usize
}

/// Disegna le impostazioni raggruppate. Ritorna `(id, valore)` da scrivere.
/// `occupato` blocca i comandi mentre una scrittura è in corso.
pub fn pannello(
    ui: &mut Ui,
    theme: &Theme,
    elenco: &[Impostazione],
    bozze: &mut Bozze,
    occupato: bool,
) -> Option<(String, Value)> {
    let mut modifica = None;
    let mut gruppi: Vec<&str> = Vec::new();
    for voce in elenco {
        if !gruppi.contains(&voce.group.as_str()) {
            gruppi.push(&voce.group);
        }
    }
    for (indice, gruppo) in gruppi.iter().enumerate() {
        if indice > 0 {
            ui.add_space(tokens::SECTION_GAP);
        }
        section(ui, gruppo);
        for voce in elenco.iter().filter(|voce| voce.group == *gruppo) {
            let nuovo = ui
                .push_id(&voce.id, |ui| {
                    ui.add_enabled_ui(voce.writable && !occupato, |ui| {
                        riga(ui, theme, voce, bozze)
                    })
                    .inner
                })
                .inner;
            if let Some(valore) = nuovo {
                modifica = Some((voce.id.clone(), valore));
            }
            if let Some(nota) = &voce.note {
                let _ = text::hint(ui, nota);
                ui.add_space(tokens::SPACE_2);
            }
        }
    }
    modifica
}

/// Selettore di colore con un bordo: senza, il nero sparisce sullo sfondo.
pub fn campione_colore(ui: &mut Ui, theme: &Theme, rgb: &mut [u8; 3]) -> bool {
    let risposta = ui.color_edit_button_srgb(rgb);
    ui.painter().rect_stroke(
        risposta.rect,
        CornerRadius::same(tokens::RADIUS_CONTROL as u8),
        Stroke::new(tokens::BORDER_W, theme.border_active),
        StrokeKind::Inside,
    );
    risposta.changed()
}

/// Tendina larga quanto l'etichetta più lunga. Ritorna l'indice scelto.
fn tendina(ui: &mut Ui, theme: &Theme, voci: &[Opzione], scelta: Option<usize>) -> Option<usize> {
    let font = FontId::proportional(tokens::font::BODY_SIZE);
    let testo = voci
        .iter()
        .map(|o| {
            ui.painter()
                .layout_no_wrap(o.label.clone(), font.clone(), theme.text_primary)
                .size()
                .x
        })
        .fold(0.0, f32::max);
    let larghezza = (testo + tokens::ICON_INLINE + tokens::SPACE_8 * 2.0).clamp(160.0, 320.0);
    let mut nuova = None;
    // Con tante voci serve un menu che scorre.
    if voci.len() > 12 {
        egui::ComboBox::from_id_salt("scelta")
            .width(larghezza)
            .height(320.0)
            .selected_text(scelta.map_or("—", |i| voci[i].label.as_str()))
            .show_ui(ui, |ui| {
                for (i, voce) in voci.iter().enumerate() {
                    if ui.selectable_label(scelta == Some(i), &voce.label).clicked()
                        && scelta != Some(i)
                    {
                        nuova = Some(i);
                    }
                }
            });
    } else {
        let opzioni: Vec<(usize, &str)> = voci
            .iter()
            .enumerate()
            .map(|(i, o)| (i, o.label.as_str()))
            .collect();
        let risposta = Select::new("scelta", &opzioni, scelta)
            .width(larghezza)
            .show(ui, theme);
        if risposta.changed {
            nuova = risposta.selected;
        }
    }
    nuova
}

fn riga(ui: &mut Ui, theme: &Theme, voce: &Impostazione, bozze: &mut Bozze) -> Option<Value> {
    let mut nuovo = None;
    setting_row::setting_row(ui, &voce.label, |ui| match voce.kind.as_str() {
        "bool" => {
            let mut attivo = voce.value.as_bool().unwrap_or(false);
            if toggle::toggle_enabled(ui, &mut attivo, ui.is_enabled()).changed() {
                nuovo = Some(json!(attivo));
            }
        }
        "select" => {
            let scelta = voce.options.iter().position(|o| o.value == voce.value);
            if let Some(i) = tendina(ui, theme, &voce.options, scelta) {
                nuovo = voce.options.get(i).map(|o| o.value.clone());
            }
        }
        "range" => {
            let min = voce.min.unwrap_or(0.0);
            // Senza un massimo dichiarato è il driver a rifiutare i valori errati.
            let max = voce.max.unwrap_or(1_000_000.0).max(min);
            let step = voce.step.filter(|s| *s > 0.0).unwrap_or(1.0);
            let attuale = voce.value.as_f64();
            let mut bozza = bozze.get(&voce.id).copied().or(attuale).unwrap_or(min);
            // La scrittura parte solo con "Applica": digitando, ogni cifra
            // intermedia finirebbe nella memoria del dispositivo.
            if input::decimal_input(
                ui,
                &mut bozza,
                min..=max,
                decimali(step),
                step,
                voce.unit.as_deref().unwrap_or(""),
                96.0,
            ) {
                bozze.insert(voce.id.clone(), bozza);
            }
            if attuale.is_none_or(|attuale| (bozza - attuale).abs() > step / 2.0)
                && ui.add(Button::primary("Applica")).clicked()
            {
                bozze.remove(&voce.id);
                let passi = ((bozza - min) / step).round();
                let valore = (min + passi * step).clamp(min, max);
                nuovo = Some(if valore.fract().abs() < 1e-9 {
                    json!(valore as i64)
                } else {
                    json!((valore * 1e6).round() / 1e6)
                });
            }
        }
        "color" => {
            let mut rgb = colore(&voce.value);
            let id = ui.make_persistent_id("bozza_colore");
            if let Some(bozza) = ui.data(|d| d.get_temp::<[u8; 3]>(id)) {
                rgb = bozza;
            }
            if campione_colore(ui, theme, &mut rgb) {
                ui.data_mut(|d| d.insert_temp(id, rgb));
            }
            if (voce.value.is_null() || rgb != colore(&voce.value))
                && ui.add(Button::primary("Applica")).clicked() {
                ui.data_mut(|d| d.remove::<[u8; 3]>(id));
                nuovo = Some(valore_colore(&voce.value, rgb));
            }
        }
        "action" => {
            // I ripristini cancellano la memoria del dispositivo: due clic.
            let id = ui.make_persistent_id("conferma");
            if !ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false) {
                if ui.add(Button::secondary("Esegui")).clicked() {
                    ui.data_mut(|d| d.insert_temp(id, true));
                }
            } else {
                if ui.add(Button::danger("Conferma")).clicked() {
                    ui.data_mut(|d| d.remove::<bool>(id));
                    nuovo = Some(json!(true));
                }
                if ui.add(Button::secondary("Annulla")).clicked() {
                    ui.data_mut(|d| d.remove::<bool>(id));
                }
            }
        }
        _ => {
            let testo = match &voce.value {
                Value::String(testo) => testo.clone(),
                Value::Null => "—".into(),
                altro => altro.to_string(),
            };
            let tinta: Color32 = theme.text_secondary;
            ui.label(RichText::new(testo).font(theme::font_small()).color(tinta));
        }
    });
    nuovo
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimali_dal_passo() {
        assert_eq!(decimali(1.0), 0);
        assert_eq!(decimali(0.1), 1);
        assert_eq!(decimali(0.05), 2);
        assert_eq!(decimali(0.005), 3);
    }

    #[test]
    fn colori_nei_due_formati() {
        for valore in [json!("#0a14ff"), json!({"r": 10, "g": 20, "b": 255})] {
            assert_eq!(colore(&valore), [10, 20, 255]);
            assert_eq!(valore_colore(&valore, [10, 20, 255]), valore);
        }
        assert_eq!(valore_colore(&Value::Null, [1, 2, 3]), json!("#010203"));
    }

    #[test]
    fn pannello_disegna_ogni_tipo() {
        let elenco: Vec<Impostazione> = serde_json::from_value(json!([
            {"id": "a", "group": "G", "label": "A", "kind": "bool", "value": true, "writable": true},
            {"id": "b", "group": "G", "label": "B", "kind": "select", "value": 2, "writable": true,
             "options": [{"value": 1, "label": "Uno"}, {"value": 2, "label": "Due"}]},
            {"id": "c", "group": "H", "label": "C", "kind": "range", "value": 1.5, "min": 0.1,
             "max": 4, "step": 0.1, "unit": "mm", "writable": true, "note": "Nota"},
            {"id": "d", "group": "H", "label": "D", "kind": "color", "value": {"r": 1, "g": 2, "b": 3},
             "writable": false},
            {"id": "e", "group": "H", "label": "E", "kind": "action", "value": null, "writable": true},
            {"id": "f", "group": "H", "label": "F", "kind": "futuro", "value": "x", "writable": false}
        ]))
        .unwrap();
        let ctx = eframe::egui::Context::default();
        theme::install_fonts(&ctx);
        let mut bozze = Bozze::new();
        bozze.insert("c".into(), 2.0);
        let _ = ctx.run(Default::default(), |ctx| {
            let theme = Theme::load(ctx);
            eframe::egui::CentralPanel::default().show(ctx, |ui| {
                assert_eq!(pannello(ui, &theme, &elenco, &mut bozze, false), None);
            });
        });
    }
}
