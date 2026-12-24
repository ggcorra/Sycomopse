//! Aggiornamenti automatici da GitHub Releases.
//!
//! All'avvio l'app interroga l'API GitHub per l'ultima release. Se la versione
//! è più recente di quella in esecuzione mostra una finestra di avviso; da lì
//! l'utente può scaricare l'aggiornamento, installarlo e far ripartire l'app.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;

const RELEASES_API: &str = "https://api.github.com/repos/ggcorra/Sycomopse/releases/latest";
/// Nome dell'eseguibile dell'app (Windows) e del binario (Linux).
const APP_BINARY: &str = "mouse-control-center";

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateInfo {
    /// Versione nuova, senza la `v` iniziale del tag.
    pub version: String,
    pub html_url: String,
    pub asset_name: String,
    pub asset_url: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdatePhase {
    Available,
    Downloading,
    Installing,
    Error(String),
}

#[derive(Clone, Debug)]
pub struct UpdateDialog {
    pub info: UpdateInfo,
    pub phase: UpdatePhase,
}

pub enum UpdateEvent {
    Found(UpdateInfo),
    Downloading,
    Installing,
    Error(String),
    Restarting,
}

/// Versione dell'app in esecuzione.
pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Confronta due versioni numeriche separate da punto (`2.3.0`, `v2.2.10`).
/// Ritorna `true` solo se `remote` è più recente di `current`.
pub fn is_newer(remote: &str, current: &str) -> bool {
    let parse = |text: &str| -> Vec<u64> {
        let cleaned = text.trim().trim_start_matches(['v', 'V']);
        let core = cleaned.split(['-', '+']).next().unwrap_or(cleaned);
        core.split('.')
            .map(|part| part.parse::<u64>().unwrap_or(0))
            .collect()
    };
    let a = parse(remote);
    let b = parse(current);
    let len = a.len().max(b.len());
    for index in 0..len {
        let left = a.get(index).copied().unwrap_or(0);
        let right = b.get(index).copied().unwrap_or(0);
        if left != right {
            return left > right;
        }
    }
    false
}

/// Interpreta la risposta JSON di GitHub e sceglie il file adatto al sistema.
pub fn parse_release(json: &Value, current: &str) -> Option<UpdateInfo> {
    let tag = json.get("tag_name").and_then(Value::as_str)?;
    let version = tag.trim().trim_start_matches(['v', 'V']).to_string();
    if version.is_empty() || !is_newer(&version, current) {
        return None;
    }
    let html_url = json
        .get("html_url")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();

    let assets: Vec<(&str, &str)> = json
        .get("assets")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|asset| {
                    let name = asset.get("name").and_then(Value::as_str)?;
                    let url = asset.get("browser_download_url").and_then(Value::as_str)?;
                    Some((name, url))
                })
                .collect()
        })
        .unwrap_or_default();

    // Senza un file per questo sistema non c'è nulla da installare: proporre
    // comunque l'aggiornamento lo farebbe ricomparire a ogni avvio.
    let (asset_name, asset_url) = pick_asset(&assets)?;
    Some(UpdateInfo {
        version,
        html_url,
        asset_name: asset_name.to_string(),
        asset_url: asset_url.to_string(),
    })
}

#[cfg(windows)]
fn pick_asset<'a>(assets: &[(&'a str, &'a str)]) -> Option<(&'a str, &'a str)> {
    for wanted in ["Mouse-Control-Center.exe", "Mouse-Control-Center-Setup.exe"] {
        if let Some((name, url)) = assets
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(wanted))
        {
            return Some((name, url));
        }
    }
    None
}

#[cfg(not(windows))]
fn pick_asset<'a>(assets: &[(&'a str, &'a str)]) -> Option<(&'a str, &'a str)> {
    assets.iter().copied().find(|(name, _)| {
        let lower = name.to_lowercase();
        lower.ends_with(".tar.gz") && lower.contains("linux")
    })
}

fn run_curl(args: &[&str]) -> Result<std::process::Output, String> {
    let mut command = Command::new("curl");
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
        .output()
        .map_err(|error| format!("curl non disponibile: {error}"))
}

/// Interroga GitHub Releases e ritorna l'aggiornamento solo se esiste una
/// versione più recente di quella in esecuzione.
pub fn check_latest() -> Result<Option<UpdateInfo>, String> {
    let user_agent = format!("Mouse-Control-Center/{}", current_version());
    let output = run_curl(&[
        "-sSfL",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "-m",
        "15",
        "-H",
        "Accept: application/vnd.github+json",
        "-H",
        &format!("User-Agent: {user_agent}"),
        RELEASES_API,
    ])?;
    if !output.status.success() {
        return Err("GitHub non risponde".into());
    }
    let json: Value =
        serde_json::from_slice(&output.stdout).map_err(|_| "Risposta di GitHub non valida".to_string())?;
    Ok(parse_release(&json, current_version()))
}

/// Controlla gli aggiornamenti in un thread separato, senza bloccare l'avvio.
pub fn spawn_check(tx: Sender<UpdateEvent>) {
    std::thread::spawn(move || {
        if let Ok(Some(info)) = check_latest() {
            let _ = tx.send(UpdateEvent::Found(info));
        }
    });
}

/// Scarica l'aggiornamento, lo installa e fa ripartire l'app.
pub fn spawn_update(tx: Sender<UpdateEvent>, info: UpdateInfo) {
    std::thread::spawn(move || {
        let _ = tx.send(UpdateEvent::Downloading);
        match download_and_install(&info, &tx) {
            Ok(()) => {
                let _ = tx.send(UpdateEvent::Restarting);
            }
            Err(message) => {
                let _ = tx.send(UpdateEvent::Error(message));
            }
        }
    });
}

fn download_and_install(info: &UpdateInfo, tx: &Sender<UpdateEvent>) -> Result<(), String> {
    if info.asset_url.is_empty() {
        return Err("La release non contiene un file adatto a questo sistema.".into());
    }
    let dir = std::env::temp_dir().join("mouse-control-center-update");
    std::fs::create_dir_all(&dir).map_err(|error| format!("Cartella temporanea non scrivibile: {error}"))?;
    let filename = safe_file_name(&info.asset_name, &info.asset_url);
    let dest = dir.join(&filename);
    let _ = std::fs::remove_file(&dest);
    let _ = run_curl(&[
        "-sSfL",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--max-filesize",
        "314572800",
        "-m",
        "300",
        "-o",
        &dest.to_string_lossy(),
        "--",
        &info.asset_url,
    ])?
    .status
    .success()
    .then_some(())
    .ok_or_else(|| "Download dell'aggiornamento non riuscito.".to_string())?;
    if !dest.is_file() || std::fs::metadata(&dest).is_ok_and(|meta| meta.len() == 0) {
        return Err("Il file scaricato è vuoto.".into());
    }

    let _ = tx.send(UpdateEvent::Installing);
    install_downloaded(&dest, &filename)
}

fn safe_file_name(asset_name: &str, url: &str) -> String {
    let candidate = if asset_name.is_empty() {
        url.rsplit('/').next().unwrap_or("update.bin")
    } else {
        asset_name
    };
    let cleaned: String = candidate
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    if cleaned.is_empty() {
        "update.bin".into()
    } else {
        cleaned
    }
}

#[cfg(windows)]
fn install_downloaded(downloaded: &Path, filename: &str) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|error| format!("Percorso dell'app non trovato: {error}"))?;
    let dir = downloaded.parent().unwrap_or_else(|| Path::new("."));
    let script = dir.join("apply-update.ps1");
    let is_setup = filename.to_lowercase().contains("setup");
    let exe_ps = ps_quote(&exe.to_string_lossy());
    let src_ps = ps_quote(&downloaded.to_string_lossy());
    let body = if is_setup {
        format!(
            "$ErrorActionPreference = 'SilentlyContinue'\n\
             Start-Sleep -Milliseconds 1200\n\
             Start-Process -FilePath {src} -ArgumentList '/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/CLOSEAPPLICATIONS' -Wait\n\
             Start-Process -FilePath {exe}\n\
             Remove-Item -LiteralPath {src} -Force\n\
             Remove-Item -LiteralPath $PSCommandPath -Force\n",
            src = src_ps,
            exe = exe_ps
        )
    } else {
        format!(
            "$ErrorActionPreference = 'SilentlyContinue'\n\
             Start-Sleep -Milliseconds 1200\n\
             for ($i = 0; $i -lt 60; $i++) {{\n\
               try {{ Copy-Item -LiteralPath {src} -Destination {exe} -Force -ErrorAction Stop; break }} catch {{ Start-Sleep -Milliseconds 250 }}\n\
             }}\n\
             Start-Process -FilePath {exe}\n\
             Remove-Item -LiteralPath {src} -Force\n\
             Remove-Item -LiteralPath $PSCommandPath -Force\n",
            src = src_ps,
            exe = exe_ps
        )
    };
    std::fs::write(&script, body).map_err(|error| format!("Script di aggiornamento non scrivibile: {error}"))?;
    let mut command = Command::new("powershell");
    command
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
            "-File",
            &script.to_string_lossy(),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
        .spawn()
        .map_err(|error| format!("Impossibile avviare l'aggiornamento: {error}"))?;
    Ok(())
}

#[cfg(windows)]
fn ps_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

#[cfg(not(windows))]
fn install_downloaded(downloaded: &Path, filename: &str) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|error| format!("Percorso dell'app non trovato: {error}"))?;
    let dir = downloaded.parent().unwrap_or_else(|| Path::new("."));
    let new_binary = if filename.to_lowercase().ends_with(".tar.gz") {
        let extract = dir.join("extract");
        let _ = std::fs::remove_dir_all(&extract);
        std::fs::create_dir_all(&extract).map_err(|error| format!("Cartella temporanea non scrivibile: {error}"))?;
        let status = Command::new("tar")
            .args(["-xzf"])
            .arg(downloaded)
            .arg("-C")
            .arg(&extract)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|error| format!("tar non disponibile: {error}"))?;
        if !status.success() {
            return Err("Archivio dell'aggiornamento non valido.".into());
        }
        find_file(&extract, APP_BINARY).ok_or_else(|| "Binario non trovato nell'archivio.".to_string())?
    } else {
        downloaded.to_path_buf()
    };
    let staging = exe.with_file_name(".mouse-control-center.new");
    std::fs::copy(&new_binary, &staging)
        .map_err(|error| format!("Cartella dell'app non scrivibile: {error}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&staging, std::fs::Permissions::from_mode(0o755));
    }
    std::fs::rename(&staging, &exe).map_err(|error| format!("Sostituzione non riuscita: {error}"))?;
    Command::new(&exe)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("Riavvio non riuscito: {error}"))?;
    Ok(())
}

#[cfg(not(windows))]
fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_file(&path, name) {
                return Some(found);
            }
        } else if path.file_name().is_some_and(|file| file == name) {
            return Some(path);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_comparison() {
        assert!(is_newer("v2.3.0", "2.2.4"));
        assert!(is_newer("2.2.10", "2.2.9"));
        assert!(!is_newer("v2.2.4", "2.2.4"));
        assert!(!is_newer("2.1.9", "2.2.4"));
        assert!(is_newer("2.2.5", "2.2.4"));
    }

    #[test]
    fn parses_newer_release() {
        let json: Value = serde_json::from_str(
            r#"{
                "tag_name": "v9.9.9",
                "html_url": "https://github.com/ggcorra/Sycomopse/releases/tag/v9.9.9",
                "assets": [
                    {"name": "Mouse-Control-Center.exe", "browser_download_url": "https://example.com/Mouse-Control-Center.exe"},
                    {"name": "Mouse-Control-Center-Linux.tar.gz", "browser_download_url": "https://example.com/Mouse-Control-Center-Linux.tar.gz"}
                ]
            }"#,
        )
        .unwrap();
        let info = parse_release(&json, "2.2.4").expect("aggiornamento trovato");
        assert_eq!(info.version, "9.9.9");
        assert!(!info.asset_url.is_empty());
        assert!(parse_release(&json, "9.9.9").is_none());
    }

    #[test]
    fn release_without_file_for_this_system_is_ignored() {
        let other = if cfg!(windows) {
            "Mouse-Control-Center-Linux.tar.gz"
        } else {
            "Mouse-Control-Center.exe"
        };
        let json = serde_json::json!({
            "tag_name": "v9.9.9",
            "assets": [{"name": other, "browser_download_url": "https://example.com/file"}]
        });
        assert_eq!(parse_release(&json, "2.3.1"), None);
    }
}
