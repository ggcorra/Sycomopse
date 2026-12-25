//! Equalizzatore di sistema e surround 7.1 virtuale (HRTF sintetica) per
//! qualsiasi cuffia, anche senza driver HID.
//!
//! Linux usa PipeWire, Windows usa Equalizer APO.

pub mod apo;
pub mod biquad;
pub mod hrir;
pub mod linux;
pub mod modello;
pub mod pipewire;
pub mod wav;
pub mod windows;

pub use modello::{grafico_10, preset, Banda, Profilo, Surround, TipoFiltro, PRESET};
pub use windows::apri_impostazioni_audio;

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Dispositivo {
    /// Valore da mettere in `Profilo::dispositivo`.
    pub id: String,
    pub nome: String,
    pub predefinito: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct StatoAudio {
    pub motore: String,
    pub disponibile: bool,
    pub messaggio: String,
    /// Requisiti e limiti da mostrare all'utente.
    pub note: Vec<String>,
}

fn stato_di(motore: &str, esito: Result<(), String>, note: &[&str]) -> StatoAudio {
    StatoAudio {
        motore: motore.into(),
        disponibile: esito.is_ok(),
        messaggio: esito.err().unwrap_or_else(|| "Pronto.".into()),
        note: note.iter().map(|n| n.to_string()).collect(),
    }
}

pub fn stato() -> StatoAudio {
    if cfg!(windows) {
        stato_di(
            "Equalizer APO",
            windows::cartella_apo().map(|_| ()),
            &[
                "Equalizer APO deve essere attivato sull'uscita scelta (Device Selector), poi va riavviato il computer.",
                "Per il surround l'uscita deve essere configurata come 7.1 in Windows (Pannello di controllo, Audio, Configura): \
                 se le cuffie offrono solo stereo serve un dispositivo virtuale 7.1, altrimenti resta attivo il solo equalizzatore.",
                "Il surround funziona a 44,1 o 48 kHz.",
                "Windows Sonic, Dolby Atmos e DTS si scelgono nelle impostazioni audio di Windows: non usarli insieme al nostro surround.",
            ],
        )
    } else if cfg!(target_os = "linux") {
        stato_di(
            "PipeWire",
            linux::controlla(),
            &[
                "La scheda virtuale diventa l'uscita predefinita; disattivando si ripristina quella di prima.",
                "Per il surround scegli 7.1 nel gioco o nel lettore.",
                "Senza systemd il filtro non riparte da solo al prossimo accesso.",
            ],
        )
    } else {
        stato_di(
            "nessuno",
            Err("sistema operativo non supportato".into()),
            &[],
        )
    }
}

pub fn dispositivi() -> Result<Vec<Dispositivo>, String> {
    if cfg!(windows) {
        windows::dispositivi()
    } else if cfg!(target_os = "linux") {
        linux::dispositivi()
    } else {
        Err("sistema operativo non supportato".into())
    }
}

/// Applica il profilo; con `attivo = false` equivale a [`disattiva`].
pub fn applica(p: &Profilo) -> Result<(), String> {
    p.valida()?;
    if !p.attivo {
        disattiva()
    } else if cfg!(windows) {
        apo::applica_in(&windows::cartella_apo()?, p)
    } else if cfg!(target_os = "linux") {
        linux::applica(&linux::cartella()?, p)
    } else {
        Err("sistema operativo non supportato".into())
    }
}

/// Toglie tutto ciò che abbiamo aggiunto.
pub fn disattiva() -> Result<(), String> {
    if cfg!(windows) {
        apo::disattiva_in(&windows::cartella_apo()?)
    } else if cfg!(target_os = "linux") {
        linux::disattiva(&linux::cartella()?)
    } else {
        Ok(())
    }
}
