//! Tema dell'app: risolve i token in `Theme` e applica lo stile a egui.
//!
//! I valori vivono solo in [`crate::ui::tokens`]. Qui non ci sono numeri grezzi
//! di colore, misura o font.

pub use crate::ui::tokens;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
    Visuals,
};
use std::sync::Arc;

const THEME_KEY: &str = "app_theme";

const REGULAR: &[u8] = include_bytes!("../../assets/fonts/IBMPlexSans-Regular.ttf");
const MEDIUM: &[u8] = include_bytes!("../../assets/fonts/IBMPlexSans-Medium.ttf");
const SEMIBOLD: &[u8] = include_bytes!("../../assets/fonts/IBMPlexSans-SemiBold.ttf");
const MONO: &[u8] = include_bytes!("../../assets/fonts/JetBrainsMono-Regular.ttf");
const MONO_MEDIUM: &[u8] = include_bytes!("../../assets/fonts/JetBrainsMono-Medium.ttf");

/// Colori risolti del tema unico dell'app.
#[derive(Clone, Copy)]
pub struct Theme {
    pub canvas: Color32,
    pub panel: Color32,
    pub surface: Color32,
    pub control: Color32,
    pub elevated: Color32,
    pub border_subtle: Color32,
    pub border_active: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub text_on_accent: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_pressed: Color32,
    pub error: Color32,
}

impl Theme {
    /// Colori risolti del tema unico dell'app.
    pub fn resolved() -> Self {
        Theme {
            canvas: tokens::color(tokens::color::BG_BASE),
            panel: tokens::color(tokens::color::BG_SIDEBAR),
            surface: tokens::color(tokens::color::BG_SURFACE),
            control: tokens::color(tokens::color::BG_INPUT),
            elevated: tokens::color(tokens::color::BG_ELEVATED),
            border_subtle: tokens::color(tokens::color::BORDER_SUBTLE),
            border_active: tokens::color(tokens::color::BORDER_STRONG),
            text_primary: tokens::color(tokens::color::TEXT_PRIMARY),
            text_secondary: tokens::color(tokens::color::TEXT_SECONDARY),
            text_muted: tokens::color(tokens::color::TEXT_TERTIARY),
            text_on_accent: tokens::color(tokens::color::TEXT_ON_ACCENT),
            accent: tokens::color(tokens::color::ACCENT),
            accent_hover: tokens::color(tokens::color::ACCENT_HOVER),
            accent_pressed: tokens::color(tokens::color::ACCENT_PRESSED),
            error: tokens::color(tokens::color::DANGER),
        }
    }

    /// Riporta il tema attivo dal contesto egui (fallback: tema risolto).
    pub fn load(ctx: &egui::Context) -> Theme {
        ctx.data_mut(|data| data.get_temp::<Theme>(egui::Id::new(THEME_KEY)))
            .unwrap_or_else(Theme::resolved)
    }

    fn store(self, ctx: &egui::Context) {
        ctx.data_mut(|data| data.insert_temp(egui::Id::new(THEME_KEY), self));
    }
}

/// Famiglia semibold per titoli e etichette di sezione.
pub fn family_semibold() -> FontFamily {
    FontFamily::Name(tokens::font::FAMILY_SEMIBOLD.into())
}

/// Famiglia medium per etichette dei controlli.
pub fn family_medium() -> FontFamily {
    FontFamily::Name(tokens::font::FAMILY_MEDIUM.into())
}

/// JetBrains Mono regular per stati tecnici e unità.
pub fn family_mono() -> FontFamily {
    FontFamily::Monospace
}

/// JetBrains Mono medium per letture, indici e scorciatoie.
pub fn family_mono_medium() -> FontFamily {
    FontFamily::Name(tokens::font::FAMILY_MONO_MEDIUM.into())
}

pub fn font_title() -> FontId {
    FontId::new(tokens::font::H1_SIZE, family_semibold())
}

pub fn font_label() -> FontId {
    FontId::new(tokens::font::LABEL_SIZE, family_medium())
}

pub fn font_numeric(size: f32) -> FontId {
    FontId::new(size, family_mono_medium())
}

pub fn font_mono(size: f32) -> FontId {
    FontId::new(size, family_mono())
}

pub fn font_small() -> FontId {
    FontId::new(tokens::font::CAPTION_SIZE, FontFamily::Proportional)
}

/// Registra IBM Plex Sans e JetBrains Mono. I font di default restano come
/// fallback per i glifi non coperti.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let entries: [(&str, &'static [u8]); 5] = [
        (tokens::font::FAMILY_REGULAR, REGULAR),
        (tokens::font::FAMILY_MEDIUM, MEDIUM),
        (tokens::font::FAMILY_SEMIBOLD, SEMIBOLD),
        (tokens::font::FAMILY_MONO, MONO),
        (tokens::font::FAMILY_MONO_MEDIUM, MONO_MEDIUM),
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
        .insert(0, tokens::font::FAMILY_REGULAR.to_owned());
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, tokens::font::FAMILY_MONO.to_owned());
    fonts.families.insert(
        FontFamily::Name(tokens::font::FAMILY_MEDIUM.into()),
        vec![
            tokens::font::FAMILY_MEDIUM.to_owned(),
            tokens::font::FAMILY_REGULAR.to_owned(),
        ],
    );
    fonts.families.insert(
        FontFamily::Name(tokens::font::FAMILY_SEMIBOLD.into()),
        vec![
            tokens::font::FAMILY_SEMIBOLD.to_owned(),
            tokens::font::FAMILY_REGULAR.to_owned(),
        ],
    );
    fonts.families.insert(
        FontFamily::Name(tokens::font::FAMILY_MONO_MEDIUM.into()),
        vec![
            tokens::font::FAMILY_MONO_MEDIUM.to_owned(),
            tokens::font::FAMILY_MONO.to_owned(),
        ],
    );

    ctx.set_fonts(fonts);
}

/// Applica lo stile globale a egui. Da chiamare all'avvio.
pub fn apply_industrial_theme(ctx: &egui::Context, theme: &Theme) {
    let mut visuals = Visuals::dark();
    let control_radius = CornerRadius::same(tokens::RADIUS_CONTROL as u8);

    visuals.dark_mode = true;
    visuals.override_text_color = Some(theme.text_primary);
    visuals.panel_fill = theme.canvas;
    visuals.window_fill = theme.surface;
    visuals.window_stroke = Stroke::new(tokens::BORDER_W, theme.border_subtle);
    visuals.window_corner_radius = CornerRadius::ZERO;
    visuals.window_shadow = egui::epaint::Shadow::NONE;
    visuals.popup_shadow = egui::epaint::Shadow::NONE;
    visuals.extreme_bg_color = theme.canvas;
    visuals.faint_bg_color = theme.surface;
    visuals.selection.bg_fill = theme.border_active;
    visuals.selection.stroke = Stroke::new(tokens::BORDER_W, theme.accent);
    visuals.hyperlink_color = theme.text_primary;

    visuals.widgets.noninteractive.bg_fill = theme.surface;
    visuals.widgets.noninteractive.weak_bg_fill = theme.surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(tokens::BORDER_W, theme.border_subtle);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(tokens::BORDER_W, theme.text_secondary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::ZERO;
    visuals.widgets.noninteractive.expansion = 0.0;

    visuals.widgets.inactive.bg_fill = theme.control;
    visuals.widgets.inactive.weak_bg_fill = theme.control;
    visuals.widgets.inactive.bg_stroke = Stroke::new(tokens::BORDER_W, theme.border_subtle);
    visuals.widgets.inactive.fg_stroke = Stroke::new(tokens::BORDER_W, theme.text_muted);
    visuals.widgets.inactive.corner_radius = control_radius;
    visuals.widgets.inactive.expansion = 0.0;

    visuals.widgets.hovered.bg_fill = theme.elevated;
    visuals.widgets.hovered.weak_bg_fill = theme.elevated;
    visuals.widgets.hovered.bg_stroke = Stroke::new(tokens::BORDER_W, theme.border_active);
    visuals.widgets.hovered.fg_stroke = Stroke::new(tokens::BORDER_W, theme.text_primary);
    visuals.widgets.hovered.corner_radius = control_radius;
    visuals.widgets.hovered.expansion = 0.0;

    visuals.widgets.active.bg_fill = theme.elevated;
    visuals.widgets.active.weak_bg_fill = theme.elevated;
    visuals.widgets.active.bg_stroke = Stroke::new(tokens::BORDER_W, theme.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(tokens::BORDER_W, theme.text_primary);
    visuals.widgets.active.corner_radius = control_radius;
    visuals.widgets.active.expansion = 0.0;

    visuals.widgets.open.bg_fill = theme.surface;
    visuals.widgets.open.weak_bg_fill = theme.surface;
    visuals.widgets.open.bg_stroke = Stroke::new(tokens::BORDER_W, theme.border_active);
    visuals.widgets.open.fg_stroke = Stroke::new(tokens::BORDER_W, theme.text_primary);
    visuals.widgets.open.corner_radius = control_radius;
    visuals.widgets.open.expansion = 0.0;

    ctx.set_visuals(visuals);

    ctx.style_mut(|style| {
        // Snap secco: 70 ms lineari, oppure immediato con movimento ridotto.
        style.animation_time = if reduced_motion() {
            0.0
        } else {
            tokens::motion::SNAP
        };
        style.spacing.item_spacing = egui::vec2(tokens::SPACE_2, tokens::SPACE_2);
        style.spacing.button_padding = egui::vec2(tokens::SPACE_3, tokens::SPACE_2);
        style.spacing.interact_size.y = tokens::BUTTON_H;
        style.spacing.menu_margin = egui::Margin::same(tokens::SPACE_1 as i8);
        style.spacing.indent = tokens::SPACE_4;
        style.spacing.scroll.floating = false;
        style.spacing.scroll.foreground_color = true;
        style.spacing.scroll.bar_width = tokens::SCROLLBAR_W;
        style.spacing.scroll.bar_outer_margin = 0.0;
        style.interaction.tooltip_delay = tokens::motion::TOOLTIP_DELAY;

        style.text_styles.insert(
            TextStyle::Body,
            FontId::new(tokens::font::BODY_SIZE, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(tokens::font::BODY_SIZE, family_medium()),
        );
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(tokens::font::CAPTION_SIZE, FontFamily::Proportional),
        );
        style
            .text_styles
            .insert(TextStyle::Heading, font_title());
        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(tokens::font::LABEL_SIZE, FontFamily::Monospace),
        );
    });

    theme.store(ctx);
}

/// Vero se Windows chiede di ridurre le animazioni.
#[cfg(windows)]
pub fn reduced_motion() -> bool {
    use std::sync::OnceLock;
    use windows::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION,
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    };

    static REDUCED: OnceLock<bool> = OnceLock::new();
    *REDUCED.get_or_init(|| unsafe {
        let mut enabled: i32 = 1;
        let result = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(&mut enabled as *mut i32 as *mut core::ffi::c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        result.is_ok() && enabled == 0
    })
}

#[cfg(not(windows))]
pub fn reduced_motion() -> bool {
    false
}
