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
}

pub type AppSender = Sender<AppEvent>;
