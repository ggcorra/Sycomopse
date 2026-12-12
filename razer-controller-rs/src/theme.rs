//! Ponte temporaneo: le viste esistenti leggono `Colors`, ma i valori arrivano
//! dal tema industriale tipizzato in `ui::theme`. Verrà eliminato quando tutte
//! le viste useranno `ui::theme::Theme` (Fase 4).

use crate::ui::theme::{self as industrial, tokens, Theme};
use eframe::egui::{self, Color32, CornerRadius, Stroke};

#[derive(Clone, Copy)]
#[allow(dead_code)] // Campi legacy: il ponte viene eliminato nella Fase 4.
pub struct Colors {
    pub dark: bool,
    pub window_bg: Color32,
    pub topbar_bg: Color32,
    pub sidebar_bg: Color32,
    pub group_bg: Color32,
    pub control_bg: Color32,
    pub control_hover: Color32,
    pub border: Color32,
    pub separator: Color32,
    pub text: Color32,
    pub text_secondary: Color32,
    pub text_tertiary: Color32,
    pub accent: Color32,
    pub green: Color32,
    pub red: Color32,
    pub orange: Color32,
    pub switch_off: Color32,
    pub segment_track: Color32,
    pub segment_thumb: Color32,
    pub inset_bg: Color32,
    pub nav_active_bg: Color32,
    pub badge_bg: Color32,
}

impl Colors {
    /// Tema unico: scuro e deterministico. Il nome è accettato per compatibilità
    /// con la configurazione salvata.
    pub fn from_name(_name: &str) -> Self {
        let theme = Theme::resolved();
        Colors {
            dark: true,
            window_bg: theme.canvas,
            topbar_bg: theme.panel,
            sidebar_bg: theme.panel,
            group_bg: theme.panel,
            control_bg: theme.control,
            control_hover: theme.elevated,
            border: theme.border_subtle,
            separator: theme.border_subtle,
            text: theme.text_primary,
            text_secondary: theme.text_secondary,
            text_tertiary: theme.text_muted,
            accent: theme.accent,
            green: theme.synced,
            red: theme.error,
            orange: theme.dirty,
            switch_off: theme.elevated,
            segment_track: theme.control,
            segment_thumb: theme.accent_tint,
            inset_bg: theme.canvas,
            nav_active_bg: theme.accent_tint,
            badge_bg: theme.control,
        }
    }
}

/// Registra IBM Plex Sans e JetBrains Mono.
pub fn install_fonts(ctx: &egui::Context) {
    industrial::install_fonts(ctx);
}

/// Applica il tema industriale al contesto egui.
pub fn apply(ctx: &egui::Context, _colors: &Colors) {
    industrial::apply_industrial_theme(ctx, &Theme::resolved());
}

/// Contenitore di contenuto: bordo da 1.0 px, raggio 4.0 px.
pub fn group_frame(colors: &Colors) -> egui::Frame {
    egui::Frame::NONE
        .fill(colors.group_bg)
        .stroke(Stroke::new(tokens::BORDER_WIDTH, colors.border))
        .corner_radius(CornerRadius::same(tokens::RADIUS_MD as u8))
        .inner_margin(egui::Margin::same(tokens::PAD_PANEL as i8))
}
