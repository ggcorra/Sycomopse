//! Runtime QuickJS con i driver OpenMouse (`@openmouse/protocol`).
//!
//! Il bundle JS in `openmouse/dist/bundle.js` contiene i driver di tutti i
//! mouse supportati da OpenMouse. Questo modulo espone il runtime a Rust e
//! collega le chiamate HID del bundle a `openmouse-hid` (hidapi).
//!
//! Derivato da OpenMouse Desktop (`gpui/src/hid.rs` e `gpui/js/*`),
//! Copyright OpenMouse Project, licenza AGPL-3.0-or-later.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use futures::channel::{mpsc, oneshot};
use futures::{FutureExt, StreamExt};
use rquickjs::function::Async;
use rquickjs::promise::Promise;
use rquickjs::{AsyncContext, AsyncRuntime, Ctx, Exception, Function, Object};
use serde_json::Value;

#[cfg(windows)]
use openmouse_hid as core;

/// Trasporto fittizio su Linux/macOS: l'app usa hidapi solo su Windows.
#[cfg(not(windows))]
mod core {
    use serde::Serialize;
    use std::sync::Arc;

    #[derive(Default)]
    pub struct HidApiHandle;
    #[derive(Default)]
    pub struct HidRegistry;

    #[derive(Clone, Serialize)]
    pub struct HidInterface {
        pub key: String,
        #[serde(rename = "vendorId")]
        pub vendor_id: u16,
        #[serde(rename = "productId")]
        pub product_id: u16,
        #[serde(rename = "productString")]
        pub product_string: String,
        #[serde(rename = "manufacturerString")]
        pub manufacturer_string: String,
    }

    #[derive(Clone, Serialize)]
    pub struct HidInputReportPayload {
        pub key: String,
        #[serde(rename = "reportId")]
        pub report_id: u8,
        pub data: Vec<u8>,
    }

    pub type ReportSink = Arc<dyn Fn(HidInputReportPayload) + Send + Sync>;

    pub fn set_idle_backoff(_enabled: bool) {}

    pub fn hid_list_interfaces(
        _api: &HidApiHandle,
        _vendor_ids: Vec<u16>,
    ) -> Result<Vec<HidInterface>, String> {
        Ok(Vec::new())
    }

    pub fn hid_prune_disconnected(
        _registry: &HidRegistry,
        _queried: &[u16],
        _present: &[(u16, u16)],
    ) {
    }

    fn unavailable<T>() -> Result<T, String> {
        Err("Comunicazione HID disponibile solo su Windows.".into())
    }

    pub fn hid_open(
        _sink: ReportSink,
        _api: &HidApiHandle,
        _registry: &HidRegistry,
        _vendor_id: u16,
        _product_id: u16,
        _preferred_usage_page: Option<u16>,
        _preferred_usage: Option<u16>,
    ) -> Result<(), String> {
        unavailable()
    }

    pub fn hid_close(_registry: &HidRegistry, _vendor_id: u16, _product_id: u16) -> Result<(), String> {
        unavailable()
    }

    pub fn hid_send_report(
        _registry: &HidRegistry,
        _vendor_id: u16,
        _product_id: u16,
        _report_id: u8,
        _data: Vec<u8>,
    ) -> Result<(), String> {
        unavailable()
    }

    pub fn hid_send_feature_report(
        _registry: &HidRegistry,
        _vendor_id: u16,
        _product_id: u16,
        _report_id: u8,
        _data: Vec<u8>,
    ) -> Result<(), String> {
        unavailable()
    }

    pub fn hid_get_feature_report(
        _registry: &HidRegistry,
        _vendor_id: u16,
        _product_id: u16,
        _report_id: u8,
        _length: usize,
    ) -> Result<Vec<u8>, String> {
        unavailable()
    }

    pub fn hid_get_input_report(
        _registry: &HidRegistry,
        _vendor_id: u16,
        _product_id: u16,
        _report_id: u8,
        _length: usize,
    ) -> Result<Vec<u8>, String> {
        unavailable()
    }
}

const BUNDLE: &str = include_str!("../openmouse/dist/bundle.js");
const KEYBOARD_BUNDLE: &str = include_str!("../openkey/dist/bundle.js");

enum Msg {
    Call {
        api: &'static str,
        function: &'static str,
        arg: Option<String>,
        reply: oneshot::Sender<Result<String, String>>,
    },
    InputReport(core::HidInputReportPayload),
}

/// Handle al thread che possiede il runtime QuickJS. È clonabile e Send.
#[derive(Clone)]
pub struct MouseRuntime {
    tx: mpsc::UnboundedSender<Msg>,
}

impl MouseRuntime {
    /// Avvia il thread del runtime. Il bundle viene caricato una sola volta.
    pub fn start() -> Self {
        core::set_idle_backoff(true);
        let (tx, rx) = mpsc::unbounded();
        let sink_tx = tx.clone();
        std::thread::Builder::new()
            .name("openmouse-js".into())
            .spawn(move || {
                futures::executor::block_on(async move {
                    if let Err(error) = run(rx, sink_tx).await {
                        eprintln!("[openmouse] runtime fermato: {error}");
                    }
                })
            })
            .expect("thread runtime OpenMouse");
        Self { tx }
    }

    /// Chiama una funzione di `__api` nel bundle e aspetta la risposta.
    pub fn call(&self, function: &'static str, arg: Option<String>) -> Result<String, String> {
        self.call_api("__api", function, arg)
    }

    /// Chiama una funzione di `__okapi` (protocolli tastiere OpenKey).
    pub fn call_keyboard(&self, function: &'static str, arg: Option<String>) -> Result<String, String> {
        self.call_api("__okapi", function, arg)
    }

    fn call_api(&self, api: &'static str, function: &'static str, arg: Option<String>) -> Result<String, String> {
        let (reply, raw) = oneshot::channel();
        self.tx
            .unbounded_send(Msg::Call {
                api,
                function,
                arg,
                reply,
            })
            .map_err(|_| "Runtime OpenMouse non avviato.".to_string())?;
        futures::executor::block_on(raw)
            .map_err(|_| "Runtime OpenMouse interrotto.".to_string())?
    }
}

async fn run(
    mut rx: mpsc::UnboundedReceiver<Msg>,
    sink_tx: mpsc::UnboundedSender<Msg>,
) -> Result<(), String> {
    let rt = AsyncRuntime::new().map_err(|e| e.to_string())?;
    let ctx = AsyncContext::full(&rt).await.map_err(|e| e.to_string())?;

    #[cfg(windows)]
    let api = Arc::new(core::HidApiHandle::default());
    #[cfg(windows)]
    let registry = Arc::new(core::HidRegistry::default());
    #[cfg(not(windows))]
    let api = Arc::new(core::HidApiHandle);
    #[cfg(not(windows))]
    let registry = Arc::new(core::HidRegistry);
    let sink: core::ReportSink = Arc::new(move |payload| {
        let _ = sink_tx.unbounded_send(Msg::InputReport(payload));
    });

    ctx.with(|ctx| {
        install_host(&ctx, api, registry, sink)?;
        ctx.eval::<(), _>(BUNDLE)?;
        ctx.eval::<(), _>(KEYBOARD_BUNDLE)
    })
    .await
    .map_err(|e| e.to_string())?;
    rt.run_gc().await;

    loop {
        let msg = futures::select_biased! {
            msg = rx.next().fuse() => msg,
            () = rt.idle().fuse() => {
                rt.run_gc().await;
                rx.next().await
            }
        };
        let Some(msg) = msg else { return Ok(()) };
        ctx.with(|ctx| handle(&ctx, msg)).await;
    }
}

fn handle(ctx: &Ctx<'_>, msg: Msg) {
    match msg {
        Msg::InputReport(payload) => {
            let Ok(json) = serde_json::to_string(&payload) else {
                return;
            };
            let result: rquickjs::Result<()> = (|| {
                let dispatch: Function = ctx.globals().get("__dispatch")?;
                dispatch.call::<_, ()>(("hid-input-report", json))
            })();
            if let Err(error) = result {
                eprintln!("[openmouse] dispatch input report fallito: {error}");
            }
        }
        Msg::Call {
            api,
            function,
            arg,
            reply,
        } => {
            let started: rquickjs::Result<Promise> = (|| {
                let api: Object = ctx.globals().get(api)?;
                let function: Function = api.get(function)?;
                match arg {
                    Some(arg) => function.call((arg,)),
                    None => function.call(()),
                }
            })();
            match started {
                Ok(promise) => {
                    let ctx = ctx.clone();
                    ctx.clone().spawn(async move {
                        let result = promise.into_future::<String>().await;
                        let _ = reply.send(result.map_err(|error| describe(&ctx, error)));
                    });
                }
                Err(error) => {
                    let _ = reply.send(Err(error.to_string()));
                }
            }
        }
    }
}

fn describe(ctx: &Ctx<'_>, error: rquickjs::Error) -> String {
    if !matches!(error, rquickjs::Error::Exception) {
        return error.to_string();
    }
    let thrown = ctx.catch();
    if let Some(exception) = thrown.clone().into_exception() {
        if let Some(message) = exception.message() {
            if let Some(stack) = exception.stack().filter(|s| !s.is_empty()) {
                eprintln!("[openmouse] errore JS: {message}\n{}", stack.trim_end());
            }
            return message;
        }
    }
    thrown
        .get::<String>()
        .unwrap_or_else(|_| "Errore JS sconosciuto".to_string())
}

fn install_host<'js>(
    ctx: &Ctx<'js>,
    api: Arc<core::HidApiHandle>,
    registry: Arc<core::HidRegistry>,
    sink: core::ReportSink,
) -> rquickjs::Result<()> {
    // Enumerazione e apertura restano su un solo thread (come OpenMouse
    // Desktop); letture e scritture girano su un piccolo pool.
    type Job = Box<dyn FnOnce() + Send>;
    let (api_jobs, api_rx) = std::sync::mpsc::channel::<Job>();
    std::thread::Builder::new()
        .name("openmouse-hid-api".into())
        .spawn(move || {
            while let Ok(job) = api_rx.recv() {
                job();
            }
        })
        .map_err(|_| rquickjs::Error::Unknown)?;

    let (io_jobs, io_rx) = std::sync::mpsc::channel::<Job>();
    let io_rx = Arc::new(std::sync::Mutex::new(io_rx));
    for i in 0..4 {
        let rx = io_rx.clone();
        std::thread::Builder::new()
            .name(format!("openmouse-hid-io-{i}"))
            .spawn(move || loop {
                let job = {
                    let Ok(guard) = rx.lock() else { break };
                    guard.recv()
                };
                match job {
                    Ok(job) => job(),
                    Err(_) => break,
                }
            })
            .map_err(|_| rquickjs::Error::Unknown)?;
    }

    let host = Object::new(ctx.clone())?;
    host.set(
        "platform",
        if cfg!(target_os = "windows") {
            "windows"
        } else if cfg!(target_os = "macos") {
            "macos"
        } else {
            "linux"
        },
    )?;
    host.set(
        "log",
        Function::new(ctx.clone(), |line: String| {
            if line.starts_with("[js warn]") || line.starts_with("[js error]") {
                eprintln!("{line}");
            }
        })?,
    )?;
    host.set(
        "sleep",
        Function::new(
            ctx.clone(),
            Async(|ms: f64| async move {
                futures_timer::Delay::new(Duration::from_millis(ms.max(0.0) as u64)).await;
                rquickjs::Result::Ok(())
            }),
        )?,
    )?;
    host.set(
        "storageLoad",
        Function::new(ctx.clone(), || -> String {
            driver_storage_path()
                .and_then(|path| std::fs::read_to_string(path).ok())
                .unwrap_or_else(|| "{}".to_string())
        })?,
    )?;
    host.set(
        "storageSave",
        Function::new(ctx.clone(), |json: String| {
            let Some(path) = driver_storage_path() else {
                return;
            };
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(path, json);
        })?,
    )?;
    host.set(
        "invoke",
        Function::new(
            ctx.clone(),
            Async(move |ctx: Ctx<'js>, command: String, args: String| {
                let (api, registry, sink) = (api.clone(), registry.clone(), sink.clone());
                let api_jobs = api_jobs.clone();
                let io_jobs = io_jobs.clone();
                async move {
                    let (done, wait) = oneshot::channel();
                    let pinned = matches!(
                        command.as_str(),
                        "hid_list_interfaces" | "hid_vendors_with_usage" | "hid_open"
                    );
                    let job = move || {
                        let _ = done.send(dispatch(&api, &registry, &sink, &command, &args));
                    };
                    if pinned {
                        let _ = api_jobs.send(Box::new(job));
                    } else {
                        let _ = io_jobs.send(Box::new(job));
                    }
                    match wait.await {
                        Ok(Ok(json)) => Ok(json),
                        Ok(Err(message)) => Err(Exception::throw_message(&ctx, &message)),
                        Err(_) => Err(Exception::throw_message(&ctx, "chiamata dispositivo persa")),
                    }
                }
            }),
        )?,
    )?;
    ctx.globals().set("__host", host)
}

fn config_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("LOCALAPPDATA") {
        if !dir.is_empty() {
            return Some(PathBuf::from(dir).join("MouseControlCenter"));
        }
    }
    if let Ok(dir) = std::env::var("XDG_CONFIG_HOME") {
        if !dir.is_empty() {
            return Some(PathBuf::from(dir).join("mouse-control-center"));
        }
    }
    std::env::var("HOME")
        .ok()
        .filter(|dir| !dir.is_empty())
        .map(|dir| PathBuf::from(dir).join(".config").join("mouse-control-center"))
}

fn driver_storage_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("openmouse-driver-storage.json"))
}

/// Cartella della cache per le foto dei mouse scaricate da OpenMouse.
pub fn photo_cache_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("LOCALAPPDATA") {
        if !dir.is_empty() {
            return Some(
                PathBuf::from(dir)
                    .join("MouseControlCenter")
                    .join("device-art"),
            );
        }
    }
    if let Ok(dir) = std::env::var("XDG_CACHE_HOME") {
        if !dir.is_empty() {
            return Some(PathBuf::from(dir).join("mouse-control-center").join("device-art"));
        }
    }
    std::env::var("HOME")
        .ok()
        .filter(|dir| !dir.is_empty())
        .map(|dir| {
            PathBuf::from(dir)
                .join(".cache")
                .join("mouse-control-center")
                .join("device-art")
        })
}

/// Il comando `hid_*` di OpenMouse, con gli stessi nomi e argomenti camelCase
/// che `tauri-hid-device.ts` invia.
fn dispatch(
    api: &core::HidApiHandle,
    registry: &core::HidRegistry,
    sink: &core::ReportSink,
    command: &str,
    args: &str,
) -> Result<String, String> {
    let args: Value = serde_json::from_str(args).map_err(|e| e.to_string())?;
    let num = |key: &str| -> Result<u64, String> {
        args.get(key)
            .and_then(Value::as_u64)
            .ok_or_else(|| format!("{command}: manca `{key}`"))
    };
    let opt = |key: &str| args.get(key).and_then(Value::as_u64).map(|v| v as u16);
    let bytes = || -> Result<Vec<u8>, String> {
        args.get("data")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_u64)
                    .map(|b| b as u8)
                    .collect()
            })
            .ok_or_else(|| format!("{command}: manca `data`"))
    };
    let ids = || -> Result<(u16, u16), String> {
        Ok((num("vendorId")? as u16, num("productId")? as u16))
    };

    match command {
        "hid_list_interfaces" => {
            let vendor_ids: Vec<u16> = args
                .get("vendorIds")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_u64)
                        .map(|v| v as u16)
                        .collect()
                })
                .unwrap_or_default();
            let listed = core::hid_list_interfaces(api, vendor_ids.clone())?;
            let present: Vec<(u16, u16)> = listed
                .iter()
                .map(|i| (i.vendor_id, i.product_id))
                .collect();
            core::hid_prune_disconnected(registry, &vendor_ids, &present);
            serde_json::to_string(&listed).map_err(|e| e.to_string())
        }
        "hid_open" => {
            let (v, p) = ids()?;
            core::hid_open(
                sink.clone(),
                api,
                registry,
                v,
                p,
                opt("preferredUsagePage"),
                opt("preferredUsage"),
            )?;
            Ok(String::new())
        }
        "hid_close" => {
            let (v, p) = ids()?;
            core::hid_close(registry, v, p)?;
            Ok(String::new())
        }
        "hid_send_report" => {
            let (v, p) = ids()?;
            core::hid_send_report(registry, v, p, num("reportId")? as u8, bytes()?)?;
            Ok(String::new())
        }
        "hid_send_feature_report" => {
            let (v, p) = ids()?;
            core::hid_send_feature_report(registry, v, p, num("reportId")? as u8, bytes()?)?;
            Ok(String::new())
        }
        "hid_get_feature_report" => {
            let (v, p) = ids()?;
            let data = core::hid_get_feature_report(
                registry,
                v,
                p,
                num("reportId")? as u8,
                num("length")? as usize,
            )?;
            serde_json::to_string(&data).map_err(|e| e.to_string())
        }
        "hid_get_input_report" => {
            let (v, p) = ids()?;
            let data = core::hid_get_input_report(
                registry,
                v,
                p,
                num("reportId")? as u8,
                num("length")? as usize,
            )?;
            serde_json::to_string(&data).map_err(|e| e.to_string())
        }
        "log_line" => {
            let line = args.get("line").and_then(Value::as_str).unwrap_or("");
            eprintln!("[openmouse] {line}");
            Ok(String::new())
        }
        other => Err(format!("comando sconosciuto `{other}`")),
    }
}

#[derive(serde::Deserialize)]
struct ImageCandidate {
    filename: String,
    url: String,
}

#[derive(serde::Deserialize)]
struct DeviceArt {
    filename: String,
    url: String,
    #[serde(default)]
    fallbacks: Vec<ImageCandidate>,
}

/// Foto ad alta risoluzione incluse nell'app per i modelli il cui file sul CDN
/// OpenMouse è piccolo (300–700 px). Hanno la precedenza sulla cache e sul CDN.
const BUNDLED_ART: &[(&str, &[u8])] = &[
    (
        "logitech-g502.png",
        include_bytes!("../assets/device-art/logitech-g502.png"),
    ),
    (
        "logitech-g502-x.png",
        include_bytes!("../assets/device-art/logitech-g502-x.png"),
    ),
    (
        "logitech-g502-x-plus.png",
        include_bytes!("../assets/device-art/logitech-g502-x-plus.png"),
    ),
    (
        "logitech-g703.png",
        include_bytes!("../assets/device-art/logitech-g703.png"),
    ),
    (
        "wlmouse-beast-max.png",
        include_bytes!("../assets/device-art/wlmouse-beast-max.png"),
    ),
];

fn bundled_photo(filename: &str) -> Option<crate::ui::canvas::MousePhoto> {
    let (_, bytes) = BUNDLED_ART.iter().find(|(name, _)| *name == filename)?;
    let image = image::load_from_memory(bytes).ok()?.to_rgba8();
    photo_from_image(image, filename)
}

/// Chiede a OpenMouse la foto del modello, la scarica (se manca) nella cache
/// e la decodifica in RGBA. Ritorna None quando il modello non ha una foto.
pub fn load_photo(
    runtime: &MouseRuntime,
    key: &str,
    name: &str,
) -> Option<crate::ui::canvas::MousePhoto> {
    let arg = serde_json::to_string(&[key, name]).ok()?;
    let reply = runtime.call("deviceImage", Some(arg)).ok()?;
    let art: DeviceArt = serde_json::from_str(&reply).ok()?;
    if art.filename == "unknown-device.png" {
        return None;
    }
    let dir = photo_cache_dir()?;
    let _ = std::fs::create_dir_all(&dir);
    let mut candidates = vec![ImageCandidate {
        filename: art.filename,
        url: art.url,
    }];
    candidates.extend(art.fallbacks);
    for candidate in candidates {
        if candidate.filename == "unknown-device.png" || !safe_filename(&candidate.filename) {
            continue;
        }
        if let Some(photo) = bundled_photo(&candidate.filename) {
            return Some(photo);
        }
        let target = dir.join(&candidate.filename);
        let cached = target.is_file() && std::fs::metadata(&target).is_ok_and(|m| m.len() > 0);
        if !cached {
            // Le poche immagini non ancora caricate sul CDN usano /devices/...:
            // il CDN pubblica lo stesso nome file.
            let url = if candidate.url.starts_with("/devices/") {
                format!("https://img.openmouse.app/{}", candidate.filename)
            } else {
                candidate.url.clone()
            };
            if !url.starts_with("https://") {
                continue;
            }
            let tmp = dir.join(format!("{}.part", candidate.filename));
            let mut command = std::process::Command::new("curl");
            command
                .args([
                    "-sSfL",
                    "--proto",
                    "=https",
                    "--proto-redir",
                    "=https",
                    "--max-filesize",
                    "20971520",
                    "-m",
                    "25",
                    "-o",
                ])
                .arg(&tmp)
                .arg("--")
                .arg(&url)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null());
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                // Nessuna finestra di console quando parte curl.
                command.creation_flags(0x0800_0000);
            }
            let downloaded = command.status().is_ok_and(|status| status.success());
            let valid = downloaded
                && std::fs::metadata(&tmp).is_ok_and(|m| m.len() > 0)
                && image::ImageReader::open(&tmp)
                    .ok()
                    .and_then(|reader| reader.with_guessed_format().ok())
                    .and_then(|reader| reader.into_dimensions().ok())
                    .is_some();
            if !valid || std::fs::rename(&tmp, &target).is_err() {
                let _ = std::fs::remove_file(&tmp);
                continue;
            }
        }
        if let Some(photo) = read_photo(&target, &candidate.filename) {
            return Some(photo);
        }
        let _ = std::fs::remove_file(&target);
    }
    None
}

fn safe_filename(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 120
        && !name.contains("..")
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

fn read_photo(path: &std::path::Path, filename: &str) -> Option<crate::ui::canvas::MousePhoto> {
    let image = image::open(path).ok()?.to_rgba8();
    photo_from_image(image, filename)
}

fn photo_from_image(
    image: image::RgbaImage,
    filename: &str,
) -> Option<crate::ui::canvas::MousePhoto> {
    let (width, height) = image.dimensions();
    // Alcune foto OpenMouse sono molto grandi (per esempio 4886x2748).
    if width == 0 || height == 0 || width > 8192 || height > 8192 {
        return None;
    }
    let rgba = image.into_raw();
    let mut x0 = width;
    let mut y0 = height;
    let mut x1 = 0u32;
    let mut y1 = 0u32;
    let mut found = false;
    for y in 0..height {
        for x in 0..width {
            let alpha = rgba[((y * width + x) * 4 + 3) as usize];
            if alpha > 24 {
                found = true;
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    let crop = if found && x1 >= x0 && y1 >= y0 {
        (x0 as usize, y0 as usize, x1 as usize, y1 as usize)
    } else {
        (0, 0, width as usize - 1, height as usize - 1)
    };
    Some(crate::ui::canvas::MousePhoto {
        filename: filename.to_string(),
        width: width as usize,
        height: height as usize,
        rgba: Arc::new(rgba),
        crop,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_bundle_loads_and_lists_protocols() {
        let runtime = MouseRuntime::start();
        let protocols = runtime
            .call_keyboard("protocols", None)
            .expect("protocols deve rispondere");
        let parsed: Value = serde_json::from_str(&protocols).expect("protocolli JSON validi");
        assert!(parsed.as_array().is_some_and(|list| list.len() > 30));
        let keys = runtime
            .call_keyboard("keys", None)
            .expect("catalogo tasti deve rispondere");
        let keys: Value = serde_json::from_str(&keys).expect("catalogo JSON valido");
        assert!(keys.as_array().is_some_and(|list| list.len() > 100));
        let devices = runtime
            .call_keyboard("listDevices", None)
            .expect("listDevices deve rispondere");
        let devices: Value = serde_json::from_str(&devices).expect("lista JSON valida");
        assert!(devices.as_array().is_some_and(|list| list.is_empty()));
    }

    #[test]
    fn runtime_loads_bundle_and_answers() {
        let runtime = MouseRuntime::start();
        let listed = runtime
            .call("listCandidates", None)
            .expect("listCandidates deve rispondere");
        let parsed: Value = serde_json::from_str(&listed).expect("lista JSON valida");
        assert!(parsed.as_array().is_some_and(|list| list.is_empty()));
        assert!(runtime
            .call("connect", Some("nessun-mouse".into()))
            .is_err());
        let art = runtime
            .call(
                "deviceImage",
                Some(r#"["1532:00b8","Razer Viper V3 HyperSpeed"]"#.into()),
            )
            .expect("deviceImage deve rispondere");
        let art: Value = serde_json::from_str(&art).expect("foto JSON valida");
        assert!(art["filename"].as_str().is_some_and(|name| !name.is_empty()));
        assert!(art["url"]
            .as_str()
            .is_some_and(|url| url.starts_with("https://")));
    }

    #[test]
    fn read_photo_crops_transparent_border() {
        let path = std::env::temp_dir().join(format!(
            "openmouse_photo_test_{}.png",
            std::process::id()
        ));
        let mut image = image::RgbaImage::from_pixel(4, 4, image::Rgba([0, 0, 0, 0]));
        image.put_pixel(1, 1, image::Rgba([255, 0, 0, 255]));
        image.put_pixel(2, 2, image::Rgba([0, 255, 0, 255]));
        image.save(&path).expect("PNG di prova");
        let photo = read_photo(&path, "test.png").expect("foto decodificata");
        assert_eq!((photo.width, photo.height), (4, 4));
        assert_eq!(photo.crop, (1, 1, 2, 2));
        assert_eq!(photo.rgba.len(), 4 * 4 * 4);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn bundled_photos_are_high_resolution() {
        for (name, _) in BUNDLED_ART {
            let photo = bundled_photo(name).unwrap_or_else(|| panic!("{name} non decodificata"));
            let crop_w = photo.crop.2 - photo.crop.0 + 1;
            let crop_h = photo.crop.3 - photo.crop.1 + 1;
            assert!(
                crop_h >= 1000 && crop_w >= 400,
                "{name}: soggetto troppo piccolo ({crop_w}x{crop_h})"
            );
        }
    }
}
