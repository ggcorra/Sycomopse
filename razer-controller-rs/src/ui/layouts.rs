//! Tasti e posizioni degli hotspot per ogni mouse.
//!
//! Le coordinate sono percentuali (0..1) rispetto al rettangolo del mouse in
//! vetrina: la foto ritagliata sul bordo trasparente, oppure la sagoma di
//! riserva. Ogni modello ha i suoi tasti: quelli che l'app rimappa e i tasti
//! fisici che Windows non consegna al hook, segnati ma non modificabili.

/// Un tasto rimappabile: identificativo, nome mostrato e posizione.
#[derive(Clone, Copy)]
pub struct Hotspot {
    pub id: &'static str,
    pub name: &'static str,
    pub x: f32,
    pub y: f32,
}

/// Un tasto fisico del mouse che l'app non può rimappare.
#[derive(Clone, Copy)]
pub struct FixedButton {
    pub name: &'static str,
    /// Punto sulla foto; `None` se il tasto non si vede (es. sotto il mouse).
    pub pos: Option<(f32, f32)>,
}

/// Tasti e posizioni di un modello.
pub struct MouseLayout {
    /// `vid:pid` in minuscolo, come `HidInterfaceInfo.key`.
    pub ids: &'static [&'static str],
    /// Nomi prodotto (minuscoli) per i modelli con lo stesso corpo.
    pub names: &'static [&'static str],
    /// Tasti rimappabili, nell'ordine dei numeri in vetrina.
    pub buttons: &'static [Hotspot],
    /// Tasti fisici non rimappabili, segnati in vetrina.
    pub fixed: &'static [FixedButton],
    /// Punto della lettura in vetrina (Sensore, Polling, Batteria).
    pub info: (f32, f32),
}

const fn btn(id: &'static str, name: &'static str, x: f32, y: f32) -> Hotspot {
    Hotspot { id, name, x, y }
}

const fn fixed(name: &'static str, x: f32, y: f32) -> FixedButton {
    FixedButton {
        name,
        pos: Some((x, y)),
    }
}

/// Tasto non rimappabile senza un punto nella foto (sotto il mouse o
/// sagoma di riserva senza foto).
const fn unmarked(name: &'static str) -> FixedButton {
    FixedButton { name, pos: None }
}

const LEFT: &str = "Pulsante sinistro";
const RIGHT: &str = "Pulsante destro";
const MIDDLE: &str = "Rotellina";
const BACK: &str = "Laterale indietro";
const FORWARD: &str = "Laterale avanti";

// ---------------------------------------------------------------------------
// Razer Viper V3 Pro
// ---------------------------------------------------------------------------
const VIPER_BUTTONS: &[Hotspot] = &[
    btn("button_left", LEFT, 0.27, 0.22),
    btn("button_right", RIGHT, 0.73, 0.22),
    btn("button_middle", MIDDLE, 0.505, 0.22),
    btn("button_x1", BACK, 0.048, 0.548),
    btn("button_x2", FORWARD, 0.043, 0.395),
];
const VIPER_FIXED: &[FixedButton] = &[unmarked("Tasto DPI / accensione · sotto il mouse")];

// ---------------------------------------------------------------------------
// Logitech G502 X Plus
// ---------------------------------------------------------------------------
const G502_BUTTONS: &[Hotspot] = &[
    btn("button_left", "Pulsante sinistro (G1)", 0.35, 0.29),
    btn("button_right", "Pulsante destro (G2)", 0.80, 0.28),
    btn("button_middle", "Rotellina (G3)", 0.573, 0.255),
    btn("button_x1", "Laterale indietro (G4)", 0.127, 0.525),
    btn("button_x2", "Laterale avanti (G5)", 0.113, 0.465),
];
const G502_FIXED: &[FixedButton] = &[
    fixed("G8 · DPI su", 0.21, 0.185),
    fixed("G7 · DPI giù", 0.15, 0.34),
    fixed("G6 · DPI shift", 0.148, 0.462),
    fixed("G9 · Profilo", 0.586, 0.487),
    fixed("Modalità rotellina", 0.584, 0.402),
    fixed("Rotellina sinistra", 0.495, 0.262),
    fixed("Rotellina destra", 0.65, 0.262),
];

// ---------------------------------------------------------------------------
// Logitech PRO X2 / PRO X3 SUPERSTRIKE (HITS)
// ---------------------------------------------------------------------------
const SUPERSTRIKE_X2_BUTTONS: &[Hotspot] = &[
    btn("button_left", LEFT, 0.237, 0.232),
    btn("button_right", RIGHT, 0.736, 0.232),
    btn("button_middle", MIDDLE, 0.506, 0.220),
    btn("button_x1", BACK, 0.042, 0.545),
    btn("button_x2", FORWARD, 0.030, 0.365),
];
const SUPERSTRIKE_X3_BUTTONS: &[Hotspot] = &[
    btn("button_left", LEFT, 0.283, 0.230),
    btn("button_right", RIGHT, 0.733, 0.230),
    btn("button_middle", MIDDLE, 0.500, 0.192),
    btn("button_x1", BACK, 0.038, 0.559),
    btn("button_x2", FORWARD, 0.027, 0.363),
];

// ---------------------------------------------------------------------------
// Lamzu Maya X
// ---------------------------------------------------------------------------
const MAYA_BUTTONS: &[Hotspot] = &[
    btn("button_left", LEFT, 0.25, 0.22),
    btn("button_right", RIGHT, 0.75, 0.22),
    btn("button_middle", MIDDLE, 0.51, 0.19),
    btn("button_x1", BACK, 0.05, 0.534),
    btn("button_x2", FORWARD, 0.033, 0.378),
];
const MAYA_FIXED: &[FixedButton] = &[unmarked("Tasto DPI · sotto il mouse")];

// ---------------------------------------------------------------------------
// Endgame Gear XM2 8K (la foto include il cavo in alto)
// ---------------------------------------------------------------------------
const XM2_BUTTONS: &[Hotspot] = &[
    btn("button_left", LEFT, 0.26, 0.45),
    btn("button_right", RIGHT, 0.74, 0.45),
    btn("button_middle", MIDDLE, 0.505, 0.395),
    btn("button_x1", BACK, 0.05, 0.678),
    btn("button_x2", FORWARD, 0.035, 0.555),
];
const XM2_FIXED: &[FixedButton] = &[unmarked("Tasto CPI / polling · sotto il mouse")];

// ---------------------------------------------------------------------------
// WLMouse Beast Max
// ---------------------------------------------------------------------------
const WLMOUSE_BUTTONS: &[Hotspot] = &[
    btn("button_left", LEFT, 0.25, 0.21),
    btn("button_right", RIGHT, 0.75, 0.21),
    btn("button_middle", MIDDLE, 0.505, 0.21),
    btn("button_x1", BACK, 0.04, 0.50),
    btn("button_x2", FORWARD, 0.03, 0.38),
];

// ---------------------------------------------------------------------------
// Finalmouse UltralightX
// ---------------------------------------------------------------------------
const ULX_BUTTONS: &[Hotspot] = &[
    btn("button_left", LEFT, 0.25, 0.22),
    btn("button_right", RIGHT, 0.75, 0.22),
    btn("button_middle", MIDDLE, 0.50, 0.185),
    btn("button_x1", BACK, 0.04, 0.50),
    btn("button_x2", FORWARD, 0.038, 0.452),
];

// ---------------------------------------------------------------------------
// Finalmouse Starlight X (TMR)
// ---------------------------------------------------------------------------
const STARLIGHT_X_BUTTONS: &[Hotspot] = &[
    btn("button_left", LEFT, 0.25, 0.22),
    btn("button_right", RIGHT, 0.75, 0.22),
    btn("button_middle", MIDDLE, 0.50, 0.185),
    btn("button_x1", BACK, 0.04, 0.50),
    btn("button_x2", FORWARD, 0.038, 0.452),
];

// ---------------------------------------------------------------------------
// SteelSeries Rival 3 Wireless (senza foto: sagoma di riserva)
// ---------------------------------------------------------------------------
const RIVAL3_BUTTONS: &[Hotspot] = &[
    btn("button_left", LEFT, 0.26, 0.17),
    btn("button_right", RIGHT, 0.74, 0.17),
    btn("button_middle", MIDDLE, 0.49, 0.16),
    btn("button_x1", BACK, 0.08, 0.62),
    btn("button_x2", FORWARD, 0.08, 0.50),
];
const RIVAL3_FIXED: &[FixedButton] = &[unmarked("Tasto CPI · sotto la rotellina")];

const LAYOUTS: &[MouseLayout] = &[
    MouseLayout {
        ids: &["1532:00c0", "1532:00c1"],
        names: &["viper v3 pro"],
        buttons: VIPER_BUTTONS,
        fixed: VIPER_FIXED,
        info: (0.50, 0.50),
    },
    MouseLayout {
        ids: &["046d:c095", "046d:c099"],
        names: &["g502 x"],
        buttons: G502_BUTTONS,
        fixed: G502_FIXED,
        info: (0.50, 0.58),
    },
    MouseLayout {
        ids: &["046d:c0a8"],
        names: &["pro x2 superstrike", "x2 superstrike"],
        buttons: SUPERSTRIKE_X2_BUTTONS,
        fixed: &[],
        info: (0.50, 0.50),
    },
    MouseLayout {
        ids: &["046d:c0a9"],
        names: &["pro x3 superstrike", "x3 superstrike"],
        buttons: SUPERSTRIKE_X3_BUTTONS,
        fixed: &[],
        info: (0.50, 0.50),
    },
    MouseLayout {
        ids: &["373e:001c", "373e:001d", "373e:001e"],
        names: &["maya x"],
        buttons: MAYA_BUTTONS,
        fixed: MAYA_FIXED,
        info: (0.50, 0.50),
    },
    MouseLayout {
        ids: &["3367:1966"],
        names: &["xm2 8k"],
        buttons: XM2_BUTTONS,
        fixed: XM2_FIXED,
        info: (0.50, 0.68),
    },
    MouseLayout {
        ids: &["36a7:a880", "36a7:a881"],
        names: &["beast x max", "beast max"],
        buttons: WLMOUSE_BUTTONS,
        fixed: &[],
        info: (0.50, 0.55),
    },
    MouseLayout {
        ids: &["37d7:0001"],
        names: &["ultralightx", "ultralight x"],
        buttons: ULX_BUTTONS,
        fixed: &[],
        info: (0.50, 0.50),
    },
    MouseLayout {
        ids: &["361d:0300", "361d:0301", "361d:0310", "361d:0311"],
        names: &["starlight x"],
        buttons: STARLIGHT_X_BUTTONS,
        fixed: &[],
        info: (0.50, 0.50),
    },
    MouseLayout {
        ids: &["1038:1830", "1038:1872"],
        names: &["rival 3 wireless", "rival 3"],
        buttons: RIVAL3_BUTTONS,
        fixed: RIVAL3_FIXED,
        info: (0.50, 0.42),
    },
];

/// Posizioni valide per la sagoma di riserva e per i modelli senza layout.
pub static FALLBACK: MouseLayout = MouseLayout {
    ids: &[],
    names: &[],
    buttons: &[
        btn("button_left", LEFT, 0.26, 0.17),
        btn("button_right", RIGHT, 0.74, 0.17),
        btn("button_middle", MIDDLE, 0.49, 0.16),
        btn("button_x1", BACK, 0.08, 0.62),
        btn("button_x2", FORWARD, 0.08, 0.50),
    ],
    fixed: &[],
    info: (0.50, 0.42),
};

/// Layout del mouse: prima per `vid:pid`, poi per nome prodotto.
pub fn for_device(key: &str, product: &str) -> &'static MouseLayout {
    let key = key.trim().to_ascii_lowercase();
    let name = product.trim().to_ascii_lowercase();
    LAYOUTS
        .iter()
        .find(|layout| {
            layout.ids.iter().any(|id| *id == key)
                || layout.names.iter().any(|part| name.contains(part))
        })
        .unwrap_or(&FALLBACK)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_have_standard_buttons_inside_the_mouse() {
        for layout in LAYOUTS.iter().chain(std::iter::once(&FALLBACK)) {
            let ids: Vec<&str> = layout.buttons.iter().map(|b| b.id).collect();
            assert_eq!(
                ids,
                ["button_left", "button_right", "button_middle", "button_x1", "button_x2"]
            );
            let x1 = layout.buttons.iter().find(|b| b.id == "button_x1").unwrap();
            let x2 = layout.buttons.iter().find(|b| b.id == "button_x2").unwrap();
            // Indietro è il tasto sotto, avanti quello sopra.
            assert!(x1.y > x2.y, "laterali invertiti in {:?}", layout.ids);
            for b in layout.buttons {
                assert!((0.0..=1.0).contains(&b.x) && (0.0..=1.0).contains(&b.y));
            }
            for f in layout.fixed {
                if let Some((x, y)) = f.pos {
                    assert!((0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y));
                }
            }
            assert!((0.0..=1.0).contains(&layout.info.0));
            assert!((0.0..=1.0).contains(&layout.info.1));
        }
    }

    #[test]
    fn matches_device_by_id_or_name() {
        assert_eq!(
            for_device("1532:00c1", "Mouse").ids,
            &["1532:00c0", "1532:00c1"]
        );
        assert_eq!(
            for_device("", "Logitech G502 X Plus").ids,
            &["046d:c095", "046d:c099"]
        );
                assert_eq!(for_device("046d:c0a8", "Mouse").ids, &["046d:c0a8"]);
        assert_eq!(for_device("046d:c0a9", "Mouse").ids, &["046d:c0a9"]);
        assert_eq!(for_device("373E:001E", "MAYA X").ids, &["373e:001c", "373e:001d", "373e:001e"]);
        assert_eq!(for_device("373e:001d", "Mouse").ids[0], "373e:001c");
        assert_eq!(for_device("36a7:a881", "Mouse").ids[0], "36a7:a880");
        assert_eq!(for_device("361d:0310", "Mouse").ids[0], "361d:0300");
        assert_eq!(for_device("1038:1872", "Mouse").ids[0], "1038:1830");
        assert!(std::ptr::eq(
            for_device("0000:0000", "Mouse sconosciuto"),
            &FALLBACK
        ));
    }
}
