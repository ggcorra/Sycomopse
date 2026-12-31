//! Rilevamento e avvio del server di OpenRGB. Non scarica nulla.

use crate::client::indirizzo_predefinito;
use std::ffi::OsStr;
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rilevamento {
    pub in_ascolto: bool,
    pub eseguibile: Option<PathBuf>,
    /// Messaggio da mostrare all'utente.
    pub messaggio: String,
}

pub fn in_ascolto(indirizzo: SocketAddr) -> bool {
    TcpStream::connect_timeout(&indirizzo, Duration::from_millis(500)).is_ok()
}

const NOMI: [&str; 4] = if cfg!(windows) {
    ["OpenRGB.exe", "OpenRGB.exe", "openrgb.exe", "openrgb.exe"]
} else {
    ["openrgb", "OpenRGB", "org.openrgb.OpenRGB", "OpenRGB.AppImage"]
};

/// Primo file con un nome noto nelle cartelle date.
pub fn cerca_in(cartelle: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
    cartelle
        .into_iter()
        // Una voce vuota o relativa di PATH non deve far eseguire file locali.
        .filter(|c| c.is_absolute())
        .flat_map(|c| NOMI.iter().map(move |n| c.join(n)))
        .find(|p| p.is_file())
}

fn cartelle() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    if cfg!(windows) {
        for var in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
            if let Some(base) = std::env::var_os(var) {
                v.push(Path::new(&base).join("OpenRGB"));
            }
        }
    } else {
        v.push("/var/lib/flatpak/exports/bin".into());
        v.push("/Applications/OpenRGB.app/Contents/MacOS".into());
        if let Some(casa) = std::env::var_os("HOME") {
            v.push(Path::new(&casa).join(".local/share/flatpak/exports/bin"));
        }
    }
    v
}

pub fn trova_openrgb() -> Rilevamento {
    let in_ascolto = in_ascolto(indirizzo_predefinito());
    let eseguibile = cerca_in(cartelle());
    let messaggio = match (in_ascolto, &eseguibile) {
        (true, _) => "Il server di OpenRGB è attivo.".to_string(),
        (false, Some(p)) => format!(
            "OpenRGB è installato ({}) ma il server non è attivo.",
            p.display()
        ),
        (false, None) => "OpenRGB non è installato. Installalo da openrgb.org, oppure avvialo \
                          e attiva il server nella scheda «SDK Server»."
            .to_string(),
    };
    Rilevamento { in_ascolto, eseguibile, messaggio }
}

pub fn argomenti_server(porta: u16) -> Vec<String> {
    ["--server", "--noautoconnect", "--server-port", &porta.to_string()]
        .map(String::from)
        .to_vec()
}

/// Avvia `eseguibile` come server e aspetta che risponda.
pub fn avvia(eseguibile: impl AsRef<OsStr>, porta: u16, attesa: Duration) -> Result<String, String> {
    let indirizzo = SocketAddr::from(([127, 0, 0, 1], porta));
    if in_ascolto(indirizzo) {
        return Ok("Il server di OpenRGB è già attivo.".into());
    }
    let mut figlio = Command::new(eseguibile)
        .args(argomenti_server(porta))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Impossibile avviare OpenRGB: {e}"))?;
    let fine = Instant::now() + attesa;
    loop {
        if in_ascolto(indirizzo) {
            // Il processo resta attivo; il thread ne raccoglie solo l'uscita.
            std::thread::spawn(move || figlio.wait());
            return Ok("Server di OpenRGB avviato.".into());
        }
        if let Ok(Some(stato)) = figlio.try_wait() {
            return Err(format!("OpenRGB si è chiuso subito ({stato})."));
        }
        if Instant::now() >= fine {
            std::thread::spawn(move || figlio.wait());
            return Err("OpenRGB è stato avviato ma il server non risponde ancora. \
                        Riprova tra poco."
                .into());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Avvia l'OpenRGB installato, se il server non è già attivo.
pub fn avvia_openrgb() -> Result<String, String> {
    let r = trova_openrgb();
    if r.in_ascolto {
        return Ok(r.messaggio);
    }
    match r.eseguibile {
        Some(p) => avvia(p, crate::protocollo::PORTA, Duration::from_secs(30)),
        None => Err(r.messaggio),
    }
}
