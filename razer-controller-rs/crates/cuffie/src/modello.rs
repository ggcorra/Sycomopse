//! Modello comune delle cuffie: capacità, comandi e stato.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Funzioni che una cuffia può esporre (stessi nomi di HeadsetControl).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Capacita {
    /// Ritorno della propria voce, 0-128.
    Sidetone,
    Batteria,
    SuonoNotifica,
    Luci,
    ColoreLuci,
    /// Spegnimento automatico in minuti (0 = mai).
    TempoInattivita,
    /// Bilanciamento gioco/chat letto dalla rotella, 0-128 (64 = centro).
    Chatmix,
    MessaggiVocali,
    RuotaPerMuto,
    PresetEqualizzatore,
    Equalizzatore,
    EqualizzatoreParametrico,
    LuminositaLedMuto,
    /// Volume del microfono, 0-128.
    VolumeMicrofono,
    LimitatoreVolume,
    BluetoothAllAccensione,
    VolumeChiamataBluetooth,
    /// Filtro del rumore del microfono.
    FiltroRumore,
    /// Cancellazione attiva: 0 spenta, 1 ANC, 2 ambiente.
    Anc,
    /// 0 spenta, 1 ANC, 2 ambiente, 3 ultima usata.
    AncAllAvvio,
    AncModalitaPulsante,
    MicrofonoCollegato,
    MicrofonoMuto,
    /// Volume della cuffia, 0-128.
    VolumeCuffia,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TipoFiltro {
    LowShelf,
    LowPass,
    #[default]
    Peaking,
    HighPass,
    HighShelf,
    Notch,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BandaParametrica {
    pub frequenza: f32,
    pub guadagno: f32,
    pub q: f32,
    pub tipo: TipoFiltro,
}

/// Comando di scrittura. Ogni variante corrisponde a una `Capacita`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Comando {
    Sidetone(u8),
    SuonoNotifica(u8),
    Luci(bool),
    ColoreLuci { r: u8, g: u8, b: u8 },
    TempoInattivita(u8),
    MessaggiVocali(bool),
    RuotaPerMuto(bool),
    PresetEqualizzatore(u8),
    Equalizzatore(Vec<f32>),
    EqualizzatoreParametrico(Vec<BandaParametrica>),
    LuminositaLedMuto(u8),
    VolumeMicrofono(u8),
    LimitatoreVolume(bool),
    BluetoothAllAccensione(bool),
    VolumeChiamataBluetooth(u8),
    FiltroRumore(u8),
    Anc(u8),
    AncAllAvvio(u8),
    AncModalitaPulsante { spenta: bool, anc: bool, ambiente: bool },
    VolumeCuffia(u8),
}

impl Comando {
    pub fn capacita(&self) -> Capacita {
        match self {
            Comando::Sidetone(_) => Capacita::Sidetone,
            Comando::SuonoNotifica(_) => Capacita::SuonoNotifica,
            Comando::Luci(_) => Capacita::Luci,
            Comando::ColoreLuci { .. } => Capacita::ColoreLuci,
            Comando::TempoInattivita(_) => Capacita::TempoInattivita,
            Comando::MessaggiVocali(_) => Capacita::MessaggiVocali,
            Comando::RuotaPerMuto(_) => Capacita::RuotaPerMuto,
            Comando::PresetEqualizzatore(_) => Capacita::PresetEqualizzatore,
            Comando::Equalizzatore(_) => Capacita::Equalizzatore,
            Comando::EqualizzatoreParametrico(_) => Capacita::EqualizzatoreParametrico,
            Comando::LuminositaLedMuto(_) => Capacita::LuminositaLedMuto,
            Comando::VolumeMicrofono(_) => Capacita::VolumeMicrofono,
            Comando::LimitatoreVolume(_) => Capacita::LimitatoreVolume,
            Comando::BluetoothAllAccensione(_) => Capacita::BluetoothAllAccensione,
            Comando::VolumeChiamataBluetooth(_) => Capacita::VolumeChiamataBluetooth,
            Comando::FiltroRumore(_) => Capacita::FiltroRumore,
            Comando::Anc(_) => Capacita::Anc,
            Comando::AncAllAvvio(_) => Capacita::AncAllAvvio,
            Comando::AncModalitaPulsante { .. } => Capacita::AncModalitaPulsante,
            Comando::VolumeCuffia(_) => Capacita::VolumeCuffia,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StatoBatteria {
    InUso,
    InCarica,
    /// La cuffia è spenta o non collegata al ricevitore.
    NonDisponibile,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Batteria {
    /// Percentuale; `None` se la cuffia non la comunica (per esempio in carica).
    pub livello: Option<u8>,
    pub stato: StatoBatteria,
}

/// Valore letto dalla cuffia.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Valore {
    Batteria(Batteria),
    Numero(i32),
    Attivo(bool),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InfoEqualizzatore {
    pub bande: usize,
    pub base: f32,
    pub passo: f32,
    pub min: f32,
    pub max: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InfoParametrico {
    pub bande: usize,
    pub guadagno_base: f32,
    pub guadagno_passo: f32,
    pub guadagno_min: f32,
    pub guadagno_max: f32,
    pub q_min: f32,
    pub q_max: f32,
    pub freq_min: f32,
    pub freq_max: f32,
    pub filtri: Vec<TipoFiltro>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    pub nome: String,
    pub valori: Vec<f32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Errore {
    Hid(String),
    /// Nessuna risposta: di solito la cuffia è spenta.
    Timeout,
    NonSupportato,
    ValoreNonValido(String),
    Protocollo(String),
}

impl fmt::Display for Errore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Errore::Hid(testo) => write!(f, "Errore HID: {testo}"),
            Errore::Timeout => write!(f, "La cuffia non risponde: controlla che sia accesa"),
            Errore::NonSupportato => write!(f, "Funzione non supportata da questa cuffia"),
            Errore::ValoreNonValido(testo) => write!(f, "Valore non valido: {testo}"),
            Errore::Protocollo(testo) => write!(f, "Risposta inattesa: {testo}"),
        }
    }
}

impl std::error::Error for Errore {}

pub type Esito<T> = Result<T, Errore>;
