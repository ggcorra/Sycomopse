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
}

pub type AppSender = Sender<AppEvent>;
