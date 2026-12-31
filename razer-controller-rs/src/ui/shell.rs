//! Layout a tre zone: sidebar 240, contenuto centrale, pannello 360 o drawer.

use crate::app::{App, Page, ViewMode};
use crate::ui::canvas::{self, Annotation};
use crate::ui::icons::{self, battery_icon, Icon};
use crate::ui::theme::{self, tokens, Theme};
use crate::ui::widgets::{
    badge::{self, Tone},
    button::{icon_button, Button, Size},
    select::Select,
    text,
};
use eframe::egui::{
    self, Align, Align2, CornerRadius, FontId, Id, Layout, Pos2, Rect, RichText, Sense, Stroke,
    Ui, UiBuilder, Vec2,
};

const PANEL_OPEN_KEY: &str = "panel_open";

pub(crate) fn draw(app: &mut App, ctx: &egui::Context) {
    if app.view == ViewMode::Picker {
        crate::views::picker::draw(app, ctx);
        return;
    }
    if app.view == ViewMode::Keyboard {
        crate::views::keyboard::draw(app, ctx);
        return;
    }
    let indietro = match app.view {
        ViewMode::Cuffie => Some(app.cuffie.disegna(ctx)),
        ViewMode::Luci => {
            let esterne = app.luci_esterne();
            let risposta = app.luci.disegna(ctx, &esterne);
            for (chiave, id, value) in risposta.modifiche {
                app.applica_luce(&chiave, id, value);
            }
            Some(risposta.indietro)
        }
        _ => None,
    };
    if let Some(indietro) = indietro {
        if indietro {
            app.open_picker();
        }
        return;
    }
    let theme = Theme::load(ctx);
    let screen = ctx.screen_rect();
    let wide = screen.width() >= tokens::DRAWER_BREAKPOINT;

    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(theme.canvas))
        .show(ctx, |ui| {
            let sidebar_rect = Rect::from_min_size(
                screen.min,
                Vec2::new(tokens::SIDEBAR_W, screen.height()),
            );
            zone(ui, sidebar_rect, |ui| sidebar(app, ui, &theme));

            // La pagina Avanzate usa tutta la larghezza, senza pannello.
            let full = app.page == Page::Avanzate;
            let panel_width = if wide && !full { tokens::PANEL_W } else { 0.0 };
            let content_rect = Rect::from_min_max(
                Pos2::new(sidebar_rect.right(), screen.top()),
                Pos2::new(screen.right() - panel_width, screen.bottom()),
            );
            zone(ui, content_rect, |ui| {
                topbar(app, ui, &theme, wide || full);
                if full {
                    crate::views::avanzate::page(app, ui);
                } else {
                    showcase(app, ui, &theme);
                }
            });

            if full {
                return;
            }
            if wide {
                let panel_rect = Rect::from_min_max(
                    Pos2::new(screen.right() - tokens::PANEL_W, screen.top()),
                    screen.max,
                );
                zone(ui, panel_rect, |ui| panel(app, ui, &theme, false));
            } else if panel_open(ctx) {
                drawer(app, ctx, &theme);
            }
        });
}

fn zone<R>(ui: &mut Ui, rect: Rect, add: impl FnOnce(&mut Ui) -> R) -> R {
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min)),
    );
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    add(&mut child)
}

// ---------------------------------------------------------------------------
// SIDEBAR
// ---------------------------------------------------------------------------
fn sidebar(app: &mut App, ui: &mut Ui, theme: &Theme) {
    let rect = ui.max_rect();
    ui.painter()
        .rect_filled(rect, CornerRadius::ZERO, theme.panel);
    ui.painter().vline(
        rect.right() - tokens::BORDER_W * 0.5,
        rect.y_range(),
        Stroke::new(tokens::BORDER_W, theme.border_subtle),
    );
    ui.spacing_mut().item_spacing.y = tokens::NAV_ITEM_GAP;

    ui.add_space(tokens::SPACE_5);
    let device_name = app.short_name();
    ui.horizontal(|ui| {
        ui.add_space(tokens::SPACE_5);
        logo(ui, theme);
        ui.add_space(tokens::SPACE_3);
        ui.vertical(|ui| {
            ui.add_space(tokens::SPACE_1);
            let _ = text::h2(ui, &device_name);
        });
    });

    ui.add_space(tokens::SPACE_3);
    let mut open_picker = false;
    ui.horizontal(|ui| {
        ui.add_space(tokens::SPACE_5);
        if ui.add(Button::secondary("Dispositivi")).clicked() {
            open_picker = true;
        }
    });
    if open_picker {
        app.open_picker();
        return;
    }

    ui.add_space(tokens::SPACE_4);
    let battery = app
        .battery
        .map(|(level, _, charging)| battery_icon(level, charging))
        .unwrap_or(Icon::BatteryMedium);
    let mut device_items = vec![
        (Page::Dpi, "Sensore", Icon::Crosshair),
        (Page::Polling, "Polling", Icon::Pulse),
        (Page::Remap, "Tasti", Icon::Pointer),
    ];
    if app.has_magnetic() {
        device_items.push((Page::Magnetic, "Tasti magnetici", Icon::Magnet));
    }
    if app.has_advanced() {
        device_items.push((Page::Avanzate, "Avanzate", Icon::Settings));
    }
    nav_group(ui, "Dispositivo", &device_items, app, theme);
    ui.add_space(tokens::SPACE_6);
    nav_group(
        ui,
        "Azioni",
        &[(Page::Macro, "Macro", Icon::Terminal)],
        app,
        theme,
    );
    ui.add_space(tokens::SPACE_6);
    nav_group(
        ui,
        "Stato",
        &[(Page::Battery, "Batteria", battery)],
        app,
        theme,
    );

    sidebar_footer(app, ui, theme);
}

fn logo(ui: &mut Ui, theme: &Theme) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(tokens::LOGO_SIZE), Sense::hover());
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(tokens::RADIUS_CONTROL as u8),
        theme.accent,
    );
    icons::paint(
        ui.painter(),
        Rect::from_center_size(rect.center(), Vec2::splat(tokens::ICON_INLINE)),
        Icon::Mouse,
        theme.text_on_accent,
    );
}

fn nav_group(
    ui: &mut Ui,
    title: &str,
    items: &[(Page, &str, Icon)],
    app: &mut App,
    theme: &Theme,
) {
    ui.horizontal(|ui| {
        ui.add_space(tokens::SPACE_5);
        let _ = text::overline(ui, title);
    });
    ui.add_space(tokens::SPACE_2);
    ui.spacing_mut().item_spacing.y = tokens::NAV_ITEM_GAP;
    for (page, label, icon) in items {
        if nav_item(ui, theme, *icon, label, app.page == *page).clicked() {
            if *page == Page::Avanzate && app.page != *page {
                app.read_mouse_settings();
            }
            app.page = *page;
        }
    }
}

fn nav_item(ui: &mut Ui, theme: &Theme, icon: Icon, label: &str, active: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), tokens::NAV_H),
        Sense::click(),
    );
    let hovered = response.hovered();

    if active {
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, theme.surface);
        let bar = Rect::from_min_size(rect.min, Vec2::new(tokens::FOCUS_W, rect.height()));
        ui.painter()
            .rect_filled(bar, CornerRadius::ZERO, theme.accent);
    } else if hovered {
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, theme.elevated);
    }

    let color = if active || hovered {
        theme.text_primary
    } else {
        theme.text_secondary
    };

    let icon_center = Pos2::new(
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
        Pos2::new(
            rect.left() + tokens::SPACE_5 + tokens::ICON_SIDEBAR + tokens::SPACE_3,
            rect.center().y,
        ),
        Align2::LEFT_CENTER,
        label,
        FontId::new(tokens::font::LABEL_SIZE, theme::family_medium()),
        color,
    );

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Punto unico per stato dispositivo e batteria, sempre visibile in basso.
fn sidebar_footer(app: &App, ui: &mut Ui, theme: &Theme) {
    let panel = ui.max_rect();
    let footer_rect = Rect::from_min_max(
        Pos2::new(panel.left(), panel.bottom() - tokens::SIDEBAR_FOOTER_H),
        panel.max,
    );
    let mut footer = ui.new_child(
        UiBuilder::new()
            .max_rect(footer_rect)
            .layout(Layout::top_down(Align::Min)),
    );
    footer.spacing_mut().item_spacing.y = 0.0;
    // Le righe del footer non contengono bottoni: senza questo, ogni
    // `horizontal` prenota BUTTON_H (36 px) e la versione finisce sotto il bordo.
    footer.spacing_mut().interact_size.y = 0.0;
    footer.painter().hline(
        footer_rect.x_range(),
        footer_rect.top() + tokens::BORDER_W * 0.5,
        Stroke::new(tokens::BORDER_W, theme.border_subtle),
    );
    footer.add_space(tokens::SPACE_4);

    footer.horizontal(|ui| {
        ui.add_space(tokens::SPACE_5);
        let (label, tone) = if app.device_connected {
            ("Collegato", Tone::Success)
        } else if app.device_connecting {
            ("Connessione in corso", Tone::Warning)
        } else {
            ("Non collegato", Tone::Neutral)
        };
        let _ = badge::status(ui, label, tone);
    });
    footer.add_space(tokens::SPACE_3);
    footer.horizontal(|ui| {
        ui.add_space(tokens::SPACE_5);
        battery_summary(ui, app, theme);
    });
    footer.add_space(tokens::SPACE_4);
    footer.horizontal(|ui| {
        ui.add_space(tokens::SPACE_5);
        ui.label(
            RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                .font(theme::font_mono(tokens::font::OVERLINE_SIZE))
                .color(theme.text_muted),
        );
    });
}

fn battery_summary(ui: &mut Ui, app: &App, theme: &Theme) {
    let level = app.battery.map(|(level, _, _)| level);
    let charging = app.battery.map(|(_, _, charging)| charging).unwrap_or(false);
    let low = level.is_some_and(|value| value <= 20 && !charging);
    let icon = level
        .map(|value| battery_icon(value, charging))
        .unwrap_or(Icon::BatteryMedium);

    let (_, icon_response) = ui.allocate_exact_size(
        Vec2::splat(tokens::ICON_BADGE),
        Sense::hover(),
    );
    icons::paint(
        ui.painter(),
        icon_response.rect,
        icon,
        if low { theme.error } else { theme.text_secondary },
    );
    ui.add_space(tokens::SPACE_1);
    let label = match level {
        Some(value) => format!("{value}%"),
        None => "—".into(),
    };
    ui.label(
        RichText::new(label)
            .font(theme::font_numeric(tokens::font::CAPTION_SIZE))
            .color(if low { theme.error } else { theme.text_primary }),
    );
    ui.add_space(tokens::SPACE_3);

    let bar_width = (ui.available_width() - tokens::SPACE_5).max(tokens::SPACE_8);
    let (bar_rect, _) = ui.allocate_exact_size(
        Vec2::new(bar_width, tokens::SLIDER_TRACK_H),
        Sense::hover(),
    );
    let track = Rect::from_center_size(
        bar_rect.center(),
        Vec2::new(bar_rect.width(), tokens::SLIDER_TRACK_H),
    );
    ui.painter()
        .rect_filled(track, CornerRadius::ZERO, theme.border_subtle);
    if let Some(level) = level {
        if level > 0 {
            let mut fill = track;
            fill.set_width(track.width() * level as f32 / 100.0);
            ui.painter().rect_filled(
                fill,
                CornerRadius::ZERO,
                if low { theme.error } else { theme.accent },
            );
        }
    }
}

// ---------------------------------------------------------------------------
// TOP BAR
// ---------------------------------------------------------------------------
fn topbar(app: &mut App, ui: &mut Ui, theme: &Theme, wide: bool) {
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), tokens::TOPBAR_H),
        Sense::hover(),
    );
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - tokens::BORDER_W * 0.5,
        Stroke::new(tokens::BORDER_W, theme.border_subtle),
    );
    let title = page_title(app.page);
    let mut chosen: Option<String> = None;
    let mut toggle_panel = false;

    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    child.horizontal(|ui| {
        ui.add_space(tokens::PAGE_PAD);
        let _ = text::h1(ui, title);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(tokens::PAGE_PAD);
            if !wide {
                if icon_button(ui, Icon::Settings, "Pannello", panel_open(ui.ctx())).clicked() {
                    toggle_panel = true;
                }
                ui.add_space(tokens::SPACE_2);
            }
            let options: Vec<(usize, &str)> = app
                .profiles
                .iter()
                .enumerate()
                .map(|(index, name)| (index, name.as_str()))
                .collect();
            let active = app
                .profiles
                .iter()
                .position(|name| name == &app.active_profile)
                .unwrap_or(0);
            let select = Select::new("profile_select", &options, Some(active))
                .width(tokens::PROFILE_SELECT_W)
                .show(ui, theme);
            if select.changed {
                if let Some(index) = select.selected {
                    chosen = app.profiles.get(index).cloned();
                }
            }
            ui.add_space(tokens::SPACE_3);
            ui.label(
                RichText::new("PROFILO")
                    .font(FontId::new(
                        tokens::font::OVERLINE_SIZE,
                        theme::family_semibold(),
                    ))
                    .color(theme.text_muted),
            );
        });
    });

    if toggle_panel {
        set_panel_open(ui.ctx(), !panel_open(ui.ctx()));
    }
    if let Some(name) = chosen {
        app.apply_profile(&name);
    }
}

// ---------------------------------------------------------------------------
// VETRINA
// ---------------------------------------------------------------------------
fn showcase(app: &mut App, ui: &mut Ui, theme: &Theme) {
    let area = ui.available_rect_before_wrap();

    let inner = Rect::from_min_max(
        Pos2::new(area.left() + tokens::PAGE_PAD, area.top()),
        Pos2::new(area.right() - tokens::PAGE_PAD, area.bottom()),
    );

    let value = match app.page {
        Page::Dpi => format!("{} DPI", app.dpi),
        Page::Polling => format!("{} Hz", app.polling),
        Page::Battery => app
            .battery
            .map(|(level, _, _)| format!("{level}%"))
            .unwrap_or_else(|| "—".into()),
        _ => String::new(),
    };
    let annotation = match app.page {
        Page::Dpi => Some(Annotation {
            label: "Sensore",
            value: &value,
        }),
        Page::Polling => Some(Annotation {
            label: "Interfaccia",
            value: &value,
        }),
        Page::Battery => Some(Annotation {
            label: "Batteria",
            value: &value,
        }),
        _ => None,
    };

    let layout = app.mouse_layout();
    if let Some(index) = canvas::mouse_canvas(
        ui,
        theme,
        inner,
        layout,
        annotation,
        app.photo.as_ref(),
    ) {
        app.page = Page::Remap;
        crate::views::remap::open_editor(app, index);
    }
}

// ---------------------------------------------------------------------------
// PANNELLO
// ---------------------------------------------------------------------------
fn panel(app: &mut App, ui: &mut Ui, theme: &Theme, drawer: bool) {
    let rect = ui.max_rect();
    let dirty = app.is_dirty();
    let footer_h = if dirty { tokens::PANEL_FOOTER_H } else { 0.0 };
    let footer_top = rect.bottom() - footer_h;
    ui.painter()
        .rect_filled(rect, CornerRadius::ZERO, theme.panel);
    if !drawer {
        ui.painter().vline(
            rect.left() + tokens::BORDER_W * 0.5,
            rect.y_range(),
            Stroke::new(tokens::BORDER_W, theme.border_subtle),
        );
    }

    let mut content_top = rect.top();
    if drawer {
        let header_h = tokens::SPACE_12;
        let header_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), header_h));
        let mut header = ui.new_child(
            UiBuilder::new()
                .max_rect(header_rect)
                .layout(Layout::right_to_left(Align::Center)),
        );
        header.add_space(tokens::SPACE_3);
        if icon_button(&mut header, Icon::X, "Chiudi", false).clicked() {
            set_panel_open(ui.ctx(), false);
        }
        ui.painter().hline(
            rect.x_range(),
            rect.top() + header_h - tokens::BORDER_W * 0.5,
            Stroke::new(tokens::BORDER_W, theme.border_subtle),
        );
        content_top = rect.top() + header_h;
    }

    let scroll_height = (footer_top - content_top).max(tokens::SPACE_12);
    let body_rect = Rect::from_min_max(
        Pos2::new(rect.left(), content_top),
        Pos2::new(rect.right(), footer_top),
    );
    let mut body = ui.new_child(
        UiBuilder::new()
            .max_rect(body_rect)
            .layout(Layout::top_down(Align::Min)),
    );
    egui::ScrollArea::vertical()
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .max_height(scroll_height)
        .auto_shrink([false, false])
        .show(&mut body, |ui| {
            ui.add_space(tokens::SPACE_5);
            ui.horizontal(|ui| {
                ui.add_space(tokens::SPACE_5);
                ui.vertical(|ui| {
                    ui.set_width(
                        (rect.width() - tokens::SPACE_5 * 2.0 - tokens::SCROLLBAR_W)
                            .max(tokens::SPACE_5),
                    );
                    match app.page {
                        Page::Dpi => crate::views::dpi::panel(app, ui),
                        Page::Polling => crate::views::polling::panel(app, ui),
                        Page::Remap => crate::views::remap::panel(app, ui),
                        Page::Magnetic => crate::views::magnetic::panel(app, ui),
                        Page::Macro => crate::views::macro_page::panel(app, ui),
                        Page::Battery => crate::views::battery::panel(app, ui),
                        Page::Avanzate => {}
                    }
                    ui.add_space(tokens::SPACE_6);
                });
            });
        });

    if dirty {
        let footer_rect = Rect::from_min_max(Pos2::new(rect.left(), footer_top), rect.max);
        let mut footer = ui.new_child(
            UiBuilder::new()
                .max_rect(footer_rect)
                .layout(Layout::top_down(Align::Min)),
        );
        footer.painter().hline(
            footer_rect.x_range(),
            footer_top + tokens::BORDER_W * 0.5,
            Stroke::new(tokens::BORDER_W, theme.border_subtle),
        );
        footer.add_space(tokens::SPACE_3);
        footer.horizontal(|ui| {
            ui.add_space(tokens::SPACE_5);
            ui.label(
                RichText::new("Modificato")
                    .font(theme::font_mono(tokens::font::CAPTION_SIZE))
                    .color(theme.text_secondary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(tokens::SPACE_5);
                if ui
                    .add(
                        Button::secondary("Ripristina")
                            .icon(Icon::RotateCcw)
                            .size(Size::Small),
                    )
                    .clicked()
                {
                    app.revert_to_device();
                }
            });
        });
    }
}

// ---------------------------------------------------------------------------
// DRAWER
// ---------------------------------------------------------------------------
fn drawer(app: &mut App, ctx: &egui::Context, theme: &Theme) {
    let screen = ctx.screen_rect();
    if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
        set_panel_open(ctx, false);
        return;
    }

    let backdrop = egui::Area::new(Id::new("drawer_backdrop"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, response) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(
                rect,
                CornerRadius::ZERO,
                tokens::color(tokens::color::OVERLAY),
            );
            response
        });
    if backdrop.inner.clicked() {
        set_panel_open(ctx, false);
        return;
    }

    egui::Area::new(Id::new("drawer"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::new(screen.right() - tokens::PANEL_W, screen.top()))
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(theme.panel)
                .stroke(Stroke::new(tokens::BORDER_W, theme.border_subtle))
                .inner_margin(egui::Margin::ZERO)
                .show(ui, |ui| {
                    ui.set_width(tokens::PANEL_W);
                    ui.set_height(screen.height());
                    panel(app, ui, theme, true);
                });
        });
}

fn panel_open(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp::<bool>(Id::new(PANEL_OPEN_KEY)))
        .unwrap_or(false)
}

fn set_panel_open(ctx: &egui::Context, open: bool) {
    ctx.data_mut(|data| data.insert_temp(Id::new(PANEL_OPEN_KEY), open));
    ctx.request_repaint();
}

fn page_title(page: Page) -> &'static str {
    match page {
        Page::Dpi => "Sensore",
        Page::Polling => "Polling",
        Page::Remap => "Tasti",
        Page::Magnetic => "Tasti magnetici",
        Page::Macro => "Macro",
        Page::Battery => "Batteria",
        Page::Avanzate => "Avanzate",
    }
}
