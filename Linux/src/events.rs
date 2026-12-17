//! Eventi inviati dai thread di background (hook, hotkey, registratore) alla GUI.

use serde_json::Value;
use std::sync::mpsc::Sender;

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub enum AppEvent {
    ToggleAutoclicker,
    NextProfile,
    ToggleRecord,
    TogglePlay,
    PlayMacro(String),
    RecordedStep(Value),
    MacroFinished,
    /// Gli input iniettati non sono stati accettati (permessi su uinput/input).
    InputBlocked,
    /// Chiusura totale richiesta dall'icona di notifica.
    TrayQuit,
}

pub type AppSender = Sender<AppEvent>;
