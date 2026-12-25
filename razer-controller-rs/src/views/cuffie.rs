//! Pagina "Audio e cuffie": stato, worker e disegno.

use crate::ui::theme::{self, tokens, Theme};
use crate::ui::widgets::button::Button;
use eframe::egui::{self, RichText};

pub struct CuffieUi {}

impl CuffieUi {
    pub fn new() -> Self {
        Self {}
    }

    /// Dettaglio mostrato nella scheda del selettore.
    pub fn dettaglio(&self) -> String {
        String::new()
    }

    /// Chiamata quando si apre la pagina dal selettore.
    pub fn apri(&mut self) {}

    /// Riceve gli eventi del worker; chiamata a ogni frame, anche a pagina
    /// chiusa. Ritorna `true` se serve ridisegnare spesso.
    pub fn aggiorna(&mut self) -> bool {
        false
    }

    /// Disegna la pagina. Ritorna `true` per tornare al selettore.
    pub fn disegna(&mut self, ctx: &egui::Context) -> bool {
        let theme = Theme::load(ctx);
        let mut indietro = false;
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(theme.canvas).inner_margin(tokens::PAGE_PAD))
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("Audio e cuffie")
                        .font(theme::font_label())
                        .color(theme.text_primary),
                );
                indietro = ui.add(Button::secondary("Dispositivi")).clicked();
            });
        indietro
    }

    /// Ferma i thread prima della chiusura dell'app.
    pub fn chiudi(&mut self) {}
}
