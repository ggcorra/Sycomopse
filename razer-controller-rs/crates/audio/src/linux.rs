//! Motore PipeWire: un processo `pipewire` dedicato che ospita solo il nostro
//! filtro. Il server audio dell'utente non viene mai riavviato.
//!
//! Con systemd si usa un'unità utente nostra (riparte all'accesso), altrimenti
//! un processo figlio.

use crate::pipewire::{self, NODO};
use crate::{hrir, wav, Dispositivo, Profilo};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const UNITA: &str = "mouse-control-center-audio.service";
const CHIAVE: &str = "default.configured.audio.sink";
const MANCA: &str = "PipeWire non trovato o non in esecuzione. Installa PipeWire 1.0 o \
successivo (pacchetti «pipewire» e «pipewire-bin») e riavvia la sessione.";

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Salvato {
    predefinito_precedente: Option<String>,
    uscita: Option<String>,
    pid: Option<u32>,
}

fn cartella_config() -> Result<PathBuf, String> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".config")))
        .ok_or_else(|| "cartella di configurazione non trovata (HOME non impostata)".into())
}

/// Cartella dei nostri file.
pub fn cartella() -> Result<PathBuf, String> {
    Ok(cartella_config()?.join("mouse-control-center/audio"))
}

fn esegui(programma: &str, argomenti: &[&str]) -> Result<String, String> {
    let esito = Command::new(programma)
        .args(argomenti)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("{programma}: {e}"))?;
    if !esito.status.success() {
        let errore = String::from_utf8_lossy(&esito.stderr);
        return Err(format!("{programma}: {}", errore.trim()));
    }
    Ok(String::from_utf8_lossy(&esito.stdout).into_owned())
}

fn dump() -> Result<String, String> {
    esegui("pw-dump", &[]).map_err(|e| format!("{MANCA} ({e})"))
}

/// Verifica che il server risponda.
pub fn controlla() -> Result<(), String> {
    dump().map(|_| ())
}

pub fn dispositivi() -> Result<Vec<Dispositivo>, String> {
    pipewire::uscite(&dump()?)
}

/// Scrive HRIR (se serve) e configurazione in `base`; ritorna il file di configurazione.
pub fn scrivi_config(base: &Path, p: &Profilo, uscita: &str) -> Result<PathBuf, String> {
    let errore = |e: std::io::Error| format!("impossibile scrivere in {}: {e}", base.display());
    fs::create_dir_all(base).map_err(errore)?;
    let mut file = Vec::new();
    if p.surround.attivo {
        for (nome, rate) in pipewire::nomi_hrir()
            .iter()
            .zip(hrir::FREQUENZE_CAMPIONAMENTO)
        {
            let percorso = base.join(nome);
            let ir = hrir::genera(&p.surround, rate);
            fs::write(&percorso, wav::codifica(&ir, rate, wav::Formato::Float32))
                .map_err(errore)?;
            file.push(percorso.to_string_lossy().into_owned());
        }
    }
    let conf = base.join("filtro.conf");
    fs::write(&conf, pipewire::configurazione(p, uscita, &file)).map_err(errore)?;
    Ok(conf)
}

fn leggi_salvato(base: &Path) -> Salvato {
    fs::read_to_string(base.join("stato.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn salva(base: &Path, s: &Salvato) -> Result<(), String> {
    let testo = serde_json::to_string(s).map_err(|e| e.to_string())?;
    fs::write(base.join("stato.json"), testo).map_err(|e| e.to_string())
}

fn systemd() -> bool {
    esegui("systemctl", &["--user", "show-environment"]).is_ok()
}

/// Testo dell'unità systemd per il file di configurazione dato.
pub fn unita(conf: &Path) -> String {
    let conf = conf
        .to_string_lossy()
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('%', "%%")
        .replace('$', "$$");
    format!(
        "[Unit]\nDescription=Mouse Control Center: equalizzatore e surround\n\
         After=pipewire.service wireplumber.service\nBindsTo=pipewire.service\n\n\
         [Service]\nExecStart=/usr/bin/env pipewire -c \"{conf}\"\nRestart=on-failure\n\n\
         [Install]\nWantedBy=pipewire.service\n"
    )
}

/// Ferma solo il nostro processo: l'unità, o il figlio riconosciuto dalla sua riga di comando.
fn ferma(base: &Path, salvato: &mut Salvato) -> Result<(), String> {
    let file_unita = cartella_config()?.join("systemd/user").join(UNITA);
    if file_unita.exists() {
        let _ = esegui("systemctl", &["--user", "disable", "--now", UNITA]);
        fs::remove_file(&file_unita).map_err(|e| e.to_string())?;
        let _ = esegui("systemctl", &["--user", "daemon-reload"]);
    }
    if let Some(pid) = salvato.pid.take() {
        let conf = base.join("filtro.conf");
        let riga = fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
        if riga
            .split(|&b| b == 0)
            .any(|a| a == conf.as_os_str().as_encoded_bytes())
        {
            esegui("kill", &[&pid.to_string()])?;
            // Aspetta che il nodo sparisca prima di avviarne uno nuovo.
            let inizio = Instant::now();
            while Path::new(&format!("/proc/{pid}")).exists()
                && inizio.elapsed() < Duration::from_secs(2)
            {
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }
    Ok(())
}

fn avvia(conf: &Path, salvato: &mut Salvato) -> Result<(), String> {
    if systemd() {
        let cartella = cartella_config()?.join("systemd/user");
        fs::create_dir_all(&cartella).map_err(|e| e.to_string())?;
        fs::write(cartella.join(UNITA), unita(conf)).map_err(|e| e.to_string())?;
        esegui("systemctl", &["--user", "daemon-reload"])?;
        esegui("systemctl", &["--user", "enable", UNITA])?;
        esegui("systemctl", &["--user", "restart", UNITA])?;
    } else {
        let mut figlio = Command::new("pipewire")
            .arg("-c")
            .arg(conf)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("{MANCA} ({e})"))?;
        salvato.pid = Some(figlio.id());
        // Raccoglie il processo quando termina, per non lasciare zombie.
        std::thread::spawn(move || figlio.wait());
    }
    Ok(())
}

fn imposta_predefinito(nome: Option<&str>) -> Result<(), String> {
    match nome {
        Some(n) => {
            let valore = serde_json::json!({ "name": n }).to_string();
            esegui("pw-metadata", &["0", CHIAVE, &valore, "Spa:String:JSON"])
        }
        None => esegui("pw-metadata", &["-d", "0", CHIAVE]),
    }
    .map(|_| ())
}

fn attendi_nodo() -> Result<(), String> {
    let inizio = Instant::now();
    while inizio.elapsed() < Duration::from_secs(5) {
        if pipewire::nodo_presente(&dump()?) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    Err("il filtro audio non è partito: serve PipeWire 1.0 o successivo".into())
}

pub fn applica(base: &Path, p: &Profilo) -> Result<(), String> {
    let testo = dump()?;
    let uscite = pipewire::uscite(&testo)?;
    let mut salvato = leggi_salvato(base);
    // Il predefinito da ripristinare è l'ultimo che non sia la nostra scheda.
    let attuale = pipewire::metadato_predefinito(&testo, CHIAVE);
    if attuale.as_deref() != Some(NODO) {
        salvato.predefinito_precedente = attuale;
    }
    let esiste = |n: &String| uscite.iter().any(|d| &d.id == n);
    let uscita = p
        .dispositivo
        .clone()
        .or_else(|| uscite.iter().find(|d| d.predefinito).map(|d| d.id.clone()))
        .or_else(|| salvato.predefinito_precedente.clone().filter(esiste))
        .or_else(|| salvato.uscita.clone().filter(esiste))
        .or_else(|| uscite.first().map(|d| d.id.clone()))
        .ok_or("nessuna uscita audio trovata")?;
    if !esiste(&uscita) {
        return Err(format!("l'uscita «{uscita}» non è collegata"));
    }
    ferma(base, &mut salvato)?;
    let conf = scrivi_config(base, p, &uscita)?;
    salvato.uscita = Some(uscita);
    let esito = avvia(&conf, &mut salvato)
        .and_then(|()| salva(base, &salvato))
        .and_then(|()| attendi_nodo())
        .and_then(|()| imposta_predefinito(Some(NODO)));
    if esito.is_err() {
        let _ = salva(base, &salvato);
        let _ = disattiva(base);
    }
    esito
}

pub fn disattiva(base: &Path) -> Result<(), String> {
    if !base.exists() {
        return Ok(());
    }
    let mut salvato = leggi_salvato(base);
    let nostro = dump()
        .ok()
        .and_then(|t| pipewire::metadato_predefinito(&t, CHIAVE))
        .as_deref()
        == Some(NODO);
    ferma(base, &mut salvato)?;
    if nostro {
        imposta_predefinito(salvato.predefinito_precedente.as_deref())?;
    }
    for nome in pipewire::nomi_hrir()
        .iter()
        .map(String::as_str)
        .chain(["filtro.conf", "stato.json"])
    {
        match fs::remove_file(base.join(nome)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.to_string()),
            _ => {}
        }
    }
    Ok(())
}
