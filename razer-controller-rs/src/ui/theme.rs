//! Tema industriale: unica fonte di verità per colori, geometria e tipografia.
//!
//! Nessuna vista deve contenere letterali RGB, raggi o spaziature: usa `tokens`
//! e i campi di [`Theme`].

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
    Visuals,
};
use std::sync::Arc;

/// Valori calibrati (sRGB). Unica sede dei numeri grezzi del tema.
pub mod tokens {
    // Scala di luminanza a 4 livelli, scura e neutra.
    pub const BG_CANVAS: [u8; 4] = [0x0E, 0x0E, 0x0D, 0xFF]; // #0E0E0D
    pub const BG_PANEL: [u8; 4] = [0x15, 0x15, 0x14, 0xFF]; // #151514
    pub const BG_CONTROL: [u8; 4] = [0x1C, 0x1C, 0x1A, 0xFF]; // #1C1C1A
    pub const BG_ELEVATED: [u8; 4] = [0x25, 0x25, 0x22, 0xFF]; // #252522

    // Divisori da 1.0 px: unico metodo di separazione spaziale.
    pub const BORDER_SUBTLE: [u8; 4] = [0xFF, 0xFF, 0xFF, 0x12];
    pub const BORDER_ACTIVE: [u8; 4] = [0xFF, 0xFF, 0xFF, 0x29];
    pub const BORDER_FOCUS: [u8; 4] = [0xF2, 0xF0, 0xEB, 0xFF];

    // Contrasto del testo.
    pub const TEXT_PRIMARY: [u8; 4] = [0xF2, 0xF0, 0xEB, 0xFF]; // #F2F0EB
    pub const TEXT_SECONDARY: [u8; 4] = [0x9A, 0x98, 0x91, 0xFF]; // #9A9891
    pub const TEXT_MUTED: [u8; 4] = [0x57, 0x56, 0x52, 0xFF]; // #575652

    // Un solo accento industriale.
    pub const ACCENT_PRIMARY: [u8; 4] = [0xE1, 0x2C, 0x1A, 0xFF]; // #E12C1A
    pub const ACCENT_PRESSED: [u8; 4] = [0xF0, 0x3D, 0x2B, 0xFF]; // #F03D2B
    pub const ACCENT_TINT: [u8; 4] = [0xE1, 0x2C, 0x1A, 0x24];

    // Semantica dello stato hardware.
    pub const STATUS_SYNCED: [u8; 4] = [0x3F, 0xB9, 0x50, 0xFF]; // #3FB950
    pub const STATUS_DIRTY: [u8; 4] = [0xF0, 0x8C, 0x00, 0xFF]; // #F08C00
    pub const STATUS_ERROR: [u8; 4] = [0xE1, 0x2C, 0x1A, 0xFF]; // #E12C1A

    // Geometria in pixel. Nessun raggio >= 10.0.
    pub const BORDER_WIDTH: f32 = 1.0;
    pub const FOCUS_WIDTH: f32 = 1.0;
    #[allow(dead_code)] // Usata dai contenitori senza angoli della Fase 4.
    pub const RADIUS_NONE: f32 = 0.0;
    pub const RADIUS_SM: f32 = 2.0;
    pub const RADIUS_MD: f32 = 4.0;
    pub const RADIUS_LG: f32 = 6.0;

    // Griglia spaziale.
    pub const RAIL_W: f32 = 200.0;
    pub const INSPECTOR_W: f32 = 340.0;
    pub const STATUS_BAR_H: f32 = 30.0;
    pub const PAD_PANEL: f32 = 12.0;
    pub const GAP_ROW: f32 = 8.0;
    pub const LED_DIAMETER: f32 = 6.0;
    pub const DIRTY_DOT: f32 = 4.0;

    // Misure dei controlli.
    pub const CONTROL_H: f32 = 26.0;
    pub const ROW_H: f32 = 30.0;
    pub const SLIDER_H: f32 = 30.0;
    pub const TRACK_H: f32 = 6.0;
    pub const TICK_H: f32 = 4.0;
    pub const KNOB_W: f32 = 5.0;
    pub const READOUT_W: f32 = 96.0;
    pub const LABEL_GAP: f32 = 10.0;

    // Scala tipografica.
    pub const SIZE_TITLE: f32 = 15.0;
    pub const SIZE_SECTION: f32 = 11.0;
    pub const SIZE_LABEL: f32 = 12.5;
    pub const SIZE_NUMERIC: f32 = 12.5;
    pub const SIZE_SMALL: f32 = 10.5;

    // Transizioni consentite: le usano i controlli della Fase 4.
    #[allow(dead_code)]
    pub const FADE_SECS: f32 = 0.13;
}

/// Nomi delle famiglie registrate in [`install_fonts`].
pub const FAMILY_SANS: &str = "sans_regular";
pub const FAMILY_SANS_MEDIUM: &str = "sans_medium";
pub const FAMILY_SANS_SEMIBOLD: &str = "sans_semibold";
pub const FAMILY_MONO: &str = "mono_regular";
pub const FAMILY_MONO_MEDIUM: &str = "mono_medium";

const SANS_REGULAR: &[u8] = include_bytes!("../../assets/fonts/IBMPlexSans-Regular.ttf");
const SANS_MEDIUM: &[u8] = include_bytes!("../../assets/fonts/IBMPlexSans-Medium.ttf");
const SANS_SEMIBOLD: &[u8] = include_bytes!("../../assets/fonts/IBMPlexSans-SemiBold.ttf");
const MONO_REGULAR: &[u8] = include_bytes!("../../assets/fonts/JetBrainsMono-Regular.ttf");
const MONO_MEDIUM: &[u8] = include_bytes!("../../assets/fonts/JetBrainsMono-Medium.ttf");

const THEME_KEY: &str = "industrial_theme";

fn color(bytes: [u8; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(bytes[0], bytes[1], bytes[2], bytes[3])
}

/// Colori risolti del tema attivo.
#[derive(Clone, Copy)]
pub struct Theme {
    pub canvas: Color32,
    pub panel: Color32,
    pub control: Color32,
    pub elevated: Color32,
    pub border_subtle: Color32,
    pub border_active: Color32,
    pub border_focus: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_pressed: Color32,
    pub accent_tint: Color32,
    pub synced: Color32,
    pub dirty: Color32,
    pub error: Color32,
}

impl Theme {
    pub fn industrial() -> Self {
        Theme {
            canvas: Color32::from_rgba_premultiplied(
                tokens::BG_CANVAS[0],
                tokens::BG_CANVAS[1],
                tokens::BG_CANVAS[2],
                tokens::BG_CANVAS[3],
            ),
            panel: Color32::from_rgba_premultiplied(
                tokens::BG_PANEL[0],
                tokens::BG_PANEL[1],
                tokens::BG_PANEL[2],
                tokens::BG_PANEL[3],
            ),
            control: Color32::from_rgba_premultiplied(
                tokens::BG_CONTROL[0],
                tokens::BG_CONTROL[1],
                tokens::BG_CONTROL[2],
                tokens::BG_CONTROL[3],
            ),
            elevated: Color32::from_rgba_premultiplied(
                tokens::BG_ELEVATED[0],
                tokens::BG_ELEVATED[1],
                tokens::BG_ELEVATED[2],
                tokens::BG_ELEVATED[3],
            ),
            border_subtle: Color32::TRANSPARENT,
            border_active: Color32::TRANSPARENT,
            border_focus: Color32::from_rgba_premultiplied(
                tokens::BORDER_FOCUS[0],
                tokens::BORDER_FOCUS[1],
                tokens::BORDER_FOCUS[2],
                tokens::BORDER_FOCUS[3],
            ),
            text_primary: Color32::from_rgba_premultiplied(
                tokens::TEXT_PRIMARY[0],
                tokens::TEXT_PRIMARY[1],
                tokens::TEXT_PRIMARY[2],
                tokens::TEXT_PRIMARY[3],
            ),
            text_secondary: Color32::from_rgba_premultiplied(
                tokens::TEXT_SECONDARY[0],
                tokens::TEXT_SECONDARY[1],
                tokens::TEXT_SECONDARY[2],
                tokens::TEXT_SECONDARY[3],
            ),
            text_muted: Color32::from_rgba_premultiplied(
                tokens::TEXT_MUTED[0],
                tokens::TEXT_MUTED[1],
                tokens::TEXT_MUTED[2],
                tokens::TEXT_MUTED[3],
            ),
            accent: Color32::from_rgba_premultiplied(
                tokens::ACCENT_PRIMARY[0],
                tokens::ACCENT_PRIMARY[1],
                tokens::ACCENT_PRIMARY[2],
                tokens::ACCENT_PRIMARY[3],
            ),
            accent_pressed: Color32::from_rgba_premultiplied(
                tokens::ACCENT_PRESSED[0],
                tokens::ACCENT_PRESSED[1],
                tokens::ACCENT_PRESSED[2],
                tokens::ACCENT_PRESSED[3],
            ),
            accent_tint: Color32::TRANSPARENT,
            synced: Color32::from_rgba_premultiplied(
                tokens::STATUS_SYNCED[0],
                tokens::STATUS_SYNCED[1],
                tokens::STATUS_SYNCED[2],
                tokens::STATUS_SYNCED[3],
            ),
            dirty: Color32::from_rgba_premultiplied(
                tokens::STATUS_DIRTY[0],
                tokens::STATUS_DIRTY[1],
                tokens::STATUS_DIRTY[2],
                tokens::STATUS_DIRTY[3],
            ),
            error: Color32::from_rgba_premultiplied(
                tokens::STATUS_ERROR[0],
                tokens::STATUS_ERROR[1],
                tokens::STATUS_ERROR[2],
                tokens::STATUS_ERROR[3],
            ),
        }
    }

    /// Tema usato all'avvio: i token con trasparenza richiedono la conversione
    /// unmultiplied, quindi vengono risolti qui e non in `const`.
    pub fn resolved() -> Self {
        let mut theme = Theme::industrial();
        theme.border_subtle = color(tokens::BORDER_SUBTLE);
        theme.border_active = color(tokens::BORDER_ACTIVE);
        theme.accent_tint = color(tokens::ACCENT_TINT);
        theme
    }

    /// Riporta il tema attivo dal contesto egui (fallback: tema industriale).
    pub fn load(ctx: &egui::Context) -> Theme {
        ctx.data_mut(|data| data.get_temp::<Theme>(egui::Id::new(THEME_KEY)))
            .unwrap_or_else(Theme::resolved)
    }

    fn store(self, ctx: &egui::Context) {
        ctx.data_mut(|data| data.insert_temp(egui::Id::new(THEME_KEY), self));
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::resolved()
    }
}

/// Famiglia semibold per titoli e etichette di sezione.
pub fn family_semibold() -> FontFamily {
    FontFamily::Name(FAMILY_SANS_SEMIBOLD.into())
}

/// Famiglia medium per etichette dei controlli.
pub fn family_medium() -> FontFamily {
    FontFamily::Name(FAMILY_SANS_MEDIUM.into())
}

/// Famiglia monospaziata medium per i valori numerici.
#[allow(dead_code)] // Adottata dalle viste della Fase 4.
pub fn family_mono_medium() -> FontFamily {
    FontFamily::Name(FAMILY_MONO_MEDIUM.into())
}

pub fn font_title() -> FontId {
    FontId::new(tokens::SIZE_TITLE, family_semibold())
}

pub fn font_section() -> FontId {
    FontId::new(tokens::SIZE_SECTION, family_semibold())
}

pub fn font_label() -> FontId {
    FontId::new(tokens::SIZE_LABEL, family_medium())
}

#[allow(dead_code)] // Adottata dalle viste della Fase 4.
pub fn font_body() -> FontId {
    FontId::new(tokens::SIZE_LABEL, FontFamily::Proportional)
}

pub fn font_numeric(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn font_small() -> FontId {
    FontId::new(tokens::SIZE_SMALL, FontFamily::Proportional)
}

/// Registra le due famiglie tecniche (5 pesi). I font egui restano come
/// fallback deterministico per i glifi non coperti.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let entries: [(&str, &'static [u8]); 5] = [
        (FAMILY_SANS, SANS_REGULAR),
        (FAMILY_SANS_MEDIUM, SANS_MEDIUM),
        (FAMILY_SANS_SEMIBOLD, SANS_SEMIBOLD),
        (FAMILY_MONO, MONO_REGULAR),
        (FAMILY_MONO_MEDIUM, MONO_MEDIUM),
    ];
    for (name, bytes) in entries {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    }

    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, FAMILY_SANS.to_owned());
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, FAMILY_MONO.to_owned());
    fonts.families.insert(
        FontFamily::Name(FAMILY_SANS_MEDIUM.into()),
        vec![FAMILY_SANS_MEDIUM.to_owned(), FAMILY_SANS.to_owned()],
    );
    fonts.families.insert(
        FontFamily::Name(FAMILY_SANS_SEMIBOLD.into()),
        vec![FAMILY_SANS_SEMIBOLD.to_owned(), FAMILY_SANS.to_owned()],
    );
    fonts.families.insert(
        FontFamily::Name(FAMILY_MONO_MEDIUM.into()),
        vec![FAMILY_MONO_MEDIUM.to_owned(), FAMILY_MONO.to_owned()],
    );

    ctx.set_fonts(fonts);
}

/// Sovrascrive il 100% dello stile predefinito di egui. Da chiamare all'avvio.
pub fn apply_industrial_theme(ctx: &egui::Context, theme: &Theme) {
    let mut visuals = Visuals::dark();

    visuals.dark_mode = true;
    visuals.override_text_color = Some(theme.text_primary);
    visuals.panel_fill = theme.canvas;
    visuals.window_fill = theme.panel;
    visuals.window_stroke = Stroke::new(tokens::BORDER_WIDTH, theme.border_subtle);
    visuals.window_corner_radius = CornerRadius::same(tokens::RADIUS_LG as u8);
    visuals.extreme_bg_color = theme.canvas;
    visuals.faint_bg_color = theme.panel;
    visuals.selection.bg_fill = theme.accent_tint;
    visuals.selection.stroke = Stroke::new(tokens::BORDER_WIDTH, theme.accent);
    visuals.hyperlink_color = theme.text_primary;
    visuals.window_shadow = egui::epaint::Shadow {
        offset: [0, 0],
        blur: 0,
        spread: 0,
        color: Color32::TRANSPARENT,
    };
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 0],
        blur: 0,
        spread: 0,
        color: Color32::TRANSPARENT,
    };

    visuals.widgets.noninteractive.bg_fill = theme.panel;
    visuals.widgets.noninteractive.weak_bg_fill = theme.panel;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(tokens::BORDER_WIDTH, theme.border_subtle);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(tokens::BORDER_WIDTH, theme.text_secondary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(tokens::RADIUS_SM as u8);
    visuals.widgets.noninteractive.expansion = 0.0;

    visuals.widgets.inactive.bg_fill = theme.control;
    visuals.widgets.inactive.weak_bg_fill = theme.control;
    visuals.widgets.inactive.bg_stroke = Stroke::new(tokens::BORDER_WIDTH, theme.border_subtle);
    visuals.widgets.inactive.fg_stroke = Stroke::new(tokens::BORDER_WIDTH, theme.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(tokens::RADIUS_MD as u8);
    visuals.widgets.inactive.expansion = 0.0;

    visuals.widgets.hovered.bg_fill = theme.elevated;
    visuals.widgets.hovered.weak_bg_fill = theme.elevated;
    visuals.widgets.hovered.bg_stroke = Stroke::new(tokens::BORDER_WIDTH, theme.border_active);
    visuals.widgets.hovered.fg_stroke = Stroke::new(tokens::BORDER_WIDTH, theme.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(tokens::RADIUS_MD as u8);
    visuals.widgets.hovered.expansion = 0.0;

    visuals.widgets.active.bg_fill = theme.elevated;
    visuals.widgets.active.weak_bg_fill = theme.elevated;
    visuals.widgets.active.bg_stroke = Stroke::new(tokens::BORDER_WIDTH, theme.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(tokens::BORDER_WIDTH, theme.text_primary);
    visuals.widgets.active.corner_radius = CornerRadius::same(tokens::RADIUS_MD as u8);
    visuals.widgets.active.expansion = 0.0;

    visuals.widgets.open.bg_fill = theme.panel;
    visuals.widgets.open.weak_bg_fill = theme.panel;
    visuals.widgets.open.bg_stroke = Stroke::new(tokens::BORDER_WIDTH, theme.border_active);
    visuals.widgets.open.fg_stroke = Stroke::new(tokens::BORDER_WIDTH, theme.text_primary);
    visuals.widgets.open.corner_radius = CornerRadius::same(tokens::RADIUS_MD as u8);
    visuals.widgets.open.expansion = 0.0;

    ctx.set_visuals(visuals);

    ctx.style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(tokens::GAP_ROW, tokens::GAP_ROW);
        style.spacing.button_padding = egui::vec2(tokens::PAD_PANEL, 5.0);
        style.spacing.interact_size.y = tokens::CONTROL_H;
        style.spacing.menu_margin = egui::Margin::same(tokens::PAD_PANEL as i8);
        style.spacing.indent = tokens::PAD_PANEL;

        style.text_styles.insert(
            TextStyle::Body,
            FontId::new(tokens::SIZE_LABEL, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(tokens::SIZE_LABEL, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(tokens::SIZE_SMALL, FontFamily::Proportional),
        );
        style
            .text_styles
            .insert(TextStyle::Heading, font_title());
        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(tokens::SIZE_NUMERIC, FontFamily::Monospace),
        );
    });

    theme.store(ctx);
}
