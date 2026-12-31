//! Test delle pagine tastiera: lettura, scritture, bozze e disegno.

use super::{KbPage, KbUi};
use crate::app::{App, ViewMode};
use crate::keyboard::{KbCmd, KbEvent, KbSnapshot, KeyboardWorker};
use crate::openmouse::MouseRuntime;
use crate::settings::Settings;
use crate::ui::{shell, theme, tokens};
use eframe::egui;
use serde_json::{json, Value};
use std::path::PathBuf;

const FIXTURES: [(&str, &str); 7] = [
    ("drunkdeer-a75", include_str!("../../../openkey/test/fixtures/drunkdeer-a75.json")),
    ("keychron-he", include_str!("../../../openkey/test/fixtures/keychron-he.json")),
    ("royuan-fun60", include_str!("../../../openkey/test/fixtures/royuan-fun60.json")),
    ("sonix-ak680-he", include_str!("../../../openkey/test/fixtures/sonix-ak680-he.json")),
    ("sonix-ak980", include_str!("../../../openkey/test/fixtures/sonix-ak980.json")),
    ("sparklink-rk-c87", include_str!("../../../openkey/test/fixtures/sparklink-rk-c87.json")),
    ("vial", include_str!("../../../openkey/test/fixtures/vial.json")),
];

const WINDOWS: [(f32, f32); 3] = [
    (tokens::MIN_WINDOW_W, tokens::MIN_WINDOW_H),
    (tokens::INITIAL_WINDOW_W, tokens::INITIAL_WINDOW_H),
    (1600.0, 1000.0),
];

fn raw(name: &str) -> Value {
    let text = FIXTURES.iter().find(|f| f.0 == name).expect("fixture").1;
    serde_json::from_str(text).unwrap()
}

fn kb(name: &str) -> KbUi {
    KbUi::new(KbSnapshot::parse(&raw(name)).unwrap(), PathBuf::from("."))
}

fn draw(app: &mut App, ctx: &egui::Context, (w, h): (f32, f32)) {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h))),
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| shell::draw(app, ctx));
}

#[test]
fn legge_ogni_fixture() {
    for (name, _) in FIXTURES {
        let kb = kb(name);
        assert!(!kb.snapshot.key.is_empty(), "{name}");
        assert!(kb.snapshot.read_errors.is_empty(), "{name}: {:?}", kb.snapshot.read_errors);
        assert!(kb.snapshot.layout.is_some() || name == "vial", "{name}");
    }
}

#[test]
fn una_sezione_malformata_non_blocca_la_tastiera() {
    let mut value = raw("sonix-ak680-he");
    for section in [
        "layout", "rgb", "rgbCatalog", "magnetic", "advancedKeys", "macros", "settings",
        "perKeyRgb", "lightZones", "encoder", "battery",
    ] {
        value[section] = json!("boh");
    }
    value["sezioneNuova"] = json!({ "x": 1 });
    let snapshot = KbSnapshot::parse(&value).unwrap();
    assert!(snapshot.magnetic.is_none());
    assert!(snapshot.read_errors.contains_key("magnetic"));
    assert!(!snapshot.keymaps.is_empty());
}

#[test]
fn una_voce_malformata_scarta_solo_se_stessa() {
    let mut value = raw("sonix-ak680-he");
    let good = KbSnapshot::parse(&value).unwrap();
    value["caps"]["nuova"] = json!("boh");
    value["keymaps"]["rotto"] = json!(7);
    value["kindsByLayer"]["rotto"] = json!("boh");
    value["specialByLayer"]["rotto"] = json!([1, 2]);
    value["specialByLayer"]["base"] = json!([{ "code": 1, "label": "Ok" }, "boh"]);
    let snapshot = KbSnapshot::parse(&value).unwrap();
    assert_eq!(snapshot.caps.len(), good.caps.len());
    assert!(snapshot.supports("keymap"));
    assert_eq!(snapshot.keymaps.len(), good.keymaps.len());
    assert_eq!(snapshot.kinds("base"), good.kinds("base"));
    assert_eq!(snapshot.specials("base").len(), 1);
    for section in ["caps", "keymaps", "kindsByLayer"] {
        assert!(snapshot.read_errors.contains_key(section), "{section}");
    }
}

#[test]
fn bozza_dei_tasti_applica_e_scarta() {
    let mut kb = kb("sonix-ak680-he");
    let slot = kb.snapshot.layout.as_ref().unwrap().keys[1].slot;
    let device = kb.snapshot.device_action("base", slot);
    let action = json!({ "kind": "keyboard", "usage": 5, "modifiers": 1 });

    kb.set_key("base", slot, action.clone());
    assert_eq!(kb.draft_count(KbPage::Tasti), 1);
    assert_eq!(kb.unsaved(), ["Tasti"]);
    // Rimettere il valore della tastiera toglie la bozza.
    kb.set_key("base", slot, device.clone());
    assert_eq!(kb.draft_count(KbPage::Tasti), 0);

    kb.set_key("base", slot, action.clone());
    kb.discard(KbPage::Tasti);
    assert_eq!(kb.key_action("base", slot), device);

    kb.set_key("base", slot, action.clone());
    let payload = kb.keymap_payload("base");
    assert_eq!(payload["layer"], "base");
    assert_eq!(payload["slots"][slot.to_string()], action);
    // Si manda il livello intero: alcuni driver riscrivono tutta la tabella.
    assert_eq!(
        payload["slots"].as_object().unwrap().len(),
        kb.snapshot.keymaps["base"].slots.len()
    );
    kb.apply(KbPage::Tasti);
    assert!(kb.busy());
    assert_eq!(kb.outbox[0].0, "setKeymap");

    let mut slots = payload["slots"].clone();
    slots[slot.to_string()] = json!({ "kind": "disabled" });
    let reply = json!({ "keymap": { "layer": "base", "slots": slots } });
    kb.written("setKeymap", &payload, &reply);
    assert!(!kb.busy());
    assert_eq!(kb.draft_count(KbPage::Tasti), 0);
    // Si mostra ciò che ha risposto la tastiera, non ciò che si è chiesto.
    assert_eq!(kb.key_action("base", slot), json!({ "kind": "disabled" }));
    assert!(kb.snapshot.backup_available);
}

#[test]
fn avvisa_se_la_tastiera_salva_un_azione_diversa() {
    let mut kb = kb("sonix-ak680-he");
    let slot = kb.snapshot.layout.as_ref().unwrap().keys[1].slot;
    kb.set_key("base", slot, json!({ "kind": "keyboard", "usage": 5, "modifiers": 1 }));
    let payload = kb.keymap_payload("base");
    let mut slots = payload["slots"].clone();
    slots[slot.to_string()]["modifiers"] = json!(0);
    kb.written("setKeymap", &payload, &json!({ "keymap": { "layer": "base", "slots": slots } }));
    assert_eq!(kb.status.as_ref().map(|s| s.1), Some(false), "{:?}", kb.status);
}

#[test]
fn una_scrittura_fallita_tiene_le_bozze_e_mostra_lo_stato_vero() {
    let mut kb = kb("sonix-ak680-he");
    let slot = kb.snapshot.layout.as_ref().unwrap().keys[1].slot;
    kb.set_key("base", slot, json!({ "kind": "disabled" }));
    kb.apply(KbPage::Tasti);
    let again = kb.snapshot.clone();
    kb.failed("Scrittura rifiutata.", Some(again));
    assert!(!kb.busy());
    assert_eq!(kb.draft_count(KbPage::Tasti), 1);
    assert_eq!(kb.status, Some(("Scrittura rifiutata.".into(), false)));
}

#[test]
fn set_magnetic_contiene_solo_i_campi_cambiati() {
    let mut kb = kb("sparklink-rk-c87");
    kb.select_magnetic(|u| u == 26);
    let slot = *kb.mag.selection.iter().next().expect("W");
    let before = kb.magnetic_key(slot).unwrap();
    kb.set_magnetic("actuationMm", json!(before.actuation_mm));
    assert_eq!(kb.draft_count(KbPage::Magnetici), 0);
    kb.set_magnetic("actuationMm", json!(0.55));
    kb.set_magnetic("rtPressMm", json!(0.2));
    let mut expected = json!({ "actuationMm": 0.55, "rtPressMm": 0.2 });
    if !before.rapid_trigger {
        expected["rapidTrigger"] = json!(true);
    }
    assert_eq!(kb.mag.payload(), json!({ "slots": { slot.to_string(): expected } }));
    kb.set_magnetic("rapidTrigger", json!(false));
    assert!(kb.mag.payload()["slots"][slot.to_string()].get("rtPressMm").is_none());

    kb.set_magnetic_global("pressDeadMm", 0.1, Some(0.2));
    kb.mag.axis = Some((vec![slot], 3));
    let payload = kb.mag.payload();
    assert_eq!(payload["global"], json!({ "pressDeadMm": 0.1 }));
    assert_eq!(payload["switchAxis"], json!({ "slots": [slot], "axis": 3 }));
    kb.written("setMagnetic", &payload, &json!({}));
    assert_eq!(kb.draft_count(KbPage::Magnetici), 0);
}

#[test]
fn set_encoder_raggruppa_per_manopola_e_livello() {
    let mut kb = kb("sonix-ak980");
    let layer = kb.snapshot.layers[0].clone();
    let mute = json!({ "kind": "consumer", "usage": 226 });
    kb.prefs.encoder.insert((0, layer.clone(), "press"), mute.clone());
    kb.prefs.encoder.insert((0, layer.clone(), "clockwise"), mute.clone());
    let payloads = kb.encoder_payloads();
    assert_eq!(
        payloads,
        [json!({ "index": 0, "layer": layer, "press": mute, "clockwise": mute })]
    );
    kb.written("setEncoder", &payloads[0], &json!({}));
    assert!(kb.prefs.encoder.is_empty());
}

#[test]
fn set_advanced_keys_manda_solo_le_voci_vial_cambiate() {
    let mut kb = kb("vial");
    let entry = kb.vial_entry("tapDance", 1).expect("tap dance");
    kb.set_vial_entry("tapDance", 1, entry.clone());
    assert!(kb.adv.vial.is_empty());
    let mut changed = entry;
    changed["onTap"] = json!({ "kind": "disabled" });
    changed["tappingTerm"] = json!(150);
    kb.set_vial_entry("tapDance", 1, changed.clone());
    let payload = kb.vial_payload();
    assert_eq!(payload, json!({ "tapDance": [changed] }));
    kb.written("setAdvancedKeys", &payload, &json!({}));
    assert!(kb.adv.vial.is_empty());
}

#[test]
fn disegna_ogni_pagina_di_ogni_fixture() {
    let ctx = egui::Context::default();
    theme::install_fonts(&ctx);
    let file = std::env::temp_dir()
        .join(format!("mcc-tastiera-{}", std::process::id()))
        .join("settings.json");
    let mut app = App::build_state(Settings::load(file));
    app.view = ViewMode::Keyboard;
    for (name, _) in FIXTURES {
        for page in KbPage::ALL {
            let mut ui = kb(name);
            ui.page = page;
            // Con una selezione si disegnano anche gli editor.
            if let Some(layout) = ui.snapshot.layout.clone() {
                if let Some(key) = layout.keys.iter().find(|k| k.slot >= 0) {
                    ui.keys.selection.insert(key.slot);
                    ui.keys.form.kind = "keyboard".into();
                    ui.mag.selection.insert(key.slot);
                }
            }
            app.kb_ui = Some(ui);
            for size in WINDOWS {
                draw(&mut app, &ctx, size);
                draw(&mut app, &ctx, size);
            }
            assert!(app.kb_ui.as_ref().unwrap().outbox.is_empty(), "{name} {page:?}");
        }
    }
}

#[test]
fn luci_payload_nel_formato_dell_api() {
    let mut kb = kb("royuan-fun60");
    let device = kb.snapshot.rgb.clone().unwrap();
    let mut rgb = device.clone();
    rgb.brightness = 2;
    rgb.colorful = false;
    kb.set_rgb_draft(rgb);
    kb.set_rgb_draft(device);
    assert_eq!(kb.draft_count(KbPage::Luci), 0);

    let keys = kb.snapshot.per_key_rgb.as_ref().unwrap().keys.clone();
    kb.paint_light(keys[0].light, [1, 2, 3]);
    assert_eq!(
        kb.per_key_payload(),
        json!({ "colors": { keys[0].light.to_string(): "#010203" } })
    );
    for key in &keys {
        kb.paint_light(key.light, [1, 2, 3]);
    }
    assert_eq!(kb.per_key_payload(), json!({ "all": "#010203" }));
    let payload = kb.per_key_payload();
    kb.apply(KbPage::Luci);
    assert_eq!(kb.outbox, [("setPerKeyRgb".to_string(), payload.clone())]);
    kb.written("setPerKeyRgb", &payload, &json!({}));
    assert_eq!(kb.draft_count(KbPage::Luci), 0);
}

#[test]
fn zone_di_luce_tutte_insieme() {
    let mut kb = kb("vial");
    kb.snapshot.light_zones = serde_json::from_value(json!({ "writable": true, "zones": [
        { "id": "a", "name": "Logo", "color": { "r": 0, "g": 0, "b": 0 } },
        { "id": "b", "name": "Lato", "color": { "r": 9, "g": 9, "b": 9 } },
    ] }))
    .unwrap();
    kb.lights.zones.insert("a".into(), [255, 0, 0]);
    assert_eq!(
        kb.zones_payload(),
        json!({ "zones": [{ "id": "a", "color": "#ff0000" }, { "id": "b", "color": "#090909" }] })
    );
}

#[test]
fn la_tastiera_e_una_luce_esterna() {
    let mut kb = kb("royuan-fun60");
    let light = kb.external_light().expect("luce");
    assert_eq!(light.chiave, "tastiera");
    let mode = &light.impostazioni[0];
    let fixed = mode.options.iter().find(|o| o.label == "Statico").expect("statico");
    // Come fa «Fisso» per tutte le periferiche: prima la modalità, poi il colore.
    kb.set_external_light("rgb.mode", &fixed.value);
    kb.set_external_light("rgb.color", &json!({ "r": 1, "g": 2, "b": 3 }));
    let (action, value) = kb.outbox[1].clone();
    assert_eq!(action, "setRgb");
    assert_eq!(value["effect"], fixed.value);
    assert_eq!(value["color"], json!({ "r": 1, "g": 2, "b": 3 }));
    assert_eq!(value["colorful"], false);
    assert_eq!(kb.draft_count(KbPage::Luci), 0);
}

#[test]
fn macro_riordina_e_scrivi_tutte() {
    let mut kb = kb("keychron-he");
    let mut list = kb.macro_list();
    assert_eq!(list.len(), 16);
    kb.set_macros(list.clone());
    assert_eq!(kb.draft_count(KbPage::Macro), 0);
    let down = json!({ "type": "key", "usage": 4, "down": true });
    let wait = json!({ "type": "delay", "ms": 20 });
    list[2].events = vec![down.clone(), wait.clone()];
    super::macros::edit_events(&mut list[2].events, super::macros::Edit::Up(1));
    assert_eq!(list[2].events, [wait.clone(), down.clone()]);
    kb.set_macros(list);
    kb.apply(KbPage::Macro);
    let (action, value) = kb.outbox[0].clone();
    assert_eq!(action, "setMacros");
    let sent = value["macros"].as_array().unwrap();
    let edited = sent.iter().find(|m| m["index"] == 2).unwrap();
    assert_eq!(edited["events"], json!([wait, down]));
}

#[test]
fn backup_su_file_e_ripristino() {
    let mut kb = kb("sonix-ak980");
    kb.folder = std::env::temp_dir().join(format!("mcc-backup-{}", std::process::id()));
    let data = json!({ "model": "x", "keymap": {} });
    kb.written("backup", &Value::Null, &json!({ "backup": data, "original": null }));
    let files = kb.backup_files();
    assert_eq!(files.len(), 1, "{:?}", kb.status);
    kb.restore(Some(&files[0]));
    kb.restore(None);
    assert_eq!(kb.outbox[0].1, json!({ "backup": data, "allowOtherModel": false }));
    assert_eq!(kb.outbox[1].1, json!({}));
    kb.written(
        "restore",
        &json!({}),
        &json!({ "ok": false, "warnings": ["Attenzione"], "sections": [
            { "section": "keymap", "outcome": "OK" },
            { "section": "rgb", "outcome": "FAILED", "error": "no" },
        ] }),
    );
    assert_eq!(kb.backup.sections[1], ("rgb: FAILED (no)".to_string(), false));
    assert_eq!(kb.status.as_ref().map(|s| s.1), Some(false));
    let _ = std::fs::remove_dir_all(&kb.folder);
}

// ---------------------------------------------------------------------------
// Tastiere simulate (openkey/dist/bundle-sim.js) nel runtime QuickJS vero
// ---------------------------------------------------------------------------

/// Worker collegato ai simulatori, o `None` se il bundle non è stato costruito.
fn simulator() -> Option<KeyboardWorker> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/openkey/dist/bundle-sim.js");
    let Ok(script) = std::fs::read_to_string(path) else {
        eprintln!("Test saltato: manca {path} (in openkey: npm run build:sim).");
        return None;
    };
    Some(KeyboardWorker::start(MouseRuntime::start_with_script(script)))
}

fn connect(worker: &KeyboardWorker, key: &str, folder: &std::path::Path) -> KbUi {
    worker.send(KbCmd::Connect(key.into()));
    match worker.recv() {
        KbEvent::Connected(snapshot) => KbUi::new(*snapshot, folder.to_path_buf()),
        KbEvent::ConnectFailed(error) => panic!("{key}: {error}"),
        _ => panic!("{key}: risposta inattesa"),
    }
}

/// Passa al worker le scritture accodate, come fa l'app.
fn pump(kb: &mut KbUi, worker: &KeyboardWorker) {
    let key = kb.snapshot.key.clone();
    for (action, value) in std::mem::take(&mut kb.outbox) {
        worker.send(KbCmd::Write {
            key: key.clone(),
            action,
            value,
        });
        match worker.recv() {
            KbEvent::Written {
                action,
                request,
                reply,
            } => kb.written(&action, &request, &reply),
            KbEvent::WriteFailed { error, .. } => panic!("{key}: {error}"),
            _ => panic!("{key}: risposta inattesa"),
        }
    }
}

#[test]
#[ignore = "serve openkey/dist/bundle-sim.js (npm run build:sim)"]
fn da_capo_a_fondo_con_le_tastiere_simulate() {
    let Some(worker) = simulator() else {
        return;
    };
    worker.send(KbCmd::Scan);
    let KbEvent::Scanned(cards) = worker.recv() else {
        panic!("scansione");
    };
    let folder = std::env::temp_dir().join(format!("mcc-e2e-{}", std::process::id()));
    for wanted in [
        "keychron-he",
        "sonix-ak680-he",
        "royuan-fun60",
        "sparklink-rk-c87",
    ] {
        let card = cards
            .iter()
            .find(|c| c.key.contains(wanted))
            .unwrap_or_else(|| panic!("manca il simulatore {wanted}"));
        let mut kb = connect(&worker, &card.key, &folder);
        let layer = kb.keys.layer.clone();
        let layout = kb.snapshot.layout.clone().unwrap();
        let slot_of = |usage| layout.keys.iter().find(|k| k.usage == usage).unwrap().slot;

        // Rimappa A → Ctrl+B.
        let a = slot_of(4);
        // Il driver SparkLink scrive solo il codice del tasto, senza modificatori.
        let modifiers = u8::from(wanted != "sparklink-rk-c87");
        let action = json!({ "kind": "keyboard", "usage": 5, "modifiers": modifiers });
        let mut expected = kb.snapshot.keymaps[&layer].slots.clone();
        expected.insert(a.to_string(), action.clone());
        kb.set_key(&layer, a, action);
        kb.apply(KbPage::Tasti);
        pump(&mut kb, &worker);
        assert_eq!(kb.draft_count(KbPage::Tasti), 0, "{wanted}");

        // Attuazione di W.
        kb.select_magnetic(|u| u == 26);
        let w = slot_of(26);
        let travel = kb.snapshot.magnetic.as_ref().unwrap().travel.clone();
        let steps = ((travel.max - travel.min) / travel.step / 3.0).round();
        let depth = ((travel.min + steps * travel.step) * 100.0).round() / 100.0;
        kb.set_magnetic("actuationMm", json!(depth));
        kb.apply(KbPage::Magnetici);
        pump(&mut kb, &worker);

        // Cambia effetto.
        let catalog = kb.snapshot.rgb_catalog.clone().unwrap();
        let mut rgb = kb.snapshot.rgb.clone().unwrap();
        let effect = catalog
            .effects
            .iter()
            .find(|e| e.id != rgb.effect && e.controls.color)
            .expect("un altro effetto");
        rgb.effect = effect.id;
        rgb.colorful = false;
        rgb.color = crate::keyboard::KbColor::from_rgb([255, 0, 0]);
        kb.set_rgb_draft(rgb);
        kb.apply(KbPage::Luci);
        pump(&mut kb, &worker);
        assert_eq!(kb.draft_count(KbPage::Luci), 0, "{wanted}");

        // Rilettura con un driver nuovo.
        worker.send(KbCmd::Reread(card.key.clone()));
        let KbEvent::Reread(Ok(read)) = worker.recv() else {
            panic!("{wanted}: rilettura");
        };
        assert_eq!(read.keymaps[&layer].slots, expected, "{wanted}: tasti");
        let value = read.magnetic.as_ref().unwrap().slots[&w.to_string()].actuation_mm;
        assert!((value - depth).abs() < 0.011, "{wanted}: {value} != {depth}");
        assert_eq!(read.rgb.as_ref().unwrap().effect, effect.id, "{wanted}");
        assert!(read.read_errors.is_empty(), "{wanted}: {:?}", read.read_errors);
        println!("{wanted}: tasto, attuazione {depth} mm ed effetto {} riletti", effect.name);
    }
    worker.send(KbCmd::Shutdown);
}

#[test]
#[ignore = "screenshot: SHOTS_DIR=… e openkey/dist/bundle-sim.js"]
fn screenshot_delle_pagine_tastiera() {
    let Ok(dir) = std::env::var("SHOTS_DIR") else {
        eprintln!("Test saltato: manca SHOTS_DIR.");
        return;
    };
    let Some(worker) = simulator() else {
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    worker.send(KbCmd::Scan);
    let KbEvent::Scanned(cards) = worker.recv() else {
        panic!("scansione");
    };
    let folder = std::env::temp_dir().join("mcc-shots");
    let file = folder.join("settings.json");
    let mut app = App::build_state(Settings::load(file));
    app.view = ViewMode::Keyboard;
    let small = WINDOWS[0];
    let wide = WINDOWS[1];
    use KbPage::*;
    // (tastiera, pagina, finestra, scorrimento, tipo di azione aperta)
    type Shot = (&'static str, KbPage, (f32, f32), f32, &'static str);
    let shots: &[Shot] = &[
        ("royuan-fun60", Tasti, small, 0.0, "keyboard"),
        ("royuan-fun60", Tasti, small, 420.0, "keyboard"),
        ("sonix-ak980", Tasti, small, 0.0, "tap-hold"),
        ("sonix-ak680-he", Tasti, wide, 300.0, "dynamic"),
        ("royuan-fun60", Magnetici, small, 0.0, ""),
        ("sparklink-rk-c87", Magnetici, wide, 0.0, ""),
        ("sparklink-rk-c87", Magnetici, wide, 500.0, ""),
        ("sparklink-rk-c87", Avanzate, small, 0.0, ""),
        ("vial", Avanzate, wide, 0.0, ""),
        ("royuan-fun60", Luci, small, 0.0, ""),
        ("royuan-fun60", Luci, small, 520.0, ""),
        ("hub-f87s", Luci, wide, 600.0, ""),
        ("keychron-he", Macro, small, 0.0, ""),
        ("sonix-ak980", Impostazioni, small, 0.0, ""),
        ("sonix-ak980", Impostazioni, small, 600.0, ""),
        ("vial", Impostazioni, wide, 0.0, ""),
        ("via-senza-definizione", Tasti, small, 0.0, ""),
        ("via-senza-definizione", Impostazioni, small, 0.0, ""),
        ("royuan-fun60", Backup, small, 0.0, ""),
        ("royuan-fun60", Polling, small, 0.0, ""),
        ("royuan-fun60", Batteria, small, 0.0, ""),
        ("madlions-mad68", Tasti, small, 0.0, ""),
        ("bytech-f75", Tasti, small, 0.0, ""),
    ];
    for (n, (board, page, size, scroll, kind)) in shots.iter().enumerate() {
        let Some(card) = cards.iter().find(|c| c.key.contains(board)) else {
            panic!("manca {board}");
        };
        let mut kb = connect(&worker, &card.key, &folder);
        if *board == "vial" {
            kb.send("setDefinition", json!({ "fromKeyboard": true }));
            pump(&mut kb, &worker);
            kb.status = None;
        }
        kb.page = *page;
        if let Some(layout) = kb.snapshot.layout.clone() {
            let slot = |usage| layout.keys.iter().find(|k| k.usage == usage).map(|k| k.slot);
            if let Some(a) = slot(4) {
                if !kind.is_empty() {
                    kb.keys.selection.insert(a);
                    kb.keys.form.kind = kind.to_string();
                    let b = json!({ "kind": "keyboard", "usage": 41, "modifiers": 0 });
                    kb.set_key(&kb.keys.layer.clone(), slot(26).unwrap_or(a), b);
                }
                if *page == Magnetici {
                    kb.select_magnetic(|u| matches!(u, 26 | 4 | 22 | 7));
                }
                if *page == Luci {
                    if let Some(light) = layout.keys.iter().find(|k| k.usage == 4).and_then(|k| k.light) {
                        kb.paint_light(light, [255, 220, 0]);
                    }
                }
            }
        }
        if *page == Macro {
            let mut list = kb.macro_list();
            list[0].events = vec![
                json!({ "type": "key", "usage": 4, "down": true }),
                json!({ "type": "delay", "ms": 30 }),
                json!({ "type": "key", "usage": 4, "down": false }),
                json!({ "type": "mouse", "button": "left", "down": true }),
            ];
            kb.set_macros(list);
        }
        if *page == Avanzate && *board == "vial" {
            kb.adv.open_first_tap_dance();
        }
        app.kb_ui = Some(kb);
        let name = format!("{n:02}-{board}-{}.png", page.title().replace(' ', "-"));
        let path = std::path::Path::new(&dir).join(name);
        crate::shots::scatta(*size, *scroll, &path, |ctx| shell::draw(&mut app, ctx));
    }
    worker.send(KbCmd::Shutdown);
}
