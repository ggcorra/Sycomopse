//! Design token unici dell'app.
//!
//! Colori, spaziature, raggi, tipografia e tempi vivono solo qui.
//! Nessun componente deve contenere un valore grezzo: usa questi nomi.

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

    // Testo.
    pub const TEXT_PRIMARY: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];
    pub const TEXT_SECONDARY: [u8; 4] = [0xA3, 0xA3, 0xA3, 0xFF];
    /// Il valore richiesto #6B6B6B non arriva a 4.5:1 sui grigi di superficie:
    /// è stato schiarito al minimo utile (#848484 = 4.66:1 su bg-elevated).
    pub const TEXT_TERTIARY: [u8; 4] = [0x84, 0x84, 0x84, 0xFF];
    pub const TEXT_ON_ACCENT: [u8; 4] = [0x00, 0x00, 0x00, 0xFF];

    // "Accento" = bianco.
    pub const ACCENT: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];
    pub const ACCENT_HOVER: [u8; 4] = [0xE5, 0xE5, 0xE5, 0xFF];
    pub const ACCENT_PRESSED: [u8; 4] = [0xCC, 0xCC, 0xCC, 0xFF];

    /// Unico colore fuori dal bianco e nero: solo errore e azioni distruttive.
    pub const DANGER: [u8; 4] = [0xFF, 0x45, 0x3A, 0xFF];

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
    pub const FAMILY_REGULAR: &str = "IBMPlexSans-Regular";
    pub const FAMILY_MEDIUM: &str = "IBMPlexSans-Medium";
    pub const FAMILY_SEMIBOLD: &str = "IBMPlexSans-SemiBold";
    pub const FAMILY_MONO: &str = "JetBrainsMono-Regular";
    pub const FAMILY_MONO_MEDIUM: &str = "JetBrainsMono-Medium";

    /// Valori numerici e letture strumentali.
    pub const DISPLAY_SIZE: f32 = 30.0;
    pub const H1_SIZE: f32 = 20.0;
    pub const H2_SIZE: f32 = 14.0;
    pub const BODY_SIZE: f32 = 13.5;
    pub const LABEL_SIZE: f32 = 13.0;
    pub const CAPTION_SIZE: f32 = 12.0;
    pub const OVERLINE_SIZE: f32 = 10.5;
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
pub const SPACE_12: f32 = 48.0;

pub const PAGE_PAD: f32 = SPACE_8;
pub const CARD_PAD: f32 = SPACE_4;
pub const SECTION_GAP: f32 = SPACE_6;

// ---------------------------------------------------------------------------
// Raggi: spigoli netti, al massimo 2px sui controlli.
// ---------------------------------------------------------------------------
pub const RADIUS_CONTROL: f32 = 2.0;

// ---------------------------------------------------------------------------
// Geometria e misure
// ---------------------------------------------------------------------------
pub const SIDEBAR_W: f32 = 240.0;
pub const PANEL_W: f32 = 360.0;
pub const TOPBAR_H: f32 = 56.0;
pub const MIN_WINDOW_W: f32 = 1100.0;
pub const MIN_WINDOW_H: f32 = 680.0;
pub const INITIAL_WINDOW_W: f32 = 1240.0;
pub const INITIAL_WINDOW_H: f32 = 780.0;
pub const DRAWER_BREAKPOINT: f32 = 1280.0;

pub const NAV_H: f32 = 36.0;
pub const NAV_ITEM_GAP: f32 = 0.0;
pub const BUTTON_H: f32 = 36.0;
pub const BUTTON_SM_H: f32 = 30.0;
pub const ICON_BTN: f32 = 36.0;
pub const ICON_BTN_SM: f32 = 30.0;

pub const TOGGLE_W: f32 = 36.0;
pub const TOGGLE_H: f32 = 20.0;
pub const TOGGLE_KNOB: f32 = 12.0;
pub const TOGGLE_INSET: f32 = 4.0;

pub const SLIDER_H: f32 = 40.0;
pub const SLIDER_TRACK_H: f32 = 4.0;
pub const SLIDER_THUMB_W: f32 = 8.0;
pub const SLIDER_THUMB_H: f32 = 18.0;

pub const SEGMENT_H: f32 = 32.0;
pub const SEGMENT_INSET: f32 = 2.0;
pub const MENU_ROW_H: f32 = 32.0;
pub const MODAL_W: f32 = 480.0;

pub const BADGE_H: f32 = 22.0;
pub const HOTSPOT_SIZE: f32 = 22.0;
/// Tasti fisici non rimappabili: quadratino piccolo in vetrina e elenco.
pub const FIXED_HOTSPOT_SIZE: f32 = 8.0;
pub const FIXED_ROW_H: f32 = 26.0;
/// Punto della lettura in vetrina (Sensore, Polling, Batteria).
pub const ANNOTATION_DOT: f32 = 4.0;
pub const DOT_D: f32 = 6.0;

pub const BORDER_W: f32 = 1.0;
pub const FOCUS_W: f32 = 2.0;
pub const SCROLLBAR_W: f32 = 6.0;

/// Icone: 18 nella sidebar, 18 nei bottoni, 16 inline, 14 nei badge.
pub const ICON_SIDEBAR: f32 = 18.0;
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
pub const IMAGE_MAX_RATIO: f32 = 0.60;
pub const IMAGE_CENTER_Y: f32 = 0.47;
pub const PANEL_FOOTER_H: f32 = 56.0;
pub const SIDEBAR_FOOTER_H: f32 = 112.0;
pub const REMAP_ROW_H: f32 = 52.0;
pub const STEP_LIST_H: f32 = 240.0;
pub const FIELD_W_SM: f32 = 72.0;
pub const FIELD_W_STEP: f32 = 80.0;
pub const FIELD_W_MD: f32 = 88.0;
pub const FIELD_W_DPI: f32 = 112.0;

// ---------------------------------------------------------------------------
// Movimento: snap meccanico, nessuna curva Material.
// ---------------------------------------------------------------------------
pub mod motion {
    /// Transizione lineare secca per gli stati dei controlli.
    pub const SNAP: f32 = 0.07;
    pub const TOOLTIP_DELAY: f32 = 0.4;
    pub const TOAST_DURATION: f32 = 3.0;
}
