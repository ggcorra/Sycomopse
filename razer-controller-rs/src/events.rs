//! Eventi inviati dai thread di background (hook, hotkey, registratore) alla GUI.

use serde_json::Value;
use std::sync::mpsc::Sender;

#[derive(Clone, Debug)]
pub enum AppEvent {
    ToggleAutoclicker,
    NextProfile,
    ToggleRecord,
    TogglePlay,
    PlayMacro(String),
    RecordedStep(Value),
    MacroFinished,
    /// Windows ha rifiutato gli eventi iniettati (finestra con privilegi più alti).
    InputBlocked,
    /// L'icona nell'area di notifica ha riaperto la finestra.
    TrayOpen,
    /// L'icona nell'area di notifica ha chiesto la chiusura totale.
    TrayQuit,
}

pub type AppSender = Sender<AppEvent>;
