//! Pagina "Backup": copie in una cartella accanto alle impostazioni e ripristino.

use super::{chip, KbUi};
use crate::ui::theme::{tokens, Theme};
use crate::ui::widgets::{button::Button, modal::Dialog, text};
use crate::views::common::{section, status};
use eframe::egui::{self, Ui};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub const FOLDER: &str = "backup-tastiera";

#[derive(Default)]
pub struct Backup {
    selected: Option<PathBuf>,
    allow_other: bool,
    /// Ripristino in attesa di conferma: il file, o `None` per l'originale.
    confirm: Option<Option<PathBuf>>,
    /// Esito per sezione dell'ultimo ripristino: testo e se è andata bene.
    pub sections: Vec<(String, bool)>,
    pub warnings: Vec<String>,
}

fn text_of(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_string)
}

impl KbUi {
    /// Scrive su file la risposta di `backup`.
    pub(super) fn save_backup(&mut self, request: &Value, reply: &Value) -> (String, bool) {
        let which = if request == "original" {
            "original"
        } else {
            "backup"
        };
        let Some(data) = reply.get(which).filter(|d| !d.is_null()) else {
            return ("La tastiera non ha restituito il backup.".into(), false);
        };
        let folder = self.folder.join(FOLDER);
        let name: String = self
            .snapshot
            .display_name()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let label = if which == "original" { "originale" } else { "stato" };
        let path = folder.join(format!("{name}-{label}-{seconds}.json"));
        let written = std::fs::create_dir_all(&folder)
            .and_then(|_| crate::settings::write_atomic(&path, data));
        match written {
            Ok(()) => (format!("Backup salvato in {}", path.display()), true),
            Err(e) => (format!("Backup non salvato: {e}"), false),
        }
    }

    /// Riassume la risposta di `restore`, sezione per sezione.
    pub(super) fn restored(&mut self, reply: &Value) -> (String, bool) {
        let list = |name: &str| {
            reply
                .get(name)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
        };
        self.backup.sections = list("sections")
            .iter()
            .map(|s| {
                let outcome = s["outcome"].as_str().unwrap_or_default();
                let (name, ok) = match outcome {
                    "OK" | "VERIFIED" => ("ripristinato".to_string(), true),
                    "SENT_UNVERIFIED" => ("inviato, senza rilettura".to_string(), true),
                    "UNCHANGED" => ("già uguale".to_string(), true),
                    other => (other.to_string(), false),
                };
                let mut line = format!("{}: {name}", text_of(&s["section"]));
                if let Some(error) = s["error"].as_str() {
                    line = format!("{line} ({error})");
                }
                (line, ok)
            })
            .collect();
        self.backup.warnings = list("warnings").iter().map(text_of).collect();
        if reply["ok"].as_bool() == Some(true) {
            ("Ripristino completato.".into(), true)
        } else {
            (
                "Ripristino non completo: controlla l'esito di ogni sezione.".into(),
                false,
            )
        }
    }

    /// `restore` da un file, o dall'originale della sessione.
    pub fn restore(&mut self, file: Option<&PathBuf>) {
        self.backup.sections.clear();
        self.backup.warnings.clear();
        let value = match file {
            None => json!({}),
            Some(path) => {
                let read = std::fs::read_to_string(path)
                    .map_err(|e| e.to_string())
                    .and_then(|t| serde_json::from_str::<Value>(&t).map_err(|e| e.to_string()));
                match read {
                    Ok(backup) => {
                        json!({ "backup": backup, "allowOtherModel": self.backup.allow_other })
                    }
                    Err(e) => {
                        self.status = Some((format!("File non leggibile: {e}"), false));
                        return;
                    }
                }
            }
        };
        self.send("restore", value);
    }

    /// I file di backup, i più recenti per primi.
    pub fn backup_files(&self) -> Vec<PathBuf> {
        let mut files: Vec<(SystemTime, PathBuf)> = std::fs::read_dir(self.folder.join(FOLDER))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .map(|e| {
                let time = e.metadata().and_then(|m| m.modified());
                (time.unwrap_or(UNIX_EPOCH), e.path())
            })
            .collect();
        files.sort_by(|a, b| b.cmp(a));
        files.into_iter().map(|f| f.1).collect()
    }
}

pub fn page(kb: &mut KbUi, ui: &mut Ui, _theme: &Theme) {
    section(ui, "Salva");
    let _ = text::hint(
        ui,
        "Un backup contiene tasti, macro, luci e impostazioni leggibili dalla tastiera.",
    );
    ui.horizontal_wrapped(|ui| {
        if ui.add(Button::primary("Salva lo stato attuale")).clicked() {
            kb.send("backup", Value::Null);
        }
        if ui
            .add(Button::secondary("Salva l'originale di inizio sessione"))
            .clicked()
        {
            kb.send("backup", json!("original"));
        }
    });

    ui.add_space(tokens::SECTION_GAP);
    section(ui, "Ripristina");
    let folder = kb.folder.join(FOLDER);
    let _ = text::hint(ui, "I backup sono in questa cartella:");
    ui.add(egui::Label::new(folder.display().to_string()).wrap());
    let files = kb.backup_files();
    if files.is_empty() {
        let _ = text::hint(ui, "Nessun file di backup.");
    }
    egui::ScrollArea::vertical()
        .id_salt("kb_backups")
        .max_height(180.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for file in &files {
                let name = file.file_name().unwrap_or_default().to_string_lossy();
                let active = kb.backup.selected.as_ref() == Some(file);
                if chip(ui, &name, active) {
                    kb.backup.selected = Some(file.clone());
                }
            }
        });
    ui.checkbox(
        &mut kb.backup.allow_other,
        "Permetti un backup di un altro modello",
    );
    let selected = kb.backup.selected.clone().filter(|f| files.contains(f));
    ui.horizontal_wrapped(|ui| {
        let from_file = Button::secondary("Ripristina il file scelto").enabled(selected.is_some());
        if ui.add(from_file).clicked() {
            kb.backup.confirm = Some(selected.clone());
        }
        let original = Button::secondary("Ripristina l'originale della sessione")
            .enabled(kb.snapshot.backup_available);
        if ui.add(original).clicked() {
            kb.backup.confirm = Some(None);
        }
    });
    if !kb.snapshot.backup_available {
        let _ = text::hint(
            ui,
            "L'originale viene salvato dall'app prima della prima modifica.",
        );
    }

    if !kb.backup.sections.is_empty() || !kb.backup.warnings.is_empty() {
        ui.add_space(tokens::SECTION_GAP);
        section(ui, "Esito del ripristino");
        for (line, ok) in &kb.backup.sections {
            status(ui, line, *ok);
        }
        for warning in &kb.backup.warnings {
            status(ui, warning, false);
        }
    }
    confirm(kb, ui.ctx());
}

fn confirm(kb: &mut KbUi, ctx: &egui::Context) {
    let Some(target) = kb.backup.confirm.clone() else {
        return;
    };
    let (mut yes, mut no) = (false, false);
    let close = Dialog::new("kb_restore", "Ripristinare la tastiera?").show(ctx, |ui| {
        let _ = text::caption(
            ui,
            "Tasti, macro, luci e impostazioni verranno sovrascritti con quelli del backup.",
        );
        ui.add_space(tokens::SPACE_4);
        ui.horizontal(|ui| {
            no = ui.add(Button::secondary("Annulla")).clicked();
            yes = ui.add(Button::danger("Ripristina")).clicked();
        });
    });
    if yes {
        kb.restore(target.as_ref());
    }
    if yes || no || close {
        kb.backup.confirm = None;
    }
}
