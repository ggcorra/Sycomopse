//! Parti specifiche di Windows: registro (tramite `reg.exe`) e impostazioni audio.

use crate::Dispositivo;
use std::path::PathBuf;
use std::process::Command;

pub const LINK_APO: &str = "https://sourceforge.net/projects/equalizerapo/";
const CHIAVE_APO: &str = r"HKLM\SOFTWARE\EqualizerAPO";
const CHIAVE_USCITE: &str =
    r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render";
const NOME_DISPOSITIVO: &str = "{a45c254e-df1c-4efd-8020-67d146a850e0},2";
const NOME_SCHEDA: &str = "{b3f8fa53-0004-438e-9003-51a46e139bfc},6";

fn comando(programma: &str) -> Command {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut c = Command::new(programma);
    #[cfg(windows)]
    {
        // Niente finestra di console.
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c
}

fn reg(argomenti: &[&str]) -> Option<String> {
    let esito = comando("reg")
        .arg("query")
        .args(argomenti)
        .arg("/reg:64")
        .output()
        .ok()?;
    esito
        .status
        .success()
        .then(|| String::from_utf8_lossy(&esito.stdout).into_owned())
}

/// Riga di `reg query`: `    nome    REG_xx    valore`.
fn valore(riga: &str) -> Option<(&str, &str)> {
    let (nome, resto) = riga.trim().split_once("    REG_")?;
    let (_, v) = resto.split_once("    ")?;
    Some((nome.trim(), v.trim()))
}

/// Estrae un valore dall'uscita di `reg query`.
pub fn leggi_valore(uscita: &str, nome: &str) -> Option<String> {
    uscita
        .lines()
        .filter_map(valore)
        .find(|(n, _)| n.eq_ignore_ascii_case(nome))
        .map(|(_, v)| v.to_string())
}

/// Uscite attive dall'uscita di `reg query ...\Render /s`.
pub fn leggi_uscite(uscita: &str) -> Vec<Dispositivo> {
    #[derive(Default)]
    struct Voce {
        attivo: bool,
        nome: String,
        scheda: String,
    }
    let mut voci: Vec<(String, Voce)> = Vec::new();
    let mut guid = String::new();
    for riga in uscita.lines() {
        if let Some((_, coda)) = riga.split_once(r"\Render\") {
            guid = coda.split('\\').next().unwrap_or("").trim().to_string();
            if voci.last().is_none_or(|v| v.0 != guid) {
                voci.push((guid.clone(), Voce::default()));
            }
        } else if let Some((nome, v)) = valore(riga) {
            let Some((_, voce)) = voci.iter_mut().rev().find(|x| x.0 == guid) else {
                continue;
            };
            match nome {
                "DeviceState" => voce.attivo = v == "0x1",
                NOME_DISPOSITIVO => voce.nome = v.to_string(),
                NOME_SCHEDA => voce.scheda = v.to_string(),
                _ => {}
            }
        }
    }
    voci.into_iter()
        .filter(|(_, v)| v.attivo)
        .map(|(id, v)| Dispositivo {
            nome: format!("{} ({})", v.nome, v.scheda),
            id,
            predefinito: false,
        })
        .collect()
}

/// Cartella `config` di Equalizer APO, se installato.
pub fn cartella_apo() -> Result<PathBuf, String> {
    reg(&[CHIAVE_APO, "/v", "ConfigPath"])
        .and_then(|u| leggi_valore(&u, "ConfigPath"))
        .map(PathBuf::from)
        .ok_or_else(|| {
            format!(
                "Equalizer APO non è installato. Scaricalo da {LINK_APO}, installalo, \
                 attivalo sulle tue cuffie e riavvia il computer."
            )
        })
}

pub fn dispositivi() -> Result<Vec<Dispositivo>, String> {
    reg(&[CHIAVE_USCITE, "/s"])
        .map(|u| leggi_uscite(&u))
        .ok_or_else(|| "impossibile leggere le uscite audio dal registro".into())
}

/// Apre le impostazioni audio, dove si sceglie l'audio spaziale di Windows
/// (Windows Sonic, Dolby Atmos, DTS: prodotti di terzi, non forniti da noi).
pub fn apri_impostazioni_audio() -> Result<(), String> {
    if !cfg!(windows) {
        return Err("disponibile solo su Windows".into());
    }
    comando("explorer")
        .arg("ms-settings:sound")
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("impossibile aprire le impostazioni audio: {e}"))
}
