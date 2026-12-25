//! Configurazione di Equalizer APO: testo (funzioni pure) e file nella sua cartella.

use crate::biquad::agisce;
use crate::hrir::{self, CANALI};
use crate::modello::{Profilo, TipoFiltro};
use crate::wav;
use std::fmt::Write;
use std::fs;
use std::path::Path;

pub const NOSTRO: &str = "MouseControlCenter.txt";
pub const BACKUP: &str = "config.txt.mcc-backup";
const INCLUDE: &str = "Include: MouseControlCenter.txt";
const BOM: &[u8] = b"\xef\xbb\xbf";

fn filtri(p: &Profilo, out: &mut String) {
    let _ = writeln!(out, "Preamp: {:.2} dB", p.preamp_effettivo());
    for (i, b) in p.bande.iter().filter(|b| agisce(b)).enumerate() {
        let (tipo, con_guadagno) = match b.tipo {
            TipoFiltro::Picco => ("PK", true),
            TipoFiltro::ScaffaleBasso => ("LSC", true),
            TipoFiltro::ScaffaleAlto => ("HSC", true),
            TipoFiltro::PassaBasso => ("LPQ", false),
            TipoFiltro::PassaAlto => ("HPQ", false),
            TipoFiltro::Notch => ("NO", false),
        };
        let guadagno = if con_guadagno {
            format!(" Gain {:.2} dB", b.guadagno_db)
        } else {
            String::new()
        };
        let _ = writeln!(
            out,
            "Filter {}: ON {tipo} Fc {:.2} Hz{guadagno} Q {:.3}",
            i + 1,
            b.frequenza,
            b.q
        );
    }
}

/// Surround: ogni canale viene sdoppiato in due canali virtuali (uno per
/// orecchio), convoluti col WAV a 16 canali e risommati su L e R.
fn surround(out: &mut String, hrir: &str) {
    let apo = |c: &'static str| match c {
        "FL" => "L",
        "FR" => "R",
        "FC" => "C",
        altro => altro,
    };
    let virtuali: Vec<(String, &str, &str)> = CANALI
        .iter()
        .flat_map(|&c| ["L", "R"].map(|o| (format!("V{c}{o}"), c, o)))
        .collect();
    out.push_str("If: inputChannelCount >= 8\n");
    out.push_str("Copy:");
    for (v, c, _) in &virtuali {
        let _ = write!(out, " {v}={}", apo(c));
    }
    let nomi: Vec<&str> = virtuali.iter().map(|v| v.0.as_str()).collect();
    let _ = writeln!(out, "\nChannel: {}\nConvolution: {hrir}", nomi.join(" "));
    out.push_str("Channel: all\nCopy:");
    for orecchio in ["L", "R"] {
        let somma: Vec<&str> = virtuali
            .iter()
            .filter(|v| v.2 == orecchio)
            .map(|v| v.0.as_str())
            .collect();
        let _ = write!(out, " {orecchio}={}", somma.join("+"));
    }
    out.push_str(" C=0.0 LFE=0.0 RL=0.0 RR=0.0 SL=0.0 SR=0.0\nEndIf:\n");
}

/// Contenuto di `MouseControlCenter.txt`.
pub fn testo(p: &Profilo) -> String {
    let mut out = String::from("# Generato da Mouse Control Center: non modificare.\n");
    if let Some(d) = &p.dispositivo {
        let _ = writeln!(out, "Device: {d}");
    }
    out.push_str("Channel: all\n");
    // Il surround a 44,1/48 kHz soltanto: altrove si lascia l'audio com'è.
    if p.surround.attivo {
        for (nome, rate) in crate::pipewire::nomi_hrir()
            .iter()
            .zip(hrir::FREQUENZE_CAMPIONAMENTO)
        {
            let _ = writeln!(out, "If: sampleRate == {rate}");
            surround(&mut out, nome);
            out.push_str("EndIf:\n");
        }
    }
    filtri(p, &mut out);
    // Le righe dell'utente dopo il nostro Include partono senza selezioni.
    out.push_str("Device: all\nChannel: all\n");
    out
}

fn e_include(riga: &[u8]) -> bool {
    riga.trim_ascii().eq_ignore_ascii_case(INCLUDE.as_bytes())
}

/// Aggiunge (in testa) il nostro Include; non cambia nulla se c'è già.
pub fn aggiungi_include(config: &[u8]) -> Vec<u8> {
    let (bom, resto) = match config.strip_prefix(BOM) {
        Some(r) => (BOM, r),
        None => (&b""[..], config),
    };
    if resto.split(|&b| b == b'\n').any(e_include) {
        return config.to_vec();
    }
    let fine: &[u8] = if config.windows(2).any(|w| w == b"\r\n") {
        b"\r\n"
    } else {
        b"\n"
    };
    [bom, INCLUDE.as_bytes(), fine, resto].concat()
}

/// Toglie il nostro Include, lasciando intatto il resto.
pub fn togli_include(config: &[u8]) -> Vec<u8> {
    let (bom, resto) = match config.strip_prefix(BOM) {
        Some(r) => (BOM, r),
        None => (&b""[..], config),
    };
    let mut out = bom.to_vec();
    for riga in resto.split_inclusive(|&b| b == b'\n') {
        if !e_include(riga) {
            out.extend_from_slice(riga);
        }
    }
    out
}

fn errore(dir: &Path) -> impl Fn(std::io::Error) -> String + '_ {
    move |e| {
        format!(
            "impossibile scrivere in {} (servono i permessi?): {e}",
            dir.display()
        )
    }
}

fn leggi_config(dir: &Path) -> Result<Vec<u8>, String> {
    match fs::read(dir.join("config.txt")) {
        Ok(c) if c.starts_with(b"\xff\xfe") || c.starts_with(b"\xfe\xff") => {
            Err("config.txt è in UTF-16: salvalo in UTF-8 e riprova".into())
        }
        Ok(c) => Ok(c),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(errore(dir)(e)),
    }
}

/// Scrive i nostri file nella cartella `config` di APO e collega l'Include.
pub fn applica_in(dir: &Path, p: &Profilo) -> Result<(), String> {
    let config = leggi_config(dir)?;
    let backup = dir.join(BACKUP);
    if !backup.exists() && !config.is_empty() {
        fs::write(&backup, &config).map_err(errore(dir))?;
    }
    if p.surround.attivo {
        for (nome, rate) in crate::pipewire::nomi_hrir()
            .iter()
            .zip(hrir::FREQUENZE_CAMPIONAMENTO)
        {
            let ir = hrir::genera(&p.surround, rate);
            fs::write(
                dir.join(nome),
                wav::codifica(&ir, rate, wav::Formato::Float32),
            )
            .map_err(errore(dir))?;
        }
    }
    fs::write(dir.join(NOSTRO), testo(p)).map_err(errore(dir))?;
    let nuovo = aggiungi_include(&config);
    if nuovo != config {
        fs::write(dir.join("config.txt"), nuovo).map_err(errore(dir))?;
    }
    Ok(())
}

/// Toglie Include e file nostri. Il backup resta.
pub fn disattiva_in(dir: &Path) -> Result<(), String> {
    let config = leggi_config(dir)?;
    let nuovo = togli_include(&config);
    if nuovo != config {
        fs::write(dir.join("config.txt"), nuovo).map_err(errore(dir))?;
    }
    for nome in crate::pipewire::nomi_hrir()
        .iter()
        .map(String::as_str)
        .chain([NOSTRO])
    {
        match fs::remove_file(dir.join(nome)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(errore(dir)(e)),
            _ => {}
        }
    }
    Ok(())
}
