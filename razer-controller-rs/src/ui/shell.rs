//! Layout a tre zone: sidebar 240, contenuto centrale, pannello 360 o drawer.

use crate::app::{App, Page};
use crate::ui::canvas::{self, Annotation};
use crate::ui::icons::{self, battery_icon, Icon};
use crate::ui::theme::{self, tokens, Theme};
use crate::ui::widgets::{
    button::{icon_button, Button},
    select::Select,
    text,
};
use eframe::egui::{
    self, Align, Align2, CornerRadius, FontId, Id, Layout, Pos2, Rect, Sense, Stroke,
    StrokeKind, Ui, UiBuilder, Vec2,
};

const PANEL_OPEN_KEY: &str = "panel_open";

pub(crate) fn draw(app: &mut App, ctx: &egui::Context) {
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

            let panel_width = if wide { tokens::PANEL_W } else { 0.0 };
            let content_rect = Rect::from_min_max(
                Pos2::new(sidebar_rect.right(), screen.top()),
                Pos2::new(screen.right() - panel_width, screen.bottom()),
            );
            zone(ui, content_rect, |ui| {
                topbar(app, ui, &theme, wide);
                showcase(app, ui, &theme);
            });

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
    ui.painter()
        .rect_filled(ui.max_rect(), CornerRadius::ZERO, theme.panel);
    ui.spacing_mut().item_spacing.y = tokens::NAV_ITEM_GAP;

    ui.add_space(tokens::SPACE_5);
    let device_name = app.short_name();
    ui.horizontal(|ui| {
        ui.add_space(tokens::SPACE_5);
        logo(ui, theme);
        ui.add_space(tokens::SPACE_3);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = tokens::SPACE_1;
            text::h2(ui, &device_name);
            text::hint(ui, "Control Center");
        });
    });

    ui.add_space(tokens::SPACE_6);
    nav_group(
        ui,
        "Dispositivo",
        &[
            (Page::Dpi, "Sensore", Icon::Crosshair),
            (Page::Polling, "Polling", Icon::Wifi),
            (Page::Remap, "Tasti", Icon::Pointer),
        ],
        app,
        theme,
    );
    ui.add_space(tokens::SPACE_6);
    nav_group(
        ui,
        "Azioni",
        &[(Page::Macro, "Macro", Icon::Zap)],
        app,
        theme,
    );
    ui.add_space(tokens::SPACE_6);
    let battery = app
        .battery
        .map(|(level, _, charging)| battery_icon(level, charging))
        .unwrap_or(Icon::BatteryMedium);
    nav_group(
        ui,
        "Stato",
        &[(Page::Battery, "Batteria", battery)],
        app,
        theme,
    );

    let footer_height = tokens::SPACE_16
        + tokens::SPACE_3
        + tokens::SPACE_3
        + tokens::SPACE_5
        + tokens::SPACE_4;
    let footer_rect = Rect::from_min_max(
        Pos2::new(ui.max_rect().left(), ui.max_rect().bottom() - footer_height),
        ui.max_rect().max,
    );
    let mut footer = ui.new_child(
        UiBuilder::new()
            .max_rect(footer_rect)
            .layout(Layout::top_down(Align::Min)),
    );
    footer.spacing_mut().item_spacing.y = 0.0;
    footer.add_space(tokens::SPACE_3);
    footer.horizontal(|ui| {
        ui.add_space(tokens::SPACE_4);
        device_card(app, ui, theme);
    });
    footer.add_space(tokens::SPACE_3);
    footer.horizontal(|ui| {
        ui.add_space(tokens::SPACE_5);
        text::hint(ui, "v2.0.0");
    });
    footer.add_space(tokens::SPACE_4);
}

fn logo(ui: &mut Ui, theme: &Theme) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(tokens::LOGO_SIZE), Sense::hover());
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(tokens::RADIUS_SM as u8),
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
        text::overline(ui, title);
    });
    ui.add_space(tokens::SPACE_2);
    ui.spacing_mut().item_spacing.y = tokens::NAV_ITEM_GAP;
    for (page, label, icon) in items {
        if nav_item(ui, theme, *icon, label, app.page == *page).clicked() {
            app.page = *page;
        }
    }
}

fn nav_item(ui: &mut Ui, theme: &Theme, icon: Icon, label: &str, active: bool) -> egui::Response {
    let (full, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), tokens::NAV_H),
        Sense::click(),
    );
    let rect = Rect::from_min_size(
        Pos2::new(full.left() + tokens::SPACE_2, full.top()),
        Vec2::new(full.width() - tokens::SPACE_4, full.height()),
    );
    let hovered = response.hovered();
    let radius = CornerRadius::same(tokens::RADIUS_MD as u8);

    if active {
        ui.painter().rect_filled(rect, radius, theme.accent);
    } else if hovered {
        ui.painter()
            .rect_filled(rect, radius, theme.elevated);
    }

    let (icon_color, text_color) = if active {
        (theme.text_on_accent, theme.text_on_accent)
    } else if hovered {
        (theme.text_primary, theme.text_primary)
    } else {
        (theme.text_secondary, theme.text_secondary)
    };

    icons::paint(
        ui.painter(),
        Rect::from_center_size(
            Pos2::new(
                rect.left() + tokens::SPACE_3 + tokens::ICON_SIDEBAR * 0.5,
                rect.center().y,
            ),
            Vec2::splat(tokens::ICON_SIDEBAR),
        ),
        icon,
        icon_color,
    );
    ui.painter().text(
        Pos2::new(
            rect.left() + tokens::SPACE_3 + tokens::ICON_SIDEBAR + tokens::SPACE_3,
            rect.center().y,
        ),
        Align2::LEFT_CENTER,
        label,
        FontId::new(tokens::font::LABEL_SIZE, theme::family_medium()),
        text_color,
    );

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn device_card(app: &App, ui: &mut Ui, theme: &Theme) {
    let width = tokens::SIDEBAR_W - tokens::SPACE_4 * 2.0;
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(width, tokens::SPACE_16),
        Sense::hover(),
    );
    ui.painter().rect(
        rect,
        CornerRadius::same(tokens::RADIUS_MD as u8),
        theme.surface,
        Stroke::new(tokens::BORDER_W, theme.border_subtle),
        StrokeKind::Inside,
    );

    let left = rect.left() + tokens::SPACE_3;
    let top = rect.top() + tokens::SPACE_3;
    icons::paint(
        ui.painter(),
        Rect::from_center_size(
            Pos2::new(
                left + tokens::ICON_INLINE * 0.5,
                top + tokens::ICON_INLINE * 0.5,
            ),
            Vec2::splat(tokens::ICON_INLINE),
        ),
        Icon::Mouse,
        theme.text_secondary,
    );
    ui.painter().text(
        Pos2::new(left + tokens::ICON_INLINE + tokens::SPACE_2, top + tokens::SPACE_2),
        Align2::LEFT_CENTER,
        app.short_name(),
        FontId::new(tokens::font::LABEL_SIZE, theme::family_medium()),
        theme.text_primary,
    );

    let dot = Pos2::new(
        rect.right() - tokens::SPACE_3 - tokens::DOT_D * 0.5,
        top + tokens::SPACE_2,
    );
    if app.device_connected {
        ui.painter().circle_filled(
            dot,
            tokens::DOT_D * 0.5,
            theme.synced,
        );
    } else {
        let color = if app.device_connecting {
            theme.text_secondary
        } else {
            tokens::color(tokens::color::DOT_OFF)
        };
        ui.painter().circle_stroke(
            dot,
            tokens::DOT_D * 0.5,
            Stroke::new(tokens::BORDER_W, color),
        );
    }

    let level = app.battery.map(|(level, _, _)| level).unwrap_or(0);
    let charging = app.battery.map(|(_, _, charging)| charging).unwrap_or(false);
    let low = app.battery.is_some_and(|(level, _, _)| level <= 20);
    let row_y = rect.bottom() - tokens::SPACE_3 - tokens::SPACE_2;
    icons::paint(
        ui.painter(),
        Rect::from_center_size(
            Pos2::new(
                left + tokens::ICON_BADGE * 0.5,
                row_y,
            ),
            Vec2::splat(tokens::ICON_BADGE),
        ),
        battery_icon(level, charging),
        if low { theme.error } else { theme.text_secondary },
    );
    let percent_x = left + tokens::ICON_BADGE + tokens::SPACE_2;
    ui.painter().text(
        Pos2::new(percent_x, row_y),
        Align2::LEFT_CENTER,
        format!("{level}%"),
        FontId::new(tokens::font::CAPTION_SIZE, theme::family_semibold()),
        if low { theme.error } else { theme.text_primary },
    );

    let bar_left = percent_x + tokens::SPACE_10;
    let bar_right = rect.right() - tokens::SPACE_3;
    let bar = Rect::from_min_max(
        Pos2::new(bar_left, row_y - tokens::BORDER_W * 2.0),
        Pos2::new(bar_right.max(bar_left), row_y + tokens::BORDER_W * 2.0),
    );
    ui.painter().rect_filled(
        bar,
        CornerRadius::same(tokens::RADIUS_FULL),
        theme.border_subtle,
    );
    if level > 0 {
        let mut fill = bar;
        fill.set_width(bar.width() * level as f32 / 100.0);
        ui.painter().rect_filled(
            fill,
            CornerRadius::same(tokens::RADIUS_FULL),
            theme.accent,
        );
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
    let (title, subtitle) = page_titles(app.page);
    let mut chosen: Option<String> = None;
    let mut toggle_panel = false;

    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    child.horizontal(|ui| {
        ui.add_space(tokens::PAGE_PAD);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = tokens::SPACE_1;
            text::h1(ui, title);
            text::hint(ui, subtitle);
        });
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
            hotspot: 2,
            label: "Sensore",
            value: &value,
        }),
        Page::Polling => Some(Annotation {
            hotspot: 2,
            label: "Interfaccia",
            value: &value,
        }),
        Page::Battery => Some(Annotation {
            hotspot: 2,
            label: "Batteria",
            value: &value,
        }),
        _ => None,
    };

    if let Some(index) = canvas::mouse_canvas(ui, theme, inner, annotation, app.photo.as_ref()) {
        app.page = Page::Remap;
        crate::views::remap::open_editor(app, index);
    }
    status_badge(ui, app, theme, area);
}

fn status_badge(ui: &mut Ui, app: &App, theme: &Theme, area: Rect) {
    let (label, color, hollow) = if app.device_connected {
        ("Collegato", theme.synced, false)
    } else if app.device_connecting {
        ("Ricerca hardware", theme.text_secondary, true)
    } else {
        ("Non collegato", tokens::color(tokens::color::DOT_OFF), true)
    };
    let font = FontId::new(tokens::font::CAPTION_SIZE, theme::family_medium());
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, theme.text_secondary);
    let width = tokens::SPACE_3 * 2.0
        + tokens::DOT_D
        + tokens::STATUS_BADGE_GAP
        + galley.size().x;
    let rect = Rect::from_center_size(
        Pos2::new(
            area.center().x,
            area.bottom() - tokens::SPACE_6 - tokens::STATUS_BADGE_H * 0.5,
        ),
        Vec2::new(width, tokens::STATUS_BADGE_H),
    );
    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::same(tokens::RADIUS_FULL),
        theme.elevated,
        Stroke::new(tokens::BORDER_W, theme.border_subtle),
        StrokeKind::Inside,
    );
    let dot_x = rect.left() + tokens::SPACE_3 + tokens::DOT_D * 0.5;
    let dot_center = Pos2::new(dot_x, rect.center().y);
    if hollow {
        painter.circle_stroke(
            dot_center,
            tokens::DOT_D * 0.5,
            Stroke::new(tokens::BORDER_W, color),
        );
    } else {
        painter.circle_filled(dot_center, tokens::DOT_D * 0.5, color);
    }
    painter.galley(
        Pos2::new(
            dot_x + tokens::DOT_D * 0.5 + tokens::STATUS_BADGE_GAP,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        theme.text_secondary,
    );
}

// ---------------------------------------------------------------------------
// PANNELLO
// ---------------------------------------------------------------------------
fn panel(app: &mut App, ui: &mut Ui, theme: &Theme, drawer: bool) {
    let rect = ui.max_rect();
    let footer_top = rect.bottom() - tokens::PANEL_FOOTER_H;
    ui.painter()
        .rect_filled(rect, CornerRadius::ZERO, theme.panel);
    if !drawer {
        ui.painter().vline(
            rect.left() + tokens::BORDER_W * 0.5,
            rect.y_range(),
            Stroke::new(tokens::BORDER_W, theme.border_subtle),
        );
    }

    ui.add_space(tokens::SPACE_5);
    let mut close = false;
    ui.horizontal(|ui| {
        ui.add_space(tokens::SPACE_5);
        text::h2(ui, page_titles(app.page).0);
        if drawer {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(tokens::SPACE_3);
                if icon_button(ui, Icon::X, "Chiudi", false).clicked() {
                    close = true;
                }
            });
        }
    });
    ui.add_space(tokens::SPACE_3);
    rule(ui, theme);
    if close {
        set_panel_open(ui.ctx(), false);
    }

    let scroll_height =
        (footer_top - ui.cursor().top()).max(tokens::SPACE_12);
    egui::ScrollArea::vertical()
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .max_height(scroll_height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(tokens::SPACE_5);
            ui.horizontal(|ui| {
                ui.add_space(tokens::SPACE_5);
                ui.vertical(|ui| {
                    ui.set_width(
                        (rect.width()
                            - tokens::SPACE_5 * 2.0
                            - tokens::SCROLLBAR_W)
                            .max(tokens::SPACE_5),
                    );
                    match app.page {
                        Page::Dpi => crate::views::dpi::panel(app, ui),
                        Page::Polling => crate::views::polling::panel(app, ui),
                        Page::Remap => crate::views::remap::panel(app, ui),
                        Page::Macro => crate::views::macro_page::panel(app, ui),
                        Page::Battery => crate::views::battery::panel(app, ui),
                    }
                    ui.add_space(tokens::SPACE_6);
                });
            });
        });

    let footer_rect = Rect::from_min_max(
        Pos2::new(rect.left(), footer_top),
        rect.max,
    );
    let mut footer = ui.new_child(
        UiBuilder::new()
            .max_rect(footer_rect)
            .layout(Layout::top_down(Align::Min)),
    );
    rule(&mut footer, theme);
    panel_footer(app, &mut footer);
}

fn panel_footer(app: &mut App, ui: &mut Ui) {
    ui.add_space(tokens::SPACE_3);
    ui.horizontal(|ui| {
        ui.add_space(tokens::SPACE_5);
        text::hint(ui, "Salvataggio automatico");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(tokens::SPACE_5);
            if ui
                .add(
                    Button::secondary("Ripristina")
                        .icon(Icon::RotateCcw)
                        .size(crate::ui::widgets::button::Size::Small)
                        .enabled(app.is_dirty()),
                )
                .clicked()
            {
                app.revert_to_device();
            }
        });
    });
    ui.add_space(tokens::SPACE_3);
}

fn rule(ui: &mut Ui, theme: &Theme) {
    let y = ui.cursor().top() + tokens::BORDER_W * 0.5;
    ui.painter().hline(
        ui.max_rect().x_range(),
        y,
        Stroke::new(tokens::BORDER_W, theme.border_subtle),
    );
    ui.add_space(tokens::BORDER_W);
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

// ---------------------------------------------------------------------------
// Aiutanti
// ---------------------------------------------------------------------------
fn page_titles(page: Page) -> (&'static str, &'static str) {
    match page {
        Page::Dpi => ("Sensore", "Sensibilità e profili"),
        Page::Polling => ("Polling", "Frequenza di trasmissione"),
        Page::Remap => ("Tasti", "Mappatura dei pulsanti"),
        Page::Macro => ("Macro", "Autoclicker e sequenze"),
        Page::Battery => ("Batteria", "Carica e avvisi"),
    }
}
