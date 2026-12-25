//! Dati delle periferiche RGB, come descritti dal server.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Colore {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Colore {
    pub const NERO: Colore = Colore::nuovo(0, 0, 0);

    pub const fn nuovo(r: u8, g: u8, b: u8) -> Self {
        Colore { r, g, b }
    }

    /// Dal formato di OpenRGB, `0x00BBGGRR`.
    pub fn da_rgbcolor(v: u32) -> Self {
        Colore::nuovo(v as u8, (v >> 8) as u8, (v >> 16) as u8)
    }

    pub fn in_rgbcolor(self) -> u32 {
        u32::from(self.r) | u32::from(self.g) << 8 | u32::from(self.b) << 16
    }

    /// Moltiplica l'intensità (0.0 - 1.0).
    pub fn scala(self, f: f32) -> Self {
        let f = if f.is_finite() { f.clamp(0.0, 1.0) } else { 0.0 };
        let c = |v: u8| (f32::from(v) * f).round() as u8;
        Colore::nuovo(c(self.r), c(self.g), c(self.b))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TipoDispositivo {
    SchedaMadre,
    Ram,
    Gpu,
    Dissipatore,
    StrisciaLed,
    Tastiera,
    Mouse,
    Tappetino,
    Cuffie,
    SupportoCuffie,
    Gamepad,
    Lampada,
    Altoparlante,
    Virtuale,
    Archiviazione,
    Case,
    Microfono,
    Accessorio,
    Tastierino,
    Portatile,
    Monitor,
    Sconosciuto,
}

impl TipoDispositivo {
    pub fn da_codice(v: i32) -> Self {
        use TipoDispositivo::*;
        const TUTTI: [TipoDispositivo; 21] = [
            SchedaMadre, Ram, Gpu, Dissipatore, StrisciaLed, Tastiera, Mouse, Tappetino, Cuffie,
            SupportoCuffie, Gamepad, Lampada, Altoparlante, Virtuale, Archiviazione, Case,
            Microfono, Accessorio, Tastierino, Portatile, Monitor,
        ];
        usize::try_from(v)
            .ok()
            .and_then(|i| TUTTI.get(i).copied())
            .unwrap_or(Sconosciuto)
    }

    pub fn nome(self) -> &'static str {
        use TipoDispositivo::*;
        match self {
            SchedaMadre => "Scheda madre",
            Ram => "RAM",
            Gpu => "Scheda video",
            Dissipatore => "Dissipatore",
            StrisciaLed => "Striscia LED",
            Tastiera => "Tastiera",
            Mouse => "Mouse",
            Tappetino => "Tappetino",
            Cuffie => "Cuffie",
            SupportoCuffie => "Supporto cuffie",
            Gamepad => "Gamepad",
            Lampada => "Lampada",
            Altoparlante => "Altoparlante",
            Virtuale => "Dispositivo virtuale",
            Archiviazione => "Archiviazione",
            Case => "Case",
            Microfono => "Microfono",
            Accessorio => "Accessorio",
            Tastierino => "Tastierino",
            Portatile => "Portatile",
            Monitor => "Monitor",
            Sconosciuto => "Sconosciuto",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TipoZona {
    Singola,
    Lineare,
    Matrice,
    Anello,
    MatriceAnelloX,
    MatriceAnelloY,
    Segmentata,
    Sconosciuta,
}

impl TipoZona {
    pub fn da_codice(v: i32) -> Self {
        use TipoZona::*;
        match v {
            0 => Singola,
            1 => Lineare,
            2 => Matrice,
            3 => Anello,
            4 => MatriceAnelloX,
            5 => MatriceAnelloY,
            6 => Segmentata,
            _ => Sconosciuta,
        }
    }
}

/// Bit di `Modalita::flag`.
pub mod flag_modalita {
    pub const VELOCITA: u32 = 1 << 0;
    pub const DIREZIONE_SD: u32 = 1 << 1;
    pub const DIREZIONE_AB: u32 = 1 << 2;
    pub const DIREZIONE_OV: u32 = 1 << 3;
    pub const LUMINOSITA: u32 = 1 << 4;
    pub const COLORE_PER_LED: u32 = 1 << 5;
    pub const COLORE_DELLA_MODALITA: u32 = 1 << 6;
    pub const COLORE_CASUALE: u32 = 1 << 7;
    pub const SALVATAGGIO_MANUALE: u32 = 1 << 8;
    pub const SALVATAGGIO_AUTOMATICO: u32 = 1 << 9;
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Modalita {
    pub nome: String,
    /// Valore interno del server (solo protocollo < 6): va rimandato invariato.
    pub valore: i32,
    pub flag: u32,
    pub velocita_min: u32,
    pub velocita_max: u32,
    pub luminosita_min: u32,
    pub luminosita_max: u32,
    pub colori_min: u32,
    pub colori_max: u32,
    pub velocita: u32,
    pub luminosita: u32,
    pub direzione: u32,
    /// 0 nessuno, 1 per LED, 2 della modalità, 3 casuale.
    pub modo_colore: u32,
    pub colori: Vec<Colore>,
}

impl Modalita {
    pub fn ha(&self, bit: u32) -> bool {
        self.flag & bit != 0
    }
}

/// Disposizione fisica dei LED di una zona; `0xFFFF_FFFF` = posto vuoto.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Matrice {
    pub altezza: u32,
    pub larghezza: u32,
    pub mappa: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Segmento {
    pub nome: String,
    pub tipo: TipoZona,
    pub inizio: u32,
    pub num_led: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Zona {
    pub nome: String,
    pub tipo: TipoZona,
    pub led_min: u32,
    pub led_max: u32,
    pub num_led: u32,
    pub matrice: Option<Matrice>,
    pub segmenti: Vec<Segmento>,
    pub flag: u32,
}

impl Zona {
    pub fn ridimensionabile(&self) -> bool {
        self.led_min != self.led_max
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Led {
    pub nome: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dispositivo {
    /// Posizione nell'elenco: è il numero da passare ai metodi di `Client`.
    pub indice: u32,
    /// Identificativo sul filo (dal protocollo 6 è diverso dall'indice).
    pub id: u32,
    pub nome: String,
    pub produttore: String,
    pub descrizione: String,
    pub versione: String,
    pub seriale: String,
    pub posizione: String,
    pub tipo: TipoDispositivo,
    pub modalita: Vec<Modalita>,
    pub modalita_attiva: i32,
    pub zone: Vec<Zona>,
    pub led: Vec<Led>,
    pub colori: Vec<Colore>,
    pub flag: u32,
}
