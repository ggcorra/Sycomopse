//! Pagine tastiera (OpenKey): barra laterale, intestazione, barra di conferma e
//! collegamento con il worker.

mod action;
mod advanced;
mod backup;
mod board;
mod keys;
mod lights;
mod macros;
mod magnetic;
mod settings;
mod state;
mod status;
#[cfg(test)]
mod tests;

pub use state::{KbPage, KbUi, Leave};

use crate::app::{App, ViewMode};
use crate::keyboard::{KbCmd, KbEvent};
use crate::ui::icons::{self, battery_icon, Icon};
use crate::ui::theme::{self, tokens, Theme};
use crate::ui::widgets::{
    badge::{self, Tone},
    button::{Button, Size},
    modal::Dialog,
    text,
};
use crate::views::common::status as status_line;
use eframe::egui::{
    self, Align, Align2, CornerRadius, FontId, Layout, Rect, RichText, Sense, Stroke, Ui, Vec2,
};
use std::time::Instant;

pub(crate) fn draw(app: &mut App, ctx: &egui::Context) {
    let theme = Theme::load(ctx);
    let Some(kb) = app.kb_ui.as_mut() else {
        app.view = ViewMode::Picker;
        return;
    };
    if !kb.page.visible(&kb.snapshot) {
        kb.page = KbPage::Tasti;
    }
    let mut leave = false;

    egui::SidePanel::left("kb_sidebar")
        .exact_width(tokens::SIDEBAR_W)
        .resizable(false)
        .frame(egui::Frame::NONE.fill(theme.panel))
        .show(ctx, |ui| leave = sidebar(kb, ui, &theme));

    let bar = egui::Frame::NONE
        .fill(theme.canvas)
        .inner_margin(egui::Margin::symmetric(
            tokens::SPACE_6 as i8,
            tokens::SPACE_3 as i8,
        ));
    egui::TopBottomPanel::top("kb_top")
        .frame(bar)
        .show(ctx, |ui| header(kb, ui, &theme));
    if kb.draft_count(kb.page) > 0 {
        egui::TopBottomPanel::bottom("kb_drafts")
            .frame(bar.fill(theme.panel))
            .show(ctx, |ui| draft_bar(kb, ui));
    }
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(theme.canvas))
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .id_salt(("kb_page", kb.page.title()))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    egui::Frame::NONE
                        .inner_margin(egui::Margin::symmetric(tokens::SPACE_6 as i8, 0))
                        .show(ui, |ui| {
                            ui.add_space(tokens::SPACE_3);
                            let enabled = !kb.busy();
                            ui.add_enabled_ui(enabled, |ui| page(kb, ui, &theme));
                            ui.add_space(tokens::SPACE_8);
                        });
                });
        });

    if leave {
        if kb.unsaved().is_empty() {
            app.open_picker();
            return;
        }
        kb.leaving = Some(Leave::Picker);
    }
    leave_dialog(app, ctx);
}

/// Pulsante compatto a scelta (livelli, tasti, modificatori).
fn chip(ui: &mut Ui, label: &str, active: bool) -> bool {
    let theme = Theme::load(ui.ctx());
    let color = if active {
        theme.text_on_accent
    } else {
        theme.text_primary
    };
    let button = egui::Button::new(RichText::new(label).font(theme::font_small()).color(color))
        .fill(if active { theme.accent } else { theme.control })
        .stroke(Stroke::new(tokens::BORDER_W, theme.border_active))
        .corner_radius(CornerRadius::same(tokens::RADIUS_CONTROL as u8))
        .min_size(Vec2::new(28.0, 24.0));
    ui.add(button).clicked()
}

fn page(kb: &mut KbUi, ui: &mut Ui, theme: &Theme) {
    match kb.page {
        KbPage::Tasti => keys::page(kb, ui, theme),
        KbPage::Magnetici => magnetic::page(kb, ui, theme),
        KbPage::Avanzate => advanced::page(kb, ui, theme),
        KbPage::Macro => macros::page(kb, ui, theme),
        KbPage::Luci => lights::page(kb, ui, theme),
        KbPage::Impostazioni => settings::page(kb, ui, theme),
        KbPage::Backup => backup::page(kb, ui, theme),
        KbPage::Polling => status::polling(kb, ui, theme),
        KbPage::Batteria => status::battery(kb, ui, theme),
    }
}

fn header(kb: &mut KbUi, ui: &mut Ui, theme: &Theme) {
    ui.horizontal(|ui| {
        let _ = text::h1(ui, kb.page.title());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let button = Button::secondary("Rileggi")
                .icon(Icon::RotateCcw)
                .size(Size::Small)
                .enabled(!kb.busy());
            if ui.add(button).clicked() {
                kb.send(state::REREAD, serde_json::Value::Null);
            }
            ui.label(
                RichText::new(kb.snapshot.transport())
                    .font(theme::font_mono(tokens::font::CAPTION_SIZE))
                    .color(theme.text_muted),
            );
        });
    });
    if kb.busy() {
        let message = if kb.snapshot.backup_available {
            "Scrittura in corso…"
        } else {
            "Operazione in corso… Prima della prima modifica l'app salva un backup della \
             tastiera: può richiedere qualche secondo."
        };
        status_line(ui, message, true);
    } else if let Some((message, ok)) = &kb.status {
        status_line(ui, message, *ok);
    }
    if let Some(warning) = &kb.backup_warning {
        status_line(ui, warning, false);
    }
    if !kb.snapshot.read_errors.is_empty() {
        let errors: Vec<String> = kb
            .snapshot
            .read_errors
            .iter()
            .map(|(section, error)| format!("{section}: {error}"))
            .collect();
        let message = format!("Letture non riuscite. {}", errors.join(" · "));
        ui.add(egui::Label::new(
            RichText::new(crate::app::truncate_chars(&message, 260))
                .font(theme::font_small())
                .color(theme.error),
        ))
        .on_hover_text(message);
    }
}

fn draft_bar(kb: &mut KbUi, ui: &mut Ui) {
    let page = kb.page;
    let count = kb.draft_count(page);
    ui.horizontal(|ui| {
        let message = if count == 1 {
            "1 modifica non applicata".to_string()
        } else {
            format!("{count} modifiche non applicate")
        };
        let _ = badge::status(ui, &message, Tone::Warning);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let enabled = !kb.busy();
            if ui
                .add(Button::primary("Applica alla tastiera").enabled(enabled))
                .clicked()
            {
                kb.apply(page);
            }
            if ui
                .add(Button::secondary("Scarta").enabled(enabled))
                .clicked()
            {
                kb.discard(page);
            }
        });
    });
}

fn leave_dialog(app: &mut App, ctx: &egui::Context) {
    let Some(kb) = app.kb_ui.as_mut() else {
        return;
    };
    let Some(target) = kb.leaving else {
        return;
    };
    let pages = kb.unsaved().join(", ");
    let mut stay = false;
    let mut discard = false;
    let close = Dialog::new("kb_leave", "Modifiche non applicate").show(ctx, |ui| {
        let _ = text::caption(
            ui,
            &format!("Ci sono modifiche non inviate alla tastiera in: {pages}."),
        );
        ui.add_space(tokens::SPACE_4);
        ui.horizontal(|ui| {
            stay = ui.add(Button::secondary("Resta")).clicked();
            discard = ui.add(Button::danger("Scarta ed esci")).clicked();
        });
    });
    if discard {
        kb.discard_all();
        kb.leaving = None;
        match target {
            Leave::Picker => app.open_picker(),
            Leave::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        }
    } else if stay || close {
        kb.leaving = None;
    }
}

/// Barra laterale; `true` se l'utente vuole tornare ai dispositivi.
fn sidebar(kb: &mut KbUi, ui: &mut Ui, theme: &Theme) -> bool {
    let mut leave = false;
    ui.spacing_mut().item_spacing.y = 0.0;
    ui.add_space(tokens::SPACE_5);
    let inset = |ui: &mut Ui, add: &mut dyn FnMut(&mut Ui)| {
        ui.horizontal(|ui| {
            ui.add_space(tokens::SPACE_5);
            add(ui);
        });
    };
    let name = crate::app::truncate_chars(&kb.snapshot.display_name(), 22);
    inset(ui, &mut |ui| {
        let _ = text::h2(ui, &name);
    });
    ui.add_space(tokens::SPACE_1);
    inset(ui, &mut |ui| {
        ui.label(
            RichText::new("sperimentale")
                .font(theme::font_mono(tokens::font::OVERLINE_SIZE))
                .color(theme.text_muted),
        )
        .on_hover_text(
            "Il supporto alle tastiere è nuovo: non tutti i modelli sono stati provati.",
        );
    });
    ui.add_space(tokens::SPACE_3);
    inset(ui, &mut |ui| {
        leave |= ui
            .add(Button::secondary("Dispositivi").size(Size::Small))
            .clicked();
    });
    ui.add_space(tokens::SPACE_4);
    for page in KbPage::ALL {
        if !page.visible(&kb.snapshot) {
            continue;
        }
        let icon = match page {
            KbPage::Tasti => Icon::Keyboard,
            KbPage::Magnetici => Icon::Magnet,
            KbPage::Avanzate => Icon::Crosshair,
            KbPage::Macro => Icon::Terminal,
            KbPage::Polling => Icon::Pulse,
            KbPage::Batteria => Icon::BatteryMedium,
            KbPage::Luci => Icon::Lightbulb,
            KbPage::Impostazioni => Icon::Settings,
            KbPage::Backup => Icon::RotateCcw,
        };
        let dirty = kb.draft_count(page) > 0;
        if nav_item(ui, theme, icon, page.title(), kb.page == page, dirty).clicked() {
            kb.page = page;
        }
    }
    ui.add_space(tokens::SPACE_3);
    inset(ui, &mut |ui| {
        let _ = badge::status(ui, "Collegata", Tone::Success);
    });
    if let Some(battery) = &kb.snapshot.battery {
        let level = battery.level.clamp(0, 100) as u8;
        inset(ui, &mut |ui| {
            let icon = battery_icon(level, battery.charging.unwrap_or(false));
            icons::icon(ui, icon, tokens::ICON_BADGE, theme.text_secondary);
            ui.label(
                RichText::new(format!(" {level}%"))
                    .font(theme::font_numeric(tokens::font::CAPTION_SIZE))
                    .color(theme.text_primary),
            );
        });
    }
    if let Some(version) = kb.snapshot.firmware_version() {
        inset(ui, &mut |ui| {
            let _ = text::hint(ui, &format!("Firmware {version}"));
        });
    }
    leave
}

fn nav_item(
    ui: &mut Ui,
    theme: &Theme,
    icon: Icon,
    label: &str,
    active: bool,
    dirty: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), tokens::NAV_H),
        Sense::click(),
    );
    let hovered = response.hovered();
    if active {
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, theme.surface);
        ui.painter().rect_filled(
            Rect::from_min_size(rect.min, Vec2::new(tokens::FOCUS_W, rect.height())),
            CornerRadius::ZERO,
            theme.accent,
        );
    } else if hovered {
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, theme.elevated);
    }
    let color = if active || hovered {
        theme.text_primary
    } else {
        theme.text_secondary
    };
    let icon_center = egui::pos2(
        rect.left() + tokens::SPACE_5 + tokens::ICON_SIDEBAR * 0.5,
        rect.center().y,
    );
    icons::paint(
        ui.painter(),
        Rect::from_center_size(icon_center, Vec2::splat(tokens::ICON_SIDEBAR)),
        icon,
        color,
    );
    ui.painter().text(
        egui::pos2(
            rect.left() + tokens::SPACE_5 + tokens::ICON_SIDEBAR + tokens::SPACE_3,
            rect.center().y,
        ),
        Align2::LEFT_CENTER,
        label,
        FontId::new(tokens::font::LABEL_SIZE, theme::family_medium()),
        color,
    );
    if dirty {
        ui.painter().circle_filled(
            egui::pos2(rect.right() - tokens::SPACE_4, rect.center().y),
            3.0,
            board::DRAFT,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

impl App {
    /// Eventi del worker tastiere OpenKey.
    pub(crate) fn kb_events(&mut self) {
        while let Some(event) = self.kb.try_recv() {
            self.kb_event(event);
        }
    }

    pub(crate) fn kb_event(&mut self, event: KbEvent) {
        match event {
            KbEvent::Scanned(cards) => {
                self.kb_cards = cards;
                self.kb_scanning = false;
            }
            KbEvent::ScanFailed(error) => {
                self.kb_scanning = false;
                self.kb_error = Some(error);
            }
            KbEvent::Connected(snapshot) => {
                self.kb_connecting = None;
                self.kb_error = None;
                let folder = self
                    .settings
                    .path()
                    .parent()
                    .map(|p| p.to_path_buf())
                    .unwrap_or_default();
                self.kb_ui = Some(KbUi::new(*snapshot, folder));
                self.view = ViewMode::Keyboard;
            }
            KbEvent::ConnectFailed(error) => {
                self.kb_connecting = None;
                self.toast = Some((format!("Tastiera: {error}"), Instant::now()));
                self.kb_error = Some(error);
            }
            KbEvent::Reread(result) => {
                if let Some(kb) = self.kb_ui.as_mut() {
                    kb.reread(result.map(|s| *s));
                }
            }
            KbEvent::Written {
                action,
                request,
                reply,
            } => {
                if let Some(kb) = self.kb_ui.as_mut() {
                    kb.written(&action, &request, &reply);
                }
            }
            KbEvent::WriteFailed { error, snapshot } => {
                self.toast = Some((format!("Tastiera: {error}"), Instant::now()));
                if let Some(kb) = self.kb_ui.as_mut() {
                    kb.failed(&error, snapshot.map(|s| *s));
                }
            }
        }
    }

    /// Passa al worker le scritture accodate dalle pagine.
    pub(crate) fn kb_flush(&mut self) {
        let Some(kb) = self.kb_ui.as_mut() else {
            return;
        };
        for (action, value) in kb.outbox.drain(..) {
            let key = kb.snapshot.key.clone();
            self.kb.send(if action == state::REREAD {
                KbCmd::Reread(key)
            } else {
                KbCmd::Write { key, action, value }
            });
        }
    }
}
