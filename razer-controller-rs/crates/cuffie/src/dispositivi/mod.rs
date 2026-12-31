//! Driver delle cuffie. Ogni file copre una marca ed espone `driver()`.

use crate::hid::Hid;
use crate::modello::*;

/// Interfaccia HID da aprire per una funzione. Campi a `None`: qualsiasi.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Interfaccia {
    pub usage_page: Option<u16>,
    pub usage: Option<u16>,
    pub numero: Option<i32>,
}

/// Driver di una famiglia di cuffie. È senza stato: tutto passa da `hid`.
pub trait Driver: Send + Sync {
    fn nome(&self) -> &'static str;
    fn vendor_id(&self) -> u16;
    fn product_ids(&self) -> &'static [u16];
    fn capacita(&self) -> &'static [Capacita];
    /// Funzioni di `capacita()` leggibili oltre che scrivibili.
    fn leggibili(&self) -> &'static [Capacita] {
        &[]
    }
    fn interfaccia(&self, _capacita: Capacita) -> Interfaccia {
        Interfaccia::default()
    }
    fn info_equalizzatore(&self) -> Option<InfoEqualizzatore> {
        None
    }
    fn info_parametrico(&self) -> Option<InfoParametrico> {
        None
    }
    fn preset(&self) -> Vec<Preset> {
        Vec::new()
    }
    /// Numero di preset selezionabili con `Comando::PresetEqualizzatore`.
    fn numero_preset(&self) -> u8 {
        0
    }
    /// Livelli del filtro rumore (2 = acceso/spento).
    fn livelli_filtro_rumore(&self) -> u8 {
        2
    }
    /// Minuti massimi (o valori ammessi) per lo spegnimento automatico.
    fn minuti_inattivita(&self) -> &'static [u8] {
        &[0, 1, 5, 10, 15, 30, 45, 60, 75, 90]
    }
    fn leggi(&self, _hid: &mut dyn Hid, _capacita: Capacita) -> Esito<Valore> {
        Err(Errore::NonSupportato)
    }
    fn scrivi(&self, _hid: &mut dyn Hid, _comando: &Comando) -> Esito<()> {
        Err(Errore::NonSupportato)
    }
}

/// Riscala `x` da un intervallo intero a un altro, come `map()` di HeadsetControl.
pub fn riscala(x: i32, da_min: i32, da_max: i32, a_min: i32, a_max: i32) -> i32 {
    if da_max == da_min {
        return a_min;
    }
    (x - da_min) * (a_max - a_min) / (da_max - da_min) + a_min
}

mod gruppo_a;
mod gruppo_b;

pub fn tutti() -> Vec<Box<dyn Driver>> {
    let mut elenco = gruppo_a::driver();
    elenco.extend(gruppo_b::driver());
    elenco
}
