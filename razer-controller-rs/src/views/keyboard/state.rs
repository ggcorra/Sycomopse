//! Stato dell'editor tastiera: bozze non ancora scritte, invio e risposte.
//!
//! Le pagine accodano le scritture in `outbox`; l'app le passa al worker dopo
//! il disegno. I valori mostrati sono sempre quelli di `snapshot`, cioè quelli
//! restituiti dalla tastiera, sovrapposti alle bozze.

use super::{advanced, backup, keys, lights, macros, magnetic, settings};
use crate::keyboard::KbSnapshot;
use serde_json::Value;
use std::path::PathBuf;

/// Azione che il worker trasforma in una rilettura.
pub const REREAD: &str = "reread";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KbPage {
    Tasti,
    Magnetici,
    Avanzate,
    Macro,
    Luci,
    Impostazioni,
    Backup,
    Polling,
    Batteria,
}

impl KbPage {
    pub const ALL: [KbPage; 9] = [
        KbPage::Tasti,
        KbPage::Magnetici,
        KbPage::Avanzate,
        KbPage::Macro,
        KbPage::Luci,
        KbPage::Impostazioni,
        KbPage::Backup,
        KbPage::Polling,
        KbPage::Batteria,
    ];

    pub fn title(self) -> &'static str {
        match self {
            KbPage::Tasti => "Tasti",
            KbPage::Magnetici => "Magnetici",
            KbPage::Avanzate => "Avanzate tasti",
            KbPage::Macro => "Macro",
            KbPage::Luci => "Luci",
            KbPage::Impostazioni => "Impostazioni",
            KbPage::Backup => "Backup",
            KbPage::Polling => "Polling",
            KbPage::Batteria => "Batteria",
        }
    }

    /// La tastiera ha qualcosa da mostrare in questa pagina.
    pub fn visible(self, s: &KbSnapshot) -> bool {
        let error = |name: &str| s.read_errors.contains_key(name);
        match self {
            KbPage::Tasti | KbPage::Impostazioni | KbPage::Backup => true,
            KbPage::Magnetici => s.magnetic.is_some() || error("magnetic"),
            KbPage::Avanzate => s.advanced_keys.is_some() || error("advancedKeys"),
            KbPage::Macro => {
                s.macros.is_some() || s.supports("macros") || s.macro_error.is_some()
            }
            KbPage::Luci => {
                s.rgb_catalog.is_some()
                    || s.per_key_rgb.is_some()
                    || s.light_zones.is_some()
                    || s.rgb_error.is_some()
            }
            KbPage::Polling => s.supports("pollingRate") || s.polling.is_some(),
            KbPage::Batteria => {
                s.supports("battery") || s.battery.is_some() || s.battery_error.is_some()
            }
        }
    }
}

/// Dove andare dopo aver deciso cosa fare delle bozze.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leave {
    Picker,
    Quit,
}

pub struct KbUi {
    pub snapshot: KbSnapshot,
    pub page: KbPage,
    /// Scritture da passare al worker: (azione, valore).
    pub outbox: Vec<(String, Value)>,
    /// Scritture non ancora concluse.
    pub pending: u32,
    /// Ultimo esito: testo e se è andato bene.
    pub status: Option<(String, bool)>,
    pub backup_warning: Option<String>,
    /// Cartella delle impostazioni dell'app (backup e definizioni).
    pub folder: PathBuf,
    pub leaving: Option<Leave>,
    pub keys: keys::Keys,
    pub mag: magnetic::Mag,
    pub adv: advanced::Adv,
    pub macros: macros::Macros,
    pub lights: lights::Lights,
    pub prefs: settings::Prefs,
    pub backup: backup::Backup,
}

impl KbUi {
    pub fn new(snapshot: KbSnapshot, folder: PathBuf) -> Self {
        let mut kb = Self {
            keys: keys::Keys::default(),
            mag: Default::default(),
            adv: Default::default(),
            macros: Default::default(),
            lights: Default::default(),
            prefs: Default::default(),
            backup: Default::default(),
            snapshot,
            page: KbPage::Tasti,
            outbox: Vec::new(),
            pending: 0,
            status: None,
            backup_warning: None,
            folder,
            leaving: None,
        };
        kb.keys.layer = kb.snapshot.initial_layer.clone();
        kb.fix_layer();
        kb
    }

    pub fn busy(&self) -> bool {
        self.pending > 0
    }

    pub fn send(&mut self, action: &str, value: Value) {
        self.pending += 1;
        self.status = None;
        self.outbox.push((action.to_string(), value));
    }

    fn fix_layer(&mut self) {
        if !self.snapshot.layers.contains(&self.keys.layer) {
            self.keys.layer = self
                .snapshot
                .layers
                .first()
                .cloned()
                .unwrap_or_else(|| "base".into());
        }
    }

    /// Modifiche pronte ma non inviate di una pagina.
    pub fn draft_count(&self, page: KbPage) -> usize {
        match page {
            KbPage::Tasti => self.keys.drafts.values().map(|l| l.len()).sum(),
            KbPage::Magnetici => self.mag.count(),
            KbPage::Macro => usize::from(self.macros.draft.is_some()),
            KbPage::Luci => self.lights.count(),
            KbPage::Impostazioni => self.prefs.encoder.len(),
            KbPage::Avanzate => self.adv.vial.len(),
            KbPage::Backup | KbPage::Polling | KbPage::Batteria => 0,
        }
    }

    /// Pagine con modifiche che andrebbero perse lasciando la tastiera.
    pub fn unsaved(&self) -> Vec<&'static str> {
        KbPage::ALL
            .into_iter()
            .filter(|p| {
                self.draft_count(*p) > 0
                    || *p == KbPage::Impostazioni && !self.prefs.drafts.is_empty()
            })
            .map(KbPage::title)
            .collect()
    }

    pub fn apply(&mut self, page: KbPage) {
        match page {
            KbPage::Tasti => self.apply_keys(),
            KbPage::Magnetici => self.apply_magnetic(),
            KbPage::Macro => self.apply_macros(),
            KbPage::Luci => self.apply_lights(),
            KbPage::Impostazioni => self.apply_encoder(),
            KbPage::Avanzate => self.apply_vial(),
            KbPage::Backup | KbPage::Polling | KbPage::Batteria => {}
        }
    }

    pub fn discard(&mut self, page: KbPage) {
        match page {
            KbPage::Tasti => self.keys.drafts.clear(),
            KbPage::Magnetici => self.mag.discard(),
            KbPage::Macro => self.macros.draft = None,
            KbPage::Luci => self.lights.discard(),
            KbPage::Impostazioni => {
                self.prefs.encoder.clear();
                self.prefs.drafts.clear();
            }
            KbPage::Avanzate => self.adv.vial.clear(),
            KbPage::Backup | KbPage::Polling | KbPage::Batteria => {}
        }
    }

    pub fn discard_all(&mut self) {
        KbPage::ALL.into_iter().for_each(|p| self.discard(p));
    }

    /// Risposta di una scrittura riuscita.
    pub fn written(&mut self, action: &str, request: &Value, reply: &Value) {
        self.pending = self.pending.saturating_sub(1);
        if let Some(sections) = reply.as_object() {
            self.snapshot.update(sections);
        }
        // Il bundle salva un backup prima di ogni prima scrittura.
        if !matches!(
            action,
            "battery" | "polling" | "deviceInfo" | "setKeyShape" | "chooseModel" | "setDefinition"
        ) {
            self.snapshot.backup_available = true;
        }
        if let Some(warning) = reply.get("backupWarning").and_then(Value::as_str) {
            self.backup_warning = Some(warning.to_string());
        }
        let changed = match action {
            "setKeymap" => self.kept_differently(request),
            _ => Vec::new(),
        };
        let mut message = match action {
            "setKeymap" => {
                if let Some(layer) = request.get("layer").and_then(Value::as_str) {
                    self.keys.drafts.remove(layer);
                }
                "Tasti applicati alla tastiera."
            }
            "setMacros" => {
                self.macros.draft = None;
                "Macro salvate sulla tastiera."
            }
            "setMagnetic" => {
                self.mag.discard();
                "Tasti magnetici applicati."
            }
            "setRgb" | "setPerKeyRgb" | "setLightZones" => {
                self.lights.written(action, request);
                "Illuminazione applicata."
            }
            "setEncoder" => {
                self.encoder_written(request);
                "Manopola applicata."
            }
            "setAdvancedKeys" => {
                self.vial_written(request);
                "Tasti avanzati inviati."
            }
            "setSetting" => "Impostazione applicata.",
            "setPolling" => "Frequenza di polling applicata.",
            "battery" => "Batteria aggiornata.",
            "polling" => "Polling aggiornato.",
            "setProfile" => "Profilo cambiato.",
            "syncClock" => "Orologio sincronizzato.",
            "setDefinition" => "Definizione caricata.",
            "setKeyShape" => "Forma dei tasti cambiata.",
            "chooseModel" => "Modello impostato.",
            _ => "Operazione completata.",
        }
        .to_string();
        let mut ok = true;
        match action {
            "backup" => (message, ok) = self.save_backup(request, reply),
            "restore" => (message, ok) = self.restored(reply),
            _ if !changed.is_empty() => {
                message = format!(
                    "La tastiera ha salvato in modo diverso i tasti: {}. Si mostra ciò che ha.",
                    changed.join(", ")
                );
                ok = false;
            }
            _ => {}
        }
        self.status = Some((message, ok));
        self.fix_layer();
    }

    /// Scrittura fallita: si mostra lo stato vero riletto dalla tastiera.
    pub fn failed(&mut self, error: &str, snapshot: Option<KbSnapshot>) {
        self.pending = self.pending.saturating_sub(1);
        self.lights.external = None;
        match snapshot {
            Some(snapshot) => {
                self.snapshot = snapshot;
                self.status = Some((error.to_string(), false));
            }
            None => {
                self.status = Some((
                    format!("{error} Non è stato possibile rileggere la tastiera: ricollegala."),
                    false,
                ));
            }
        }
        self.fix_layer();
    }

    /// Rilettura chiesta dall'utente: le bozze restano.
    pub fn reread(&mut self, result: Result<KbSnapshot, String>) {
        self.pending = self.pending.saturating_sub(1);
        match result {
            Ok(snapshot) => {
                self.snapshot = snapshot;
                self.status = Some(("Tastiera riletta.".into(), true));
            }
            Err(error) => self.status = Some((error, false)),
        }
        self.fix_layer();
    }
}
