//! Screenshot dei frame egui con mouse simulati (solo test).
//!
//! La VM di sviluppo non ha display: i frame vengono generati con lo stesso
//! layout dell'app e rasterizzati in software con la matematica dello shader
//! di egui (colori premoltiplicati in gamma, texture sRGBA).
//!
//! Uso:
//! `SHOTS_DIR=/cartella cargo test shots::render_simulated_brands -- --ignored --nocapture`

use crate::app::{App, Page};
use crate::device::{AnalogButton, AnalogTuning, FinalmouseTmr};
use crate::settings::Settings;
use crate::ui::canvas::MousePhoto;
use crate::ui::{shell, theme};
use eframe::egui::{
    self,
    epaint::{ClippedPrimitive, ImageDelta, Primitive},
    ImageData, Pos2, Rect, TextureId, Vec2,
};
use std::collections::HashMap;
use std::path::Path;

struct SimMouse {
    id: &'static str,
    brand: &'static str,
    name: &'static str,
    vid: u16,
    pid: u16,
    dpi: i32,
    dpi_min: i32,
    dpi_max: i32,
    dpi_step: i32,
    polling: i32,
    rates: &'static [i32],
    /// Livello e stato di carica; None = mouse con cavo.
    battery: Option<(u8, bool)>,
}

const SIMS: [SimMouse; 7] = [
    SimMouse {
        id: "razer-viper-v3-pro",
        brand: "Razer",
        name: "Razer Viper V3 Pro",
        vid: 0x1532,
        pid: 0x00C1,
        dpi: 1600,
        dpi_min: 100,
        dpi_max: 35000,
        dpi_step: 50,
        polling: 8000,
        rates: &[8000, 4000, 2000, 1000, 500, 125],
        battery: Some((84, false)),
    },
    SimMouse {
        id: "logitech-g502-x-plus",
        brand: "Logitech",
        name: "Logitech G502 X Plus",
        vid: 0x046D,
        pid: 0xC095,
        dpi: 1600,
        dpi_min: 100,
        dpi_max: 25600,
        dpi_step: 50,
        polling: 1000,
        rates: &[1000, 500, 250, 125],
        battery: Some((62, false)),
    },
    SimMouse {
        id: "lamzu-maya-x",
        brand: "Lamzu",
        name: "Lamzu Maya X",
        vid: 0x373E,
        pid: 0x001E,
        dpi: 1600,
        dpi_min: 50,
        dpi_max: 30000,
        dpi_step: 50,
        polling: 8000,
        rates: &[8000, 4000, 2000, 1000, 500],
        battery: Some((73, false)),
    },
    SimMouse {
        id: "endgame-gear-xm2-8k",
        brand: "Endgame Gear",
        name: "Endgame Gear XM2 8K",
        vid: 0x3367,
        pid: 0x1966,
        dpi: 1600,
        dpi_min: 50,
        dpi_max: 26000,
        dpi_step: 50,
        polling: 8000,
        rates: &[8000, 4000, 2000, 1000, 500, 250, 125],
        battery: None,
    },
    SimMouse {
        id: "wlmouse-beast-max",
        brand: "WLMouse",
        name: "WLMouse Beast Max",
        vid: 0x36A7,
        pid: 0xA880,
        dpi: 1600,
        dpi_min: 50,
        dpi_max: 30000,
        dpi_step: 50,
        polling: 8000,
        rates: &[8000, 4000, 2000, 1000, 500, 250, 125],
        battery: Some((58, true)),
    },
    SimMouse {
        id: "finalmouse-ultralightx",
        brand: "Finalmouse",
        name: "Finalmouse UltralightX",
        vid: 0x37D7,
        pid: 0x0001,
        dpi: 1600,
        dpi_min: 50,
        dpi_max: 26000,
        dpi_step: 50,
        polling: 4000,
        rates: &[8000, 4000, 2000, 1000, 500],
        battery: Some((47, false)),
    },
    SimMouse {
        // Modello senza foto sul CDN: in vetrina resta la sagoma di riserva.
        id: "steelseries-rival-3-wireless",
        brand: "SteelSeries",
        name: "SteelSeries Rival 3 Wireless",
        vid: 0x1038,
        pid: 0x1830,
        dpi: 1600,
        dpi_min: 100,
        dpi_max: 18000,
        dpi_step: 100,
        polling: 1000,
        rates: &[1000, 500, 250, 125],
        battery: Some((35, false)),
    },
];

fn sim(id: &str) -> &'static SimMouse {
    SIMS.iter()
        .find(|mouse| mouse.id == id)
        .expect("mouse simulato")
}

fn device_key(mouse: &SimMouse) -> String {
    format!("{:04x}:{:04x}", mouse.vid, mouse.pid)
}

fn apply_sim(app: &mut App, mouse: &SimMouse, photo: Option<MousePhoto>) {
    let key = device_key(mouse);
    app.device_connected = true;
    app.device_connecting = false;
    app.device_brand = mouse.brand.into();
    app.device_product = mouse.name.into();
    app.device_vid = mouse.vid;
    app.device_pid = mouse.pid;
    app.device_key = key;
    app.dpi_min = mouse.dpi_min;
    app.dpi_max = mouse.dpi_max;
    app.dpi_step = mouse.dpi_step;
    app.polling_rates = mouse.rates.to_vec();
    app.dpi = mouse.dpi;
    app.dpi_slider = mouse.dpi.min(10000);
    app.device_dpi = Some(mouse.dpi);
    app.dpi_status = format!("{} DPI", mouse.dpi);
    app.dpi_status_ok = true;
    app.polling = mouse.polling;
    app.device_polling = Some(mouse.polling);
    app.polling_status = format!("{} Hz", mouse.polling);
    app.polling_status_ok = true;
    app.battery = mouse.battery.map(|(level, charging)| (level, level, charging));
    app.low_battery_notified = false;
    app.pending_dpi = None;
    app.photo = photo;
}

// ---------------------------------------------------------------------------
// Rasterizzatore software dei mesh egui
// ---------------------------------------------------------------------------

struct Texture {
    w: usize,
    h: usize,
    /// Pixel premoltiplicati in gamma, 0..1.
    px: Vec<[f32; 4]>,
}

fn apply_texture(textures: &mut HashMap<TextureId, Texture>, id: TextureId, delta: &ImageDelta) {
    let (w, h, bytes): (usize, usize, Vec<u8>) = match &delta.image {
        ImageData::Color(image) => (
            image.size[0],
            image.size[1],
            image.pixels.iter().flat_map(|c| c.to_array()).collect(),
        ),
        ImageData::Font(font) => (
            font.size[0],
            font.size[1],
            font.srgba_pixels(None)
                .flat_map(|c| c.to_array())
                .collect(),
        ),
    };
    let to_px = |rgba: &[u8; 4]| -> [f32; 4] {
        [
            rgba[0] as f32 / 255.0,
            rgba[1] as f32 / 255.0,
            rgba[2] as f32 / 255.0,
            rgba[3] as f32 / 255.0,
        ]
    };

    if let Some([ox, oy]) = delta.pos {
        if let Some(texture) = textures.get_mut(&id) {
            for y in 0..h {
                for x in 0..w {
                    let (dx, dy) = (ox + x, oy + y);
                    if dx < texture.w && dy < texture.h {
                        let si = (y * w + x) * 4;
                        texture.px[dy * texture.w + dx] = to_px(bytes[si..si + 4].try_into().expect("4 byte RGBA"));
                    }
                }
            }
        }
        return;
    }

    let px = bytes.as_chunks::<4>().0.iter().map(to_px).collect();
    textures.insert(id, Texture { w, h, px });
}

fn sample(texture: &Texture, u: f32, v: f32) -> [f32; 4] {
    let x = u * texture.w as f32 - 0.5;
    let y = v * texture.h as f32 - 0.5;
    let x0 = x.floor();
    let y0 = y.floor();
    let fx = x - x0;
    let fy = y - y0;
    let clamp = |i: f32, n: usize| (i as i32).clamp(0, n as i32 - 1) as usize;
    let (xa, xb) = (clamp(x0, texture.w), clamp(x0 + 1.0, texture.w));
    let (ya, yb) = (clamp(y0, texture.h), clamp(y0 + 1.0, texture.h));
    let p00 = texture.px[ya * texture.w + xa];
    let p10 = texture.px[ya * texture.w + xb];
    let p01 = texture.px[yb * texture.w + xa];
    let p11 = texture.px[yb * texture.w + xb];
    let mut out = [0.0f32; 4];
    for (c, out_c) in out.iter_mut().enumerate() {
        let top = p00[c] + (p10[c] - p00[c]) * fx;
        let bottom = p01[c] + (p11[c] - p01[c]) * fx;
        *out_c = top + (bottom - top) * fy;
    }
    out
}

/// Campiona la texture su tutta l'impronta del pixel (fino a 4×4 campioni):
/// niente aliasing quando una foto grande viene mostrata più piccola.
fn sample_footprint(
    texture: &Texture,
    u: f32,
    v: f32,
    du_dx: f32,
    dv_dx: f32,
    du_dy: f32,
    dv_dy: f32,
) -> [f32; 4] {
    let texels_x = (du_dx * texture.w as f32).hypot(dv_dx * texture.h as f32);
    let texels_y = (du_dy * texture.w as f32).hypot(dv_dy * texture.h as f32);
    let footprint = texels_x.max(texels_y);
    if footprint <= 1.0 {
        return sample(texture, u, v);
    }
    let n = (footprint.ceil() as usize).clamp(2, 4);
    let mut out = [0.0f32; 4];
    for iy in 0..n {
        let fy = (iy as f32 + 0.5) / n as f32 - 0.5;
        for ix in 0..n {
            let fx = (ix as f32 + 0.5) / n as f32 - 0.5;
            let p = sample(
                texture,
                u + du_dx * fx + du_dy * fy,
                v + dv_dx * fx + dv_dy * fy,
            );
            for c in 0..4 {
                out[c] += p[c];
            }
        }
    }
    let inv = 1.0 / (n * n) as f32;
    for c in &mut out {
        *c *= inv;
    }
    out
}

fn rasterize(
    primitives: &[ClippedPrimitive],
    textures: &HashMap<TextureId, Texture>,
    ppp: f32,
    width: f32,
    height: f32,
) -> (usize, usize, Vec<u8>) {
    let w_px = (width * ppp).round() as usize;
    let h_px = (height * ppp).round() as usize;
    let mut fb = vec![[0.0f32, 0.0, 0.0, 1.0]; w_px * h_px];

    for clipped in primitives {
        let Primitive::Mesh(mesh) = &clipped.primitive else {
            continue;
        };
        let texture = textures.get(&mesh.texture_id);
        let clip = clipped.clip_rect;
        let cx0 = (clip.min.x * ppp).floor().clamp(0.0, w_px as f32) as i32;
        let cx1 = (clip.max.x * ppp).ceil().clamp(0.0, w_px as f32) as i32;
        let cy0 = (clip.min.y * ppp).floor().clamp(0.0, h_px as f32) as i32;
        let cy1 = (clip.max.y * ppp).ceil().clamp(0.0, h_px as f32) as i32;
        if cx0 >= cx1 || cy0 >= cy1 {
            continue;
        }

        for tri in mesh.indices.as_chunks::<3>().0 {
            let (ia, ib, ic) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            let (Some(va), Some(vb), Some(vc)) = (
                mesh.vertices.get(ia),
                mesh.vertices.get(ib),
                mesh.vertices.get(ic),
            ) else {
                continue;
            };
            let a = Pos2::new(va.pos.x * ppp, va.pos.y * ppp);
            let b = Pos2::new(vb.pos.x * ppp, vb.pos.y * ppp);
            let c = Pos2::new(vc.pos.x * ppp, vc.pos.y * ppp);
            let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
            if area.abs() < 1e-6 {
                continue;
            }
            let inv = 1.0 / area;

            let x_start = a.x.min(b.x).min(c.x).floor().max(cx0 as f32) as i32;
            let x_end = a.x.max(b.x).max(c.x).ceil().min(cx1 as f32) as i32;
            let y_start = a.y.min(b.y).min(c.y).floor().max(cy0 as f32) as i32;
            let y_end = a.y.max(b.y).max(c.y).ceil().min(cy1 as f32) as i32;
            if x_start >= x_end || y_start >= y_end {
                continue;
            }

            let ca = va.color.to_array();
            let cb = vb.color.to_array();
            let cc = vc.color.to_array();
            let flat = ca == cb && cb == cc;
            let flat_color = [
                ca[0] as f32 / 255.0,
                ca[1] as f32 / 255.0,
                ca[2] as f32 / 255.0,
                ca[3] as f32 / 255.0,
            ];
            let dw0_dx = (b.y - c.y) * inv;
            let dw1_dx = (c.y - a.y) * inv;
            let dw0_dy = (c.x - b.x) * inv;
            let dw1_dy = (a.x - c.x) * inv;
            let du_dx = dw0_dx * (va.uv.x - vc.uv.x) + dw1_dx * (vb.uv.x - vc.uv.x);
            let du_dy = dw0_dy * (va.uv.x - vc.uv.x) + dw1_dy * (vb.uv.x - vc.uv.x);
            let dv_dx = dw0_dx * (va.uv.y - vc.uv.y) + dw1_dx * (vb.uv.y - vc.uv.y);
            let dv_dy = dw0_dy * (va.uv.y - vc.uv.y) + dw1_dy * (vb.uv.y - vc.uv.y);

            for y in y_start..y_end {
                let py = y as f32 + 0.5;
                let px = x_start as f32 + 0.5;
                let mut w0 = ((b.x - px) * (c.y - py) - (b.y - py) * (c.x - px)) * inv;
                let mut w1 = ((c.x - px) * (a.y - py) - (c.y - py) * (a.x - px)) * inv;
                for x in x_start..x_end {
                    let w2 = 1.0 - w0 - w1;
                    if w0 >= -1e-4 && w1 >= -1e-4 && w2 >= -1e-4 {
                        let color = if flat {
                            flat_color
                        } else {
                            [
                                (w0 * ca[0] as f32 + w1 * cb[0] as f32 + w2 * cc[0] as f32) / 255.0,
                                (w0 * ca[1] as f32 + w1 * cb[1] as f32 + w2 * cc[1] as f32) / 255.0,
                                (w0 * ca[2] as f32 + w1 * cb[2] as f32 + w2 * cc[2] as f32) / 255.0,
                                (w0 * ca[3] as f32 + w1 * cb[3] as f32 + w2 * cc[3] as f32) / 255.0,
                            ]
                        };
                        let u = w0 * va.uv.x + w1 * vb.uv.x + w2 * vc.uv.x;
                        let v = w0 * va.uv.y + w1 * vb.uv.y + w2 * vc.uv.y;
                        let src = match texture {
                            Some(texture) => {
                                let t = sample_footprint(
                                    texture, u, v, du_dx, dv_dx, du_dy, dv_dy,
                                );
                                [
                                    color[0] * t[0],
                                    color[1] * t[1],
                                    color[2] * t[2],
                                    color[3] * t[3],
                                ]
                            }
                            None => color,
                        };
                        let keep = 1.0 - src[3].clamp(0.0, 1.0);
                        let dst = &mut fb[y as usize * w_px + x as usize];
                        for (d, s) in dst.iter_mut().zip(src) {
                            *d = (s + *d * keep).clamp(0.0, 1.0);
                        }
                        dst[3] = (src[3] + dst[3] * keep).min(1.0);
                    }
                    w0 += dw0_dx;
                    w1 += dw1_dx;
                }
            }
        }
    }

    let bytes: Vec<u8> = fb
        .iter()
        .flat_map(|p| p.iter().map(|c| (c * 255.0 + 0.5) as u8))
        .collect();
    (w_px, h_px, bytes)
}

/// Ingresso per una finestra grande `size` punti. `SCALA=2` raddoppia i pixel
/// degli screenshot, per il sito.
fn finestra(size: Vec2) -> egui::RawInput {
    let scala = std::env::var("SCALA").ok().and_then(|s| s.parse().ok());
    let mut input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        ..Default::default()
    };
    let vista = input.viewports.entry(egui::ViewportId::ROOT).or_default();
    vista.native_pixels_per_point = scala;
    input
}

/// Genera i frame dell'app con font e tema reali e li rasterizza.
fn capture(app: &mut App, width: f32, height: f32, drawer: bool) -> (usize, usize, Vec<u8>) {
    let ctx = egui::Context::default();
    theme::install_fonts(&ctx);
    theme::apply_industrial_theme(&ctx, &theme::Theme::resolved());
    if drawer {
        ctx.data_mut(|data| data.insert_temp(egui::Id::new("panel_open"), true));
    }
    app.view = crate::app::ViewMode::Mouse;
    let input = finestra(Vec2::new(width, height));
    let mut textures: HashMap<TextureId, Texture> = HashMap::new();
    let mut result = None;
    for _ in 0..3 {
        let output = ctx.run(input.clone(), |ctx| {
            shell::draw(app, ctx);
            app.modals_ui(ctx);
        });
        for (id, delta) in &output.textures_delta.set {
            apply_texture(&mut textures, *id, delta);
        }
        for id in &output.textures_delta.free {
            textures.remove(id);
        }
        let ppp = output.pixels_per_point;
        let primitives = ctx.tessellate(output.shapes, ppp);
        result = Some(rasterize(&primitives, &textures, ppp, width, height));
    }
    result.expect("almeno un frame")
}

/// Screenshot di una pagina qualsiasi; `scorri` sposta in basso il contenuto
/// con la rotella, posta al centro della finestra.
pub(crate) fn scatta(
    (width, height): (f32, f32),
    scorri: f32,
    path: &Path,
    mut disegna: impl FnMut(&egui::Context),
) {
    let ctx = egui::Context::default();
    theme::install_fonts(&ctx);
    theme::apply_industrial_theme(&ctx, &theme::Theme::resolved());
    let mut textures: HashMap<TextureId, Texture> = HashMap::new();
    let mut last = None;
    for frame in 0..40 {
        let mut input = egui::RawInput {
            time: Some(frame as f64 * 0.1),
            ..finestra(Vec2::new(width, height))
        };
        if frame == 2 && scorri > 0.0 {
            input.events = vec![
                egui::Event::PointerMoved(Pos2::new(width * 0.6, height * 0.5)),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(0.0, -scorri),
                    modifiers: Default::default(),
                },
            ];
        }
        if frame == 3 {
            input.events = vec![egui::Event::PointerGone];
        }
        let output = ctx.run(input, &mut disegna);
        for (id, delta) in &output.textures_delta.set {
            apply_texture(&mut textures, *id, delta);
        }
        for id in &output.textures_delta.free {
            textures.remove(id);
        }
        last = Some((output.shapes, output.pixels_per_point));
    }
    let (shapes, ppp) = last.expect("almeno un frame");
    let primitives = ctx.tessellate(shapes, ppp);
    let (w, h, bytes) = rasterize(&primitives, &textures, ppp, width, height);
    image::RgbaImage::from_raw(w as u32, h as u32, bytes)
        .expect("frame RGBA")
        .save(path)
        .expect("salvataggio PNG");
}

fn build_app(settings_path: &Path, mouse: &SimMouse, photo: Option<MousePhoto>, page: Page) -> App {
    let mut app = App::build_state(Settings::load(settings_path.to_path_buf()));
    apply_sim(&mut app, mouse, photo);
    app.page = page;
    app
}

#[test]
#[ignore = "genera screenshot: SHOTS_DIR=/cartella cargo test shots::render_simulated_brands -- --ignored --nocapture"]
fn render_simulated_brands() {
    let out_dir = std::env::var("SHOTS_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir().join("mcc-shots"));
    std::fs::create_dir_all(&out_dir).expect("cartella screenshot");

    let runtime = crate::openmouse::MouseRuntime::start();
    let mut photos: HashMap<&'static str, Option<MousePhoto>> = HashMap::new();
    for mouse in &SIMS {
        let key = device_key(mouse);
        let photo = crate::openmouse::load_photo(&runtime, &key, mouse.name);
        println!(
            "{}: {}",
            mouse.name,
            photo
                .as_ref()
                .map(|p| format!("{} ({}x{})", p.filename, p.width, p.height))
                .unwrap_or_else(|| "nessuna foto (sagoma)".into())
        );
        photos.insert(mouse.id, photo);
    }

    let settings_path = std::env::temp_dir().join(format!("mcc_shots_{}.json", std::process::id()));
    let settings_path = settings_path.as_path();

    let save = |app: &mut App, width: f32, height: f32, drawer: bool, name: &str| {
        let (w, h, bytes) = capture(app, width, height, drawer);
        let path = out_dir.join(name);
        let file = image::RgbaImage::from_raw(w as u32, h as u32, bytes).expect("frame RGBA");
        file.save(&path).expect("salvataggio PNG");
        println!("scritto {} ({w}x{h})", path.display());
    };

    // Vetrina: stessa pagina Sensore per tutti i marchi.
    for (index, mouse) in SIMS.iter().enumerate() {
        let photo = photos.remove(mouse.id).flatten();
        let mut app = build_app(settings_path, mouse, photo, Page::Dpi);
        let name = format!("{:02}-{}.png", index + 1, mouse.id);
        save(&mut app, 1280.0, 800.0, false, &name);
    }

    // Tasti: elenco e hotspot del modello, compresi i tasti non rimappabili.
    let g502 = sim("logitech-g502-x-plus");
    let g502_photo = crate::openmouse::load_photo(&runtime, &device_key(g502), g502.name);
    let mut app = build_app(settings_path, g502, g502_photo, Page::Remap);
    app.remap.insert(
        "button_x1".into(),
        serde_json::json!({ "type": "key_combo", "keys": ["ctrl", "c"], "label": "Copia" }),
    );
    app.remap.insert(
        "button_x2".into(),
        serde_json::json!({ "type": "key_combo", "keys": ["ctrl", "v"], "label": "Incolla" }),
    );
    save(&mut app, 1280.0, 800.0, false, "13-logitech-g502-tasti.png");

    let razer = sim("razer-viper-v3-pro");
    let razer_photo = crate::openmouse::load_photo(&runtime, &device_key(razer), razer.name);
    let mut app = build_app(settings_path, razer, razer_photo, Page::Remap);
    save(&mut app, 1280.0, 800.0, false, "14-razer-tasti.png");

    // Tasti: modelli con un solo tasto fisico in più, sotto il mouse o sul corpo.
    for (id, file) in [
        ("lamzu-maya-x", "15-lamzu-maya-x-tasti.png"),
        ("endgame-gear-xm2-8k", "16-endgame-gear-xm2-8k-tasti.png"),
        (
            "steelseries-rival-3-wireless",
            "17-steelseries-rival-3-wireless-tasti.png",
        ),
    ] {
        let mouse = sim(id);
        let photo = crate::openmouse::load_photo(&runtime, &device_key(mouse), mouse.name);
        let mut app = build_app(settings_path, mouse, photo, Page::Remap);
        save(&mut app, 1280.0, 800.0, false, file);
    }

    // Batteria e polling sul mouse Razer (foto, carica, identificativi).
    let razer_photo = crate::openmouse::load_photo(
        &runtime,
        &device_key(razer),
        razer.name,
    );
    let mut app = build_app(settings_path, razer, razer_photo, Page::Battery);
    save(&mut app, 1280.0, 800.0, false, "08-razer-batteria.png");

    let razer_photo = crate::openmouse::load_photo(
        &runtime,
        &device_key(razer),
        razer.name,
    );
    let mut app = build_app(settings_path, razer, razer_photo, Page::Dpi);
    // Dimensione iniziale reale: 1240x780, pannello chiuso (drawer).
    save(&mut app, 1240.0, 780.0, false, "09-razer-avvio-1240x780.png");
    app.page = Page::Battery;
    save(&mut app, 1240.0, 780.0, true, "10-razer-drawer-1240x780.png");

    // Polling a 8000 Hz su Lamzu Maya X (select a 5 frequenze, latenza 0.125 ms).
    let lamzu = sim("lamzu-maya-x");
    let lamzu_photo = crate::openmouse::load_photo(
        &runtime,
        &device_key(lamzu),
        lamzu.name,
    );
    let mut app = build_app(settings_path, lamzu, lamzu_photo, Page::Polling);
    save(&mut app, 1280.0, 800.0, false, "11-lamzu-maya-x-polling.png");

    // WLMouse in carica, pagina Macro.
    let wlmouse = sim("wlmouse-beast-max");
    let wlmouse_photo = crate::openmouse::load_photo(
        &runtime,
        &device_key(wlmouse),
        wlmouse.name,
    );
    let mut app = build_app(settings_path, wlmouse, wlmouse_photo, Page::Macro);
    save(&mut app, 1280.0, 800.0, false, "12-wlmouse-macro.png");

    let _ = std::fs::remove_file(settings_path);
    assert!(out_dir.is_dir());
}

/// Screenshot della pagina Tasti magnetici: Logitech HITS e Finalmouse TMR.
#[test]
#[ignore = "genera screenshot: SHOTS_DIR=/cartella cargo test shots::render_magnetic_pages -- --ignored --nocapture"]
fn render_magnetic_pages() {
    let out_dir = std::env::var("SHOTS_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir().join("mcc-magnetic"));
    std::fs::create_dir_all(&out_dir).expect("cartella screenshot");
    let settings_path = std::env::temp_dir().join(format!(
        "mcc_shots_magnetic_{}.json",
        std::process::id()
    ));
    let runtime = crate::openmouse::MouseRuntime::start();

    let save = |app: &mut App, name: &str| {
        let (w, h, bytes) = capture(app, 1280.0, 800.0, false);
        let path = out_dir.join(name);
        let file = image::RgbaImage::from_raw(w as u32, h as u32, bytes).expect("frame RGBA");
        file.save(&path).expect("salvataggio PNG");
        println!("scritto {} ({w}x{h})", path.display());
    };

    // Logitech PRO X2 SUPERSTRIKE (HITS).
    let mut app = App::build_state(Settings::load(settings_path.clone()));
    app.device_connected = true;
    app.device_brand = "Logitech".into();
    app.device_product = "Logitech PRO X2 SUPERSTRIKE".into();
    app.device_vid = 0x046D;
    app.device_pid = 0xC0A8;
    app.device_key = "046d:c0a8".into();
    app.dpi_min = 100;
    app.dpi_max = 44000;
    app.dpi_step = 50;
    app.dpi = 3200;
    app.dpi_slider = 3200;
    app.device_dpi = Some(3200);
    app.dpi_status = "3200 DPI".into();
    app.dpi_status_ok = true;
    app.polling_rates = vec![8000, 4000, 2000, 1000, 500, 250, 125];
    app.polling = 8000;
    app.device_polling = Some(8000);
    app.polling_status = "8000 Hz".into();
    app.polling_status_ok = true;
    app.battery = Some((85, 85, false));
    app.photo = crate::openmouse::load_photo(
        &runtime,
        "046d:c0a8",
        "Logitech PRO X2 SUPERSTRIKE",
    );
    app.analog = Some(AnalogTuning {
        max_actuation: 10,
        max_rapid_trigger: 5,
        max_haptics: 5,
        buttons: vec![
            AnalogButton {
                actuation: 4,
                rapid_trigger: 2,
                haptics: 3,
                rapid_trigger_enabled: true,
            };
            2
        ],
    });
    app.magnetic_status = "Valori letti dal mouse".into();
    app.magnetic_status_ok = true;
    app.page = Page::Magnetic;
    save(&mut app, "18-logitech-pro-x2-superstrike-tasti-magnetici.png");

    // Finalmouse Starlight X (TMR).
    let mut app = App::build_state(Settings::load(settings_path.clone()));
    app.device_connected = true;
    app.device_brand = "Finalmouse".into();
    app.device_product = "Finalmouse Starlight X".into();
    app.device_vid = 0x361D;
    app.device_pid = 0x0310;
    app.device_key = "361d:0310".into();
    app.dpi_min = 50;
    app.dpi_max = 26000;
    app.dpi_step = 50;
    app.dpi = 1600;
    app.dpi_slider = 1600;
    app.device_dpi = Some(1600);
    app.dpi_status = "1600 DPI".into();
    app.dpi_status_ok = true;
    app.polling_rates = vec![8000, 4000, 2000, 1000, 500];
    app.polling = 8000;
    app.device_polling = Some(8000);
    app.polling_status = "8000 Hz".into();
    app.polling_status_ok = true;
    app.battery = Some((70, 70, false));
    app.photo = crate::openmouse::load_photo(&runtime, "361d:0310", "Finalmouse Starlight X");
    app.finalmouse = Some(FinalmouseTmr {
        click_mode_l: 1,
        click_mode_r: 1,
        release_l: 0,
        release_r: 0,
        intent_l: None,
        intent_r: None,
        thr_l: 22,
        thr_r: 22,
        hyst_l: 220,
        hyst_r: 220,
    });
    app.magnetic_status = "Valori letti dal mouse".into();
    app.magnetic_status_ok = true;
    app.page = Page::Magnetic;
    save(&mut app, "19-finalmouse-starlight-x-tasti-magnetici.png");

    let _ = std::fs::remove_file(settings_path);
    assert!(out_dir.is_dir());
}
