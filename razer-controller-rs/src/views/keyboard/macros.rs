//! Pagina "Macro": sequenze salvate nella tastiera.

use super::action::{capture_button, key_grid};
use super::{chip, KbUi};
use crate::keyboard::KbMacro;
use crate::ui::theme::{tokens, Theme};
use crate::ui::widgets::{
    button::{Button, Size},
    text,
};
use crate::views::common::{section, status};
use eframe::egui::{self, Ui};
use serde_json::{json, Value};

const BUTTONS: [(&str, &str); 3] = [("left", "sinistro"), ("right", "destro"), ("middle", "centrale")];

#[derive(Default)]
pub struct Macros {
    /// Tutte le macro con le modifiche: si scrivono insieme.
    pub draft: Option<Vec<KbMacro>>,
    pub selected: usize,
    capturing: bool,
    search: String,
}

/// Cosa fare a un evento della sequenza.
pub enum Edit {
    Up(usize),
    Down(usize),
    Remove(usize),
}

pub fn edit_events(events: &mut Vec<Value>, edit: Edit) {
    match edit {
        Edit::Up(i) if i > 0 && i < events.len() => events.swap(i, i - 1),
        Edit::Down(i) if i + 1 < events.len() => events.swap(i, i + 1),
        Edit::Remove(i) if i < events.len() => {
            events.remove(i);
        }
        _ => {}
    }
}

impl KbUi {
    /// Le macro da mostrare: la bozza o quelle lette, una per ogni slot.
    pub fn macro_list(&self) -> Vec<KbMacro> {
        if let Some(draft) = &self.macros.draft {
            return draft.clone();
        }
        let mut list = self.snapshot.macros.clone().unwrap_or_default();
        let slots = self.snapshot.macro_limits.as_ref().map_or(0, |l| l.slots);
        for index in 0..slots {
            if !list.iter().any(|m| m.index == index) {
                list.push(KbMacro {
                    index,
                    ..Default::default()
                });
            }
        }
        list.sort_by_key(|m| m.index);
        list
    }

    pub fn set_macros(&mut self, list: Vec<KbMacro>) {
        self.macros.draft = None;
        if list != self.macro_list() {
            self.macros.draft = Some(list);
        }
    }

    pub(super) fn apply_macros(&mut self) {
        if let Some(draft) = &self.macros.draft {
            // Le macro vuote aggiunte dall'app non servono al driver.
            let had = |i| self.snapshot.macros.iter().flatten().any(|m| m.index == i);
            let macros: Vec<&KbMacro> = draft
                .iter()
                .filter(|m| !m.events.is_empty() || had(m.index))
                .collect();
            let payload = json!({ "macros": macros });
            self.send("setMacros", payload);
        }
    }
}

pub fn page(kb: &mut KbUi, ui: &mut Ui, _theme: &Theme) {
    if let Some(error) = &kb.snapshot.macro_error {
        status(ui, error, false);
    }
    if kb.snapshot.macros.is_none() {
        let _ = text::hint(ui, "Le macro di questa tastiera non si possono leggere dall'app.");
        return;
    }
    let mut list = kb.macro_list();
    let writable = kb.snapshot.can_write("macros");
    if !writable {
        status(ui, "Macro in sola lettura.", false);
    }
    let limits = kb.snapshot.macro_limits.clone().unwrap_or_default();
    let mut notes = vec![format!("{} macro", list.len())];
    if limits.storage_bytes > 0 {
        notes.push(format!("{} byte in tutto", limits.storage_bytes));
    }
    if limits.max_delay_ms > 0 {
        notes.push(format!(
            "attese da {} a {} ms",
            limits.min_delay_ms, limits.max_delay_ms
        ));
    }
    let _ = text::hint(
        ui,
        &format!("{}. La tastiera non conserva i nomi.", notes.join(" · ")),
    );
    if list.is_empty() {
        let _ = text::hint(ui, "La tastiera non ha spazio per le macro.");
        return;
    }
    let selected = kb.macros.selected.min(list.len() - 1);
    ui.add_space(tokens::SPACE_2);
    ui.horizontal_wrapped(|ui| {
        for (i, m) in list.iter().enumerate() {
            let mut label = format!("Macro {}", m.index + 1);
            if !m.events.is_empty() {
                label = format!("{label} ({})", m.events.len());
            }
            if chip(ui, &label, i == selected) {
                kb.macros.selected = i;
            }
        }
    });
    ui.add_space(tokens::SECTION_GAP);
    section(ui, &format!("Macro {}", list[selected].index + 1));
    let min_delay = limits.min_delay_ms.max(0) as u64;
    let max_delay: u64 = match limits.max_delay_ms {
        ..=0 => 60_000,
        max => max as u64,
    };
    let mut edit = None;
    let mut added: Vec<Value> = Vec::new();
    ui.add_enabled_ui(writable, |ui| {
        let events = &mut list[selected].events;
        if events.is_empty() {
            let _ = text::hint(ui, "Macro vuota: aggiungi un tasto, un clic o un'attesa.");
        }
        let count = events.len();
        for (i, event) in events.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.allocate_ui([36.0, 20.0].into(), |ui| {
                    let _ = text::hint(ui, &format!("{}.", i + 1));
                });
                let name = kb.snapshot.macro_event_label(event);
                if event["type"] == "delay" {
                    let mut ms = event["ms"].as_u64().unwrap_or(0);
                    ui.label("Attesa");
                    let drag = egui::DragValue::new(&mut ms)
                        .range(min_delay..=max_delay)
                        .suffix(" ms")
                        .clamp_existing_to_range(false);
                    if ui.add_sized([96.0, 22.0], drag).changed() {
                        event["ms"] = json!(ms);
                    }
                } else {
                    ui.add_sized([180.0, 22.0], egui::Label::new(name).truncate());
                    let down = event["down"].as_bool().unwrap_or(false);
                    if chip(ui, if down { "giù" } else { "su" }, down) {
                        event["down"] = json!(!down);
                    }
                }
                if ui.add_enabled(i > 0, egui::Button::new("↑")).clicked() {
                    edit = Some(Edit::Up(i));
                }
                if ui.add_enabled(i + 1 < count, egui::Button::new("↓")).clicked() {
                    edit = Some(Edit::Down(i));
                }
                if chip(ui, "Togli", false) {
                    edit = Some(Edit::Remove(i));
                }
            });
        }
        ui.add_space(tokens::SPACE_3);
        let press = |usage: u16| {
            [true, false].map(|down| json!({ "type": "key", "usage": usage, "down": down }))
        };
        ui.horizontal_wrapped(|ui| {
            let delay = Button::secondary("Aggiungi attesa").size(Size::Small);
            if ui.add(delay).clicked() {
                let ms = 50u64.clamp(min_delay, max_delay);
                added.push(json!({ "type": "delay", "ms": ms }));
            }
            for (id, name) in BUTTONS {
                if chip(ui, &format!("Clic {name}"), false) {
                    added.extend(
                        [true, false].map(|down| {
                            json!({ "type": "mouse", "button": id, "down": down })
                        }),
                    );
                }
            }
        });
        ui.add_space(tokens::SPACE_2);
        let _ = text::caption(ui, "Aggiungi un tasto (pressione e rilascio):");
        if let Some((usage, _)) = capture_button(ui, &mut kb.macros.capturing) {
            added.extend(press(usage));
        }
        if let Some(usage) = key_grid(ui, &kb.snapshot, &mut kb.macros.search, 0) {
            added.extend(press(usage));
        }
    });
    if let Some(edit) = edit {
        edit_events(&mut list[selected].events, edit);
    }
    list[selected].events.extend(added);
    kb.set_macros(list);
}
