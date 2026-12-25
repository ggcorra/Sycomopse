//! Pagina "Avanzate" del mouse: le impostazioni dichiarate dal driver.

use crate::app::App;
use crate::impostazioni::{self, Impostazione};
use crate::ui::theme::{tokens, Theme};
use crate::views::common::status;
use eframe::egui::{self, Ui};

/// Larghezza massima delle righe: oltre, etichetta e controllo si allontanano troppo.
const LARGHEZZA: f32 = 640.0;

pub(crate) fn page(app: &mut App, ui: &mut Ui) {
    let theme = Theme::load(ui.ctx());
    // Il DPI singolo resta nella pagina Sensore; i livelli del mouse non
    // hanno un equivalente lì, quindi il gruppo DPI si mostra tutto.
    let elenco: Vec<Impostazione> = app
        .mouse_settings
        .iter()
        .filter(|voce| voce.group != "Illuminazione")
        .cloned()
        .collect();
    let mut modifica = None;
    egui::ScrollArea::vertical()
        .id_salt("avanzate")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(tokens::SPACE_5);
            ui.horizontal(|ui| {
                ui.add_space(tokens::PAGE_PAD);
                ui.vertical(|ui| {
                    ui.set_width((ui.available_width() - tokens::PAGE_PAD).min(LARGHEZZA));
                    if app.mouse_writes > 0 {
                        status(ui, "Comunicazione con il mouse...", true);
                    } else if let Some(errore) = &app.mouse_settings_error {
                        status(ui, errore, false);
                    }
                    modifica = impostazioni::pannello(
                        ui,
                        &theme,
                        &elenco,
                        &mut app.mouse_bozze,
                        app.mouse_writes > 0,
                    );
                    ui.add_space(tokens::SPACE_8);
                });
            });
        });
    if let Some((id, value)) = modifica {
        app.write_mouse_setting(id, value);
    }
}

#[cfg(test)]
mod tests {
    use crate::app::{App, Page, ViewMode};
    use crate::device::DeviceInfo;
    use crate::settings::Settings;
    use crate::ui::{shell, theme, tokens};
    use eframe::egui;
    use serde_json::json;
    use std::path::PathBuf;

    const FINESTRE: [(f32, f32); 3] = [
        (tokens::MIN_WINDOW_W, tokens::MIN_WINDOW_H),
        (tokens::INITIAL_WINDOW_W, tokens::INITIAL_WINDOW_H),
        (1600.0, 1000.0),
    ];

    fn app(nome: &str, quante: usize) -> App {
        let file: PathBuf = std::env::temp_dir()
            .join(format!("mcc-avanzate-{}-{nome}", std::process::id()))
            .join("settings.json");
        let mut app = App::build_state(Settings::load(file));
        app.device_connected = true;
        app.device_connecting = false;
        app.device_product = "Razer DeathAdder V3 Pro".into();
        app.device_brand = "Razer".into();
        let modelli = [
            json!({"group": "DPI", "label": "DPI livello 1", "kind": "range", "value": 400,
                   "min": 100, "max": 30000, "step": 50, "unit": "DPI"}),
            json!({"group": "Sensore", "label": "Motion Sync", "kind": "bool", "value": false}),
            json!({"group": "Energia", "label": "Sospensione dopo", "kind": "select", "value": 300,
                   "options": [{"value": 60, "label": "1 min"}, {"value": 300, "label": "5 min"}]}),
            json!({"group": "Ripristino", "label": "Ripristino di fabbrica", "kind": "action",
                   "value": null,
                   "note": "Cancella tutte le impostazioni salvate sul mouse."}),
            json!({"group": "Illuminazione", "label": "Logo: colore", "kind": "color",
                   "value": null}),
        ];
        app.mouse_settings = (0..quante)
            .map(|i| {
                let mut voce = modelli[i % modelli.len()].clone();
                voce["id"] = json!(format!("v{i}"));
                voce["writable"] = json!(true);
                serde_json::from_value(voce).unwrap()
            })
            .collect();
        app.view = ViewMode::Mouse;
        app.page = Page::Avanzate;
        app
    }

    #[test]
    fn disegna_con_zero_una_e_molte_voci() {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        for quante in [0, 1, 40] {
            let mut app = app("disegno", quante);
            assert_eq!(app.has_advanced(), quante > 0);
            for (w, h) in FINESTRE {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(w, h),
                    )),
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| shell::draw(&mut app, ctx));
            }
        }
    }

    #[test]
    fn esito_di_una_scrittura() {
        let mut app = app("esito", 5);
        app.device_key = "k".into();
        app.write_mouse_setting("v1".into(), json!(true));
        assert_eq!(app.mouse_writes, 1);
        // La luce del mouse arriva alla pagina Illuminazione.
        assert_eq!(app.luci_esterne()[0].impostazioni.len(), 1);
        let info = DeviceInfo {
            key: "k".into(),
            settings: app.mouse_settings[..2].to_vec(),
            ..DeviceInfo::default()
        };
        app.apply_settings(
            Some(Box::new(info)),
            Some("Modifica non riuscita: no".into()),
        );
        assert_eq!(app.mouse_writes, 0);
        assert_eq!(app.mouse_settings.len(), 2);
        assert!(app
            .toast
            .as_ref()
            .unwrap()
            .0
            .contains("Modifica non riuscita"));
        assert!(app.luci_esterne().is_empty());
        app.apply_settings(
            Some(Box::new(DeviceInfo {
                key: "k".into(),
                ..DeviceInfo::default()
            })),
            None,
        );
        assert!(
            app.page == Page::Dpi,
            "senza impostazioni la pagina si chiude"
        );
    }

    #[test]
    #[ignore = "genera screenshot: SHOTS_DIR=/cartella cargo test avanzate::tests::screenshot -- --ignored"]
    fn screenshot() {
        let dir = std::env::var("SHOTS_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| std::env::temp_dir().join("mcc-avanzate-shots"));
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = app("shots", 30);
        for (misura, scorri, nome) in [
            (FINESTRE[0], 0.0, "11-avanzate.png"),
            (FINESTRE[0], 4000.0, "12-avanzate-fondo.png"),
            (FINESTRE[2], 0.0, "13-avanzate-grande.png"),
        ] {
            crate::shots::scatta(misura, scorri, &dir.join(nome), |ctx| {
                shell::draw(&mut app, ctx);
            });
        }
    }
}
