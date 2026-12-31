//! Profilo audio: quello che la UI modifica e salva.

use serde::{Deserialize, Serialize};

/// Frequenze dell'equalizzatore grafico a 10 bande.
pub const FREQUENZE_10: [f64; 10] = [
    31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];
/// Q di una banda larga un'ottava.
pub const Q_OTTAVA: f64 = 1.41;
pub const MAX_BANDE: usize = 32;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TipoFiltro {
    #[default]
    Picco,
    ScaffaleBasso,
    ScaffaleAlto,
    PassaBasso,
    PassaAlto,
    Notch,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Banda {
    pub frequenza: f64,
    pub guadagno_db: f64,
    pub q: f64,
    pub tipo: TipoFiltro,
}

impl Default for Banda {
    fn default() -> Self {
        Banda {
            frequenza: 1000.0,
            guadagno_db: 0.0,
            q: Q_OTTAVA,
            tipo: TipoFiltro::Picco,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Surround {
    pub attivo: bool,
    /// 0 = solo downmix stereo, 100 = tutto HRTF.
    pub intensita: u8,
    /// Ampiezza della stanza simulata: 0 = senza riflessioni, 100 = sala grande.
    pub ampiezza_stanza: u8,
    /// Angolo dei canali laterali in gradi (90-110).
    pub angolo_laterali: f64,
    /// Angolo dei canali posteriori in gradi (135-150).
    pub angolo_posteriori: f64,
}

impl Default for Surround {
    fn default() -> Self {
        Surround {
            attivo: false,
            intensita: 70,
            ampiezza_stanza: 20,
            angolo_laterali: 100.0,
            angolo_posteriori: 142.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profilo {
    pub attivo: bool,
    /// Preamplificazione manuale. Con `preamp_auto` è un massimo.
    pub preamp_db: f64,
    /// Abbassa il volume quanto basta perché l'equalizzatore non distorca.
    pub preamp_auto: bool,
    pub bande: Vec<Banda>,
    pub surround: Surround,
    /// Uscita di destinazione (`Dispositivo::id`); `None` = quella predefinita.
    pub dispositivo: Option<String>,
}

impl Default for Profilo {
    fn default() -> Self {
        Profilo {
            attivo: false,
            preamp_db: 0.0,
            preamp_auto: true,
            bande: grafico_10([0.0; 10]),
            surround: Surround::default(),
            dispositivo: None,
        }
    }
}

/// Equalizzatore grafico a 10 bande con i guadagni dati (dB).
pub fn grafico_10(guadagni: [f64; 10]) -> Vec<Banda> {
    FREQUENZE_10
        .iter()
        .zip(guadagni)
        .map(|(&frequenza, guadagno_db)| Banda {
            frequenza,
            guadagno_db,
            ..Banda::default()
        })
        .collect()
}

/// Preset incorporati: nome e guadagni delle 10 bande.
pub const PRESET: [(&str, [f64; 10]); 6] = [
    ("Piatto", [0.0; 10]),
    ("Bassi", [6.0, 5.0, 4.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    (
        "Voce",
        [-4.0, -3.0, -2.0, 0.0, 2.0, 4.0, 4.0, 2.0, 0.0, -1.0],
    ),
    (
        "Passi/FPS",
        [-6.0, -5.0, -3.0, -2.0, 0.0, 2.0, 5.0, 6.0, 3.0, 0.0],
    ),
    (
        "Musica",
        [3.0, 2.0, 1.0, 0.0, -1.0, 0.0, 1.0, 2.0, 3.0, 2.0],
    ),
    ("Film", [5.0, 4.0, 2.0, 0.0, -1.0, 1.0, 2.0, 2.0, 2.0, 1.0]),
];

pub fn preset(nome: &str) -> Option<Vec<Banda>> {
    PRESET
        .iter()
        .find(|(n, _)| *n == nome)
        .map(|(_, g)| grafico_10(*g))
}

fn tra(nome: &str, v: f64, min: f64, max: f64) -> Result<(), String> {
    // `contains` è falso anche per NaN e infinito.
    if (min..=max).contains(&v) {
        Ok(())
    } else {
        Err(format!("{nome} fuori intervallo ({min}..{max}): {v}"))
    }
}

impl Profilo {
    pub fn valida(&self) -> Result<(), String> {
        tra("preamplificazione (dB)", self.preamp_db, -30.0, 12.0)?;
        if self.bande.len() > MAX_BANDE {
            return Err(format!("troppe bande (massimo {MAX_BANDE})"));
        }
        for b in &self.bande {
            tra("frequenza (Hz)", b.frequenza, 20.0, 20000.0)?;
            tra("guadagno (dB)", b.guadagno_db, -24.0, 24.0)?;
            tra("Q", b.q, 0.1, 20.0)?;
        }
        let s = &self.surround;
        tra("intensità", s.intensita.into(), 0.0, 100.0)?;
        tra("ampiezza stanza", s.ampiezza_stanza.into(), 0.0, 100.0)?;
        tra("angolo laterali", s.angolo_laterali, 90.0, 110.0)?;
        tra("angolo posteriori", s.angolo_posteriori, 135.0, 150.0)?;
        if let Some(d) = &self.dispositivo {
            // Il nome finisce nei file di configurazione: niente caratteri che li alterino.
            if d.is_empty() || d.chars().any(|c| c.is_control() || "\"\\;#".contains(c)) {
                return Err("nome del dispositivo non valido".into());
            }
        }
        Ok(())
    }
}
