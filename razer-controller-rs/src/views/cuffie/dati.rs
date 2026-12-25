//! Dati salvati in `audio.json`, accanto alle impostazioni dell'app.

use crate::settings::{read_json, write_atomic};
use audio::{Banda, Profilo};
use cuffie::modello::Comando;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PresetUtente {
    pub nome: String,
    pub bande: Vec<Banda>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dati {
    pub eq_attivo: bool,
    /// Bozza del profilo; `attivo` si ricava da equalizzatore e surround.
    pub profilo: Profilo,
    /// Ultimo profilo applicato con successo.
    pub applicato: Option<Profilo>,
    pub preset: Vec<PresetUtente>,
    /// Ultimi valori impostati per cuffia (`vid:pid`), uno per funzione.
    pub cuffie: BTreeMap<String, Vec<Comando>>,
}

impl Dati {
    pub fn ricorda(&mut self, cuffia: &str, comando: Comando) {
        let elenco = self.cuffie.entry(cuffia.to_string()).or_default();
        elenco.retain(|c| c.capacita() != comando.capacita());
        elenco.push(comando);
    }
}

pub fn percorso_predefinito() -> PathBuf {
    crate::settings::default_config_path().with_file_name("audio.json")
}

/// Un file illeggibile viene messo da parte e si riparte dai valori iniziali.
pub fn leggi(percorso: &Path) -> Dati {
    let letto =
        read_json(percorso).and_then(|v| serde_json::from_value(v).map_err(io::Error::from));
    match letto {
        Ok(dati) => dati,
        Err(e) => {
            if e.kind() != io::ErrorKind::NotFound {
                eprintln!("[Audio] audio.json non leggibile ({e}): ne conservo una copia.");
                let mut copia = percorso.as_os_str().to_os_string();
                copia.push(".corrotto");
                let _ = fs::copy(percorso, copia);
            }
            Dati::default()
        }
    }
}

pub fn scrivi(percorso: &Path, dati: &Dati) -> io::Result<()> {
    if let Some(cartella) = percorso.parent() {
        fs::create_dir_all(cartella)?;
    }
    write_atomic(percorso, &serde_json::to_value(dati)?)
}
