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
    /// Gli input iniettati non sono stati accettati (finestra con privilegi più
    /// alti su Windows, permessi su uinput/input su Linux).
    InputBlocked,
    /// L'icona nell'area di notifica ha chiesto la chiusura totale.
    TrayQuit,
}

pub type AppSender = Sender<AppEvent>;
