//! Design token unici dell'app.
//!
//! Colori, spaziature, raggi, tipografia, ombre e tempi vivono solo qui.
//! Nessun componente deve contenere un valore grezzo: usa questi nomi.
//!
//! Nota egui: il line-height e il letter-spacing non sono impostabili per
//! singola etichetta. I token restano la misura di riferimento del design.

// Transitorio: i componenti in arrivo consumano i token ancora inutilizzati.
#![allow(dead_code)]

use eframe::egui::Color32;

// ---------------------------------------------------------------------------
// Colori
// ---------------------------------------------------------------------------
pub mod color {
    // Sfondi.
    pub const BG_BASE: [u8; 4] = [0x00, 0x00, 0x00, 0xFF];
    pub const BG_SIDEBAR: [u8; 4] = [0x0A, 0x0A, 0x0A, 0xFF];
    pub const BG_SURFACE: [u8; 4] = [0x11, 0x11, 0x11, 0xFF];
    pub const BG_ELEVATED: [u8; 4] = [0x1A, 0x1A, 0x1A, 0xFF];
    pub const BG_INPUT: [u8; 4] = [0x0A, 0x0A, 0x0A, 0xFF];

    // Bordi.
    pub const BORDER_SUBTLE: [u8; 4] = [0x22, 0x22, 0x22, 0xFF];
    pub const BORDER_STRONG: [u8; 4] = [0x3A, 0x3A, 0x3A, 0xFF];
    pub const BORDER_FOCUS: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];

    // Testo.
    pub const TEXT_PRIMARY: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];
    pub const TEXT_SECONDARY: [u8; 4] = [0xA3, 0xA3, 0xA3, 0xFF];
    /// Il valore richiesto #6B6B6B non arriva a 4.5:1 sui grigi di superficie:
    /// è stato schiarito al minimo utile (#848484 = 4.66:1 su bg-elevated).
    pub const TEXT_TERTIARY: [u8; 4] = [0x84, 0x84, 0x84, 0xFF];
    pub const TEXT_ON_ACCENT: [u8; 4] = [0x00, 0x00, 0x00, 0xFF];
    pub const WHITE: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];

    // "Accento" = bianco.
    pub const ACCENT: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];
    pub const ACCENT_HOVER: [u8; 4] = [0xE5, 0xE5, 0xE5, 0xFF];
    pub const ACCENT_PRESSED: [u8; 4] = [0xCC, 0xCC, 0xCC, 0xFF];

    /// Unico colore fuori dal bianco e nero: solo testo/icona di errore e azioni distruttive.
    pub const DANGER: [u8; 4] = [0xFF, 0x45, 0x3A, 0xFF];

    /// Punto disconnesso: solo bordo, nessun riempimento.
    pub const DOT_OFF: [u8; 4] = [0x6B, 0x6B, 0x6B, 0xFF];

    /// Overlay funzionale delle modali: nero 85%.
    pub const OVERLAY: [u8; 4] = [0x00, 0x00, 0x00, 0xD9];
}

/// Converte un token colore in `Color32`.
pub fn color(bytes: [u8; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(bytes[0], bytes[1], bytes[2], bytes[3])
}

// ---------------------------------------------------------------------------
// Tipografia
// ---------------------------------------------------------------------------
pub mod font {
    pub const FAMILY_REGULAR: &str = "Inter-Regular";
    pub const FAMILY_MEDIUM: &str = "Inter-Medium";
    pub const FAMILY_SEMIBOLD: &str = "Inter-SemiBold";

    pub const DISPLAY_SIZE: f32 = 28.0;
    pub const DISPLAY_LINE: f32 = 1.2;
    pub const DISPLAY_TRACK: f32 = -0.02;

    pub const H1_SIZE: f32 = 20.0;
    pub const H1_LINE: f32 = 1.3;
    pub const H1_TRACK: f32 = -0.01;

    pub const H2_SIZE: f32 = 15.0;
    pub const H2_LINE: f32 = 1.4;

    pub const BODY_SIZE: f32 = 14.0;
    pub const BODY_LINE: f32 = 1.5;

    pub const LABEL_SIZE: f32 = 13.0;
    pub const LABEL_LINE: f32 = 1.4;

    pub const CAPTION_SIZE: f32 = 12.0;
    pub const CAPTION_LINE: f32 = 1.4;

    pub const OVERLINE_SIZE: f32 = 11.0;
    pub const OVERLINE_TRACK: f32 = 0.08;

    pub const WEIGHT_REGULAR: u16 = 400;
    pub const WEIGHT_MEDIUM: u16 = 500;
    pub const WEIGHT_SEMIBOLD: u16 = 600;
}

// ---------------------------------------------------------------------------
// Spaziatura (scala a base 4)
// ---------------------------------------------------------------------------
pub const SPACE_1: f32 = 4.0;
pub const SPACE_2: f32 = 8.0;
pub const SPACE_3: f32 = 12.0;
pub const SPACE_4: f32 = 16.0;
pub const SPACE_5: f32 = 20.0;
pub const SPACE_6: f32 = 24.0;
pub const SPACE_8: f32 = 32.0;
pub const SPACE_10: f32 = 40.0;
pub const SPACE_12: f32 = 48.0;
pub const SPACE_16: f32 = 64.0;

pub const PAGE_PAD: f32 = SPACE_8;
pub const CARD_PAD: f32 = SPACE_5;
pub const CARD_GAP: f32 = SPACE_4;
pub const LABEL_GAP: f32 = SPACE_2;
pub const ROW_GAP: f32 = SPACE_1;
pub const SECTION_GAP: f32 = SPACE_6;

// ---------------------------------------------------------------------------
// Raggi
// ---------------------------------------------------------------------------
pub const RADIUS_SM: f32 = 6.0;
pub const RADIUS_MD: f32 = 10.0;
pub const RADIUS_LG: f32 = 14.0;
pub const RADIUS_XL: f32 = 20.0;
/// egui richiede un `u8`: 255 su un elemento basso equivale a un pill.
pub const RADIUS_FULL: u8 = 255;

// ---------------------------------------------------------------------------
// Geometria e misure
// ---------------------------------------------------------------------------
pub const SIDEBAR_W: f32 = 240.0;
pub const PANEL_W: f32 = 360.0;
pub const TOPBAR_H: f32 = 64.0;
pub const MIN_WINDOW_W: f32 = 1100.0;
pub const MIN_WINDOW_H: f32 = 680.0;
pub const INITIAL_WINDOW_W: f32 = 1240.0;
pub const INITIAL_WINDOW_H: f32 = 780.0;
pub const DRAWER_BREAKPOINT: f32 = 1280.0;

pub const NAV_H: f32 = 40.0;
pub const NAV_ITEM_GAP: f32 = 2.0;
pub const SETTING_ROW_H: f32 = 56.0;
pub const BUTTON_H: f32 = 36.0;
pub const BUTTON_SM_H: f32 = 30.0;
pub const BUTTON_LG_H: f32 = 44.0;
pub const ICON_BTN: f32 = 36.0;
pub const ICON_BTN_SM: f32 = 30.0;

pub const TOGGLE_W: f32 = 36.0;
pub const TOGGLE_H: f32 = 20.0;
pub const TOGGLE_KNOB: f32 = 16.0;

pub const SLIDER_H: f32 = 40.0;
pub const SLIDER_TRACK_H: f32 = 4.0;
pub const SLIDER_THUMB: f32 = 14.0;
pub const SLIDER_TICK: f32 = 4.0;
pub const SLIDER_TICK_MAX: i32 = 12;
pub const SLIDER_TICK_CAP: i32 = 40;
pub const SLIDER_READOUT_H: f32 = 28.0;
pub const READOUT_W: f32 = 96.0;
pub const THUMB_DRAG_SCALE: f32 = 1.1;

pub const SEGMENT_H: f32 = 34.0;
pub const SEGMENT_INSET: f32 = 3.0;
pub const MENU_ROW_H: f32 = 34.0;
pub const MODAL_W: f32 = 480.0;
pub const TOOLTIP_PAD_Y: f32 = 6.0;

pub const BADGE_H: f32 = 22.0;
pub const BADGE_DOT: f32 = 6.0;
pub const HOTSPOT_D: f32 = 14.0;
pub const HOTSPOT_SIZE: f32 = 22.0;
pub const LED_D: f32 = 8.0;
pub const DOT_D: f32 = 6.0;

pub const BORDER_W: f32 = 1.0;
pub const FOCUS_W: f32 = 2.0;
pub const SCROLLBAR_W: f32 = 8.0;

pub const DEVICE_CARD_W: f32 = 280.0;
pub const DEVICE_CARD_IMG_H: f32 = 160.0;

/// Icone (Lucide): 20 nella sidebar, 18 nei bottoni, 16 inline, 14 nei badge.
pub const ICON_SIDEBAR: f32 = 20.0;
pub const ICON_BUTTON: f32 = 18.0;
pub const ICON_INLINE: f32 = 16.0;
pub const ICON_BADGE: f32 = 14.0;
pub const ICON_STROKE: f32 = 1.75;
pub const ICON_GRID: f32 = 24.0;

// ---------------------------------------------------------------------------
// Layout della shell e delle pagine
// ---------------------------------------------------------------------------
pub const LOGO_SIZE: f32 = 28.0;
pub const PROFILE_SELECT_W: f32 = 180.0;
pub const SHOWCASE_MAX_W: f32 = 900.0;
pub const SHOWCASE_MIN_H: f32 = 320.0;
pub const SHOWCASE_CANVAS_RATIO: f32 = 0.62;
pub const IMAGE_MAX_RATIO: f32 = 0.60;
pub const IMAGE_CENTER_Y: f32 = 0.47;
pub const STATUS_BADGE_H: f32 = 28.0;
pub const STATUS_BADGE_GAP: f32 = 8.0;
pub const CANVAS_MIN_H: f32 = 280.0;
pub const CANVAS_MAX_H: f32 = 560.0;
pub const CALLOUT_Y: f32 = 0.30;
pub const CALLOUT_X: f32 = 0.10;
pub const PANEL_FOOTER_H: f32 = 64.0;
pub const REMAP_ROW_H: f32 = 56.0;
pub const ROW_INSET: f32 = 16.0;
pub const STEP_LIST_H: f32 = 240.0;
pub const FIELD_W_SM: f32 = 72.0;
pub const FIELD_W_STEP: f32 = 80.0;
pub const FIELD_W_MD: f32 = 88.0;
pub const FIELD_W_LG: f32 = 104.0;
pub const FIELD_W_DPI: f32 = 112.0;
pub const EMPTY_CIRCLE: f32 = 72.0;
pub const EMPTY_ICON: f32 = 40.0;
pub const SKELETON_BAND: f32 = 0.25;
pub const SKELETON_SPEED: f32 = 220.0;

// ---------------------------------------------------------------------------
// Movimento
// ---------------------------------------------------------------------------
pub mod motion {
    pub const FAST: f32 = 0.12;
    pub const BASE: f32 = 0.18;
    pub const SLOW: f32 = 0.28;
    pub const TOOLTIP_DELAY: f32 = 0.4;
    pub const TOAST_DURATION: f32 = 3.0;

    /// cubetti di controllo della curva cubic-bezier(0.2, 0, 0, 1).
    pub const BEZIER_X1: f32 = 0.2;
    pub const BEZIER_Y1: f32 = 0.0;
    pub const BEZIER_X2: f32 = 0.0;
    pub const BEZIER_Y2: f32 = 1.0;

    /// Curva standard del design, da 0 a 1.
    pub fn ease(t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        let mut u = t;
        for _ in 0..4 {
            let x = bezier_axis(u, BEZIER_X1, BEZIER_X2);
            let dx = bezier_derivative(u, BEZIER_X1, BEZIER_X2);
            if dx.abs() < f32::EPSILON {
                break;
            }
            u = (u - (x - t) / dx).clamp(0.0, 1.0);
        }
        bezier_axis(u, BEZIER_Y1, BEZIER_Y2)
    }

    fn bezier_axis(t: f32, a: f32, b: f32) -> f32 {
        let v = 1.0 - t;
        3.0 * v * v * t * a + 3.0 * v * t * t * b + t * t * t
    }

    fn bezier_derivative(t: f32, a: f32, b: f32) -> f32 {
        let v = 1.0 - t;
        3.0 * v * v * a + 6.0 * v * t * (b - a) + 3.0 * t * t * (1.0 - b)
    }
}

