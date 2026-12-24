//! Pagine tastiera (OpenKey): tasti e combinazioni, macro, LED, polling, batteria.

use crate::app::{App, KbPage, KbUi, ViewMode};
use crate::keyboard::{macro_event_label, KbKeyEntry, KbRgbCatalog};
use crate::ui::icons::{self, battery_icon, Icon};
use crate::ui::theme::{self, tokens, Theme};
use crate::ui::widgets::{
    badge::{self, Tone},
    button::{icon_button_sm, Button, Size},
    foundation::hairline,
    input,
    segmented::SegmentedControl,
    select::Select,
    text,
};
use crate::views::common::{bar, readout, section, status};
use eframe::egui::{
    self, Align, Align2, CornerRadius, FontId, Layout, Pos2, Rect, RichText, ScrollArea, Sense,
    Stroke, StrokeKind, Ui, UiBuilder, Vec2,
};
use serde_json::{json, Value};

const POLLING_RATES: [u32; 7] = [125, 250, 500, 1000, 2000, 4000, 8000];

enum Action {
    Picker,
    Page(KbPage),
    Layer(String),
    SelectSlot(u32),
    UpdateAction,
    ResetKeymap,
    ApplyKeymap,
    NewMacro,
    SelectMacro(usize),
    AddMacroKey,
    AddMacroDelay,
    RemoveMacroEvent(usize),
    RemoveMacro,
    ApplyMacros,
    ApplyRgb,
    SetPolling(u32),
    ApplyPolling,
    RefreshPolling,
    RefreshBattery,
}

pub(crate) fn draw(app: &mut App, ctx: &egui::Context) {
    let theme = Theme::load(ctx);
    if app.kb_ui.is_none() {
        app.view = ViewMode::Picker;
        return;
    }
    let screen = ctx.screen_rect();
    let mut actions: Vec<Action> = Vec::new();

    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(theme.canvas))
        .show(ctx, |ui| {
            let sidebar_rect = Rect::from_min_size(
                screen.min,
                Vec2::new(tokens::SIDEBAR_W, screen.height()),
            );
            zone(ui, sidebar_rect, |ui| sidebar(app, ui, &theme, &mut actions));

            let panel_width = tokens::PANEL_W;
            let content_rect = Rect::from_min_max(
                Pos2::new(sidebar_rect.right(), screen.top()),
                Pos2::new(screen.right() - panel_width, screen.bottom()),
            );
            zone(ui, content_rect, |ui| {
                topbar(app, ui, &theme);
                stage(app, ui, &theme, &mut actions);
            });

            let panel_rect = Rect::from_min_max(
                Pos2::new(screen.right() - panel_width, screen.top()),
                screen.max,
            );
            zone(ui, panel_rect, |ui| panel(app, ui, &theme, &mut actions));
        });

    for action in actions {
        apply_action(app, action);
    }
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

fn page_title(page: KbPage) -> &'static str {
    match page {
        KbPage::Tasti => "Tasti",
        KbPage::Macro => "Macro",
        KbPage::Led => "LED",
        KbPage::Polling => "Polling",
        KbPage::Batteria => "Batteria",
    }
}

// ---------------------------------------------------------------------------
// SIDEBAR
// ---------------------------------------------------------------------------

fn sidebar(app: &App, ui: &mut Ui, theme: &Theme, actions: &mut Vec<Action>) {
    let Some(state) = app.kb_ui.as_ref() else {
        return;
    };
    let rect = ui.max_rect();
    ui.painter()
        .rect_filled(rect, CornerRadius::ZERO, theme.panel);
    ui.painter().vline(
        rect.right() - tokens::BORDER_W * 0.5,
        rect.y_range(),
        Stroke::new(tokens::BORDER_W, theme.border_subtle),
    );

    ui.add_space(tokens::SPACE_5);
    let name = crate::app::truncate_chars(&state.snapshot.display_name(), 20);
    ui.horizontal(|ui| {
        ui.add_space(tokens::SPACE_5);
        let (logo_rect, _) = ui.allocate_exact_size(Vec2::splat(tokens::LOGO_SIZE), Sense::hover());
        ui.painter().rect_filled(
            logo_rect,
            CornerRadius::same(tokens::RADIUS_CONTROL as u8),
            theme.accent,
        );
        icons::paint(
            ui.painter(),
            Rect::from_center_size(logo_rect.center(), Vec2::splat(tokens::ICON_INLINE)),
            Icon::Keyboard,
            theme.text_on_accent,
        );
        ui.add_space(tokens::SPACE_3);
        let _ = text::h2(ui, &name);
    });
    ui.add_space(tokens::SPACE_3);
    ui.horizontal(|ui| {
        ui.add_space(tokens::SPACE_5);
        if ui
            .add(Button::secondary("Dispositivi").size(Size::Small))
            .clicked()
        {
            actions.push(Action::Picker);
        }
    });

    ui.add_space(tokens::SPACE_5);
    ui.spacing_mut().item_spacing.y = tokens::NAV_ITEM_GAP;
    nav_group(
        ui,
        "Dispositivo",
        &[
            (KbPage::Tasti, "Tasti", Icon::Pointer),
            (KbPage::Led, "LED", Icon::Info),
            (KbPage::Polling, "Polling", Icon::Pulse),
        ],
        state.page,
        theme,
        actions,
    );
    ui.add_space(tokens::SPACE_5);
    nav_group(
        ui,
        "Azioni",
        &[(KbPage::Macro, "Macro", Icon::Terminal)],
        state.page,
        theme,
        actions,
    );
    ui.add_space(tokens::SPACE_5);
    let battery_icon_kind = state
        .snapshot
        .battery
        .as_ref()
        .map(|b| battery_icon(b.level.clamp(0, 100) as u8, b.charging.unwrap_or(false)))
        .unwrap_or(Icon::BatteryMedium);
    nav_group(
        ui,
        "Stato",
        &[(KbPage::Batteria, "Batteria", battery_icon_kind)],
        state.page,
        theme,
        actions,
    );

    // Footer
    let footer_rect = Rect::from_min_max(
        Pos2::new(rect.left(), rect.bottom() - tokens::SIDEBAR_FOOTER_H),
        rect.max,
    );
    let mut footer = ui.new_child(
        UiBuilder::new()
            .max_rect(footer_rect)
            .layout(Layout::top_down(Align::Min)),
    );
    footer.spacing_mut().item_spacing.y = 0.0;
    footer.spacing_mut().interact_size.y = 0.0;
    footer.painter().hline(
        footer_rect.x_range(),
        footer_rect.top() + tokens::BORDER_W * 0.5,
        Stroke::new(tokens::BORDER_W, theme.border_subtle),
    );
    footer.add_space(tokens::SPACE_4);
    footer.horizontal(|ui| {
        ui.add_space(tokens::SPACE_5);
        let _ = badge::status(ui, "Collegata", Tone::Success);
    });
    footer.add_space(tokens::SPACE_3);
    footer.horizontal(|ui| {
        ui.add_space(tokens::SPACE_5);
        let level = state.snapshot.battery.as_ref().map(|b| b.level.clamp(0, 100) as u8);
        let charging = state
            .snapshot
            .battery
            .as_ref()
            .and_then(|b| b.charging)
            .unwrap_or(false);
        let icon = level
            .map(|v| battery_icon(v, charging))
            .unwrap_or(Icon::BatteryMedium);
        icons::icon(ui, icon, tokens::ICON_BADGE, theme.text_secondary);
        ui.label(
            RichText::new(match level {
                Some(v) => format!("{v}%"),
                None => "—".into(),
            })
            .font(theme::font_numeric(tokens::font::CAPTION_SIZE))
            .color(theme.text_primary),
        );
        ui.label(
            RichText::new(state.snapshot.transport())
                .font(theme::font_mono(tokens::font::CAPTION_SIZE))
                .color(theme.text_muted),
        );
    });
    footer.add_space(tokens::SPACE_3);
    footer.horizontal(|ui| {
        ui.add_space(tokens::SPACE_5);
        ui.label(
            RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                .font(theme::font_mono(tokens::font::OVERLINE_SIZE))
                .color(theme.text_muted),
        );
    });
}

fn nav_group(
    ui: &mut Ui,
    title: &str,
    items: &[(KbPage, &str, Icon)],
    current: KbPage,
    theme: &Theme,
    actions: &mut Vec<Action>,
) {
    ui.horizontal(|ui| {
        ui.add_space(tokens::SPACE_5);
        let _ = text::overline(ui, title);
    });
    ui.add_space(tokens::SPACE_2);
    ui.spacing_mut().item_spacing.y = tokens::NAV_ITEM_GAP;
    for (page, label, icon) in items {
        if nav_item(ui, theme, *icon, label, current == *page).clicked() {
            actions.push(Action::Page(*page));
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

// ---------------------------------------------------------------------------
// TOP BAR + STAGE
// ---------------------------------------------------------------------------

fn topbar(app: &App, ui: &mut Ui, theme: &Theme) {
    let Some(state) = app.kb_ui.as_ref() else {
        return;
    };
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), tokens::TOPBAR_H),
        Sense::hover(),
    );
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - tokens::BORDER_W * 0.5,
        Stroke::new(tokens::BORDER_W, theme.border_subtle),
    );
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    child.horizontal(|ui| {
        ui.add_space(tokens::PAGE_PAD);
        let _ = text::h1(ui, page_title(state.page));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(tokens::PAGE_PAD);
            ui.label(
                RichText::new(state.snapshot.transport())
                    .font(theme::font_mono(tokens::font::CAPTION_SIZE))
                    .color(theme.text_muted),
            );
        });
    });
}

fn stage(app: &App, ui: &mut Ui, theme: &Theme, actions: &mut Vec<Action>) {
    let Some(state) = app.kb_ui.as_ref() else {
        return;
    };
    let outer = ui.available_rect_before_wrap();
    let area = outer.shrink2(Vec2::new(tokens::PAGE_PAD, tokens::SPACE_5));

    match state.page {
        KbPage::Tasti => board_stage(ui, theme, area, state, actions),
        KbPage::Led => {
            let tint = state.rgb.as_ref().map(|rgb| rgb.color.to_egui());
            board_stage_tinted(ui, theme, area, state, tint);
        }
        KbPage::Macro => {
            let summary = state
                .selected_macro
                .and_then(|pos| state.macros.get(pos))
                .map(|m| {
                    (
                        m.name
                            .clone()
                            .filter(|n| !n.trim().is_empty())
                            .unwrap_or_else(|| format!("Macro {}", m.index + 1)),
                        m.events.len(),
                    )
                });
            let painter = ui.painter().with_clip_rect(area);
            match summary {
                Some((name, events)) => {
                    painter.text(
                        area.center() - Vec2::new(0.0, 14.0),
                        Align2::CENTER_CENTER,
                        name,
                        FontId::new(40.0, theme::family_semibold()),
                        theme.text_primary,
                    );
                    painter.text(
                        area.center() + Vec2::new(0.0, 34.0),
                        Align2::CENTER_CENTER,
                        format!("{events} azioni"),
                        theme::font_mono(tokens::font::BODY_SIZE),
                        theme.text_secondary,
                    );
                }
                None => {
                    painter.text(
                        area.center(),
                        Align2::CENTER_CENTER,
                        "Nessuna macro",
                        FontId::new(28.0, theme::family_semibold()),
                        theme.text_muted,
                    );
                }
            }
        }
        KbPage::Polling => {
            let value = state
                .snapshot
                .polling
                .or(state.polling_draft)
                .map(|hz| format!("{hz}"))
                .unwrap_or_else(|| "—".into());
            let painter = ui.painter().with_clip_rect(area);
            painter.text(
                area.center() - Vec2::new(0.0, 14.0),
                Align2::CENTER_CENTER,
                value,
                theme::font_numeric(72.0),
                theme.text_primary,
            );
            painter.text(
                area.center() + Vec2::new(0.0, 50.0),
                Align2::CENTER_CENTER,
                "Hz",
                theme::font_mono(tokens::font::BODY_SIZE),
                theme.text_muted,
            );
        }
        KbPage::Batteria => {
            let painter = ui.painter().with_clip_rect(area);
            let value = state
                .snapshot
                .battery
                .as_ref()
                .map(|b| format!("{}%", b.level.clamp(0, 100)))
                .unwrap_or_else(|| "—".into());
            painter.text(
                area.center() - Vec2::new(0.0, 14.0),
                Align2::CENTER_CENTER,
                value,
                theme::font_numeric(72.0),
                theme.text_primary,
            );
            painter.text(
                area.center() + Vec2::new(0.0, 50.0),
                Align2::CENTER_CENTER,
                state.snapshot.transport(),
                theme::font_mono(tokens::font::BODY_SIZE),
                theme.text_muted,
            );
        }
    }
}

fn board_metrics(area: Rect, width: f32, height: f32) -> (Pos2, f32) {
    let w = width.max(1.0);
    let h = height.max(1.0);
    let scale = ((area.width() - 16.0) / w)
        .min((area.height() - 16.0) / h)
        .max(2.0);
    let board = Vec2::new(w * scale, h * scale);
    let origin = area.center() - board * 0.5;
    (origin, scale)
}

fn board_stage(ui: &mut Ui, theme: &Theme, area: Rect, state: &KbUi, actions: &mut Vec<Action>) {
    let Some(layout) = state.snapshot.layout.as_ref() else {
        ui.painter().with_clip_rect(area).text(
            area.center(),
            Align2::CENTER_CENTER,
            "Layout della tastiera non disponibile",
            theme::font_label(),
            theme.text_muted,
        );
        return;
    };
    let (origin, scale) = board_metrics(area, layout.width, layout.height);
    let font = FontId::new((scale * 0.24).clamp(7.0, 12.0), theme::family_medium());
    for key in &layout.keys {
        let rect = Rect::from_min_size(
            origin + Vec2::new(key.x * scale, key.y * scale),
            Vec2::new(key.w * scale, key.h * scale),
        )
        .shrink(1.5);
        if rect.width() < 4.0 || rect.height() < 4.0 {
            continue;
        }
        let slot_key = key.slot.to_string();
        let present = state.present_slots.contains_key(&slot_key);
        let selected = state.selected_slot == Some(key.slot);
        let response = ui.interact(rect, ui.id().with(("kb-key", key.slot)), Sense::click());
        let hovered = response.hovered();
        let fill = if selected {
            theme.elevated
        } else if hovered {
            theme.surface
        } else if present {
            theme.surface
        } else {
            theme.panel
        };
        ui.painter()
            .rect_filled(rect, CornerRadius::same(3), fill);
        let stroke = if selected {
            Stroke::new(2.0_f32, theme.accent)
        } else if present {
            Stroke::new(1.0_f32, theme.border_active)
        } else {
            Stroke::new(1.0_f32, theme.border_subtle)
        };
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(3),
            stroke,
            StrokeKind::Inside,
        );

        let label = match state.present_slots.get(&slot_key) {
            Some(action) => state.snapshot.action_label(action),
            None => key.label.clone(),
        };
        let max_chars = ((rect.width() - 4.0) / (font.size * 0.62)).max(1.0) as usize;
        let shown = if label.chars().count() > max_chars {
            label.chars().take(max_chars).collect::<String>()
        } else {
            label
        };
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            shown,
            font.clone(),
            if present {
                theme.text_primary
            } else {
                theme.text_secondary
            },
        );
        if response.clicked() {
            actions.push(Action::SelectSlot(key.slot));
        }
        if hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
}

fn board_stage_tinted(
    ui: &mut Ui,
    theme: &Theme,
    area: Rect,
    state: &KbUi,
    tint: Option<egui::Color32>,
) {
    let Some(layout) = state.snapshot.layout.as_ref() else {
        ui.painter().with_clip_rect(area).text(
            area.center(),
            Align2::CENTER_CENTER,
            "Layout della tastiera non disponibile",
            theme::font_label(),
            theme.text_muted,
        );
        return;
    };
    let (origin, scale) = board_metrics(area, layout.width, layout.height);
    let font = FontId::new((scale * 0.22).clamp(7.0, 11.0), theme::family_medium());
    let fill = tint
        .map(|c| {
            egui::Color32::from_rgb(
                (c.r() as u16 * 55 / 100) as u8,
                (c.g() as u16 * 55 / 100) as u8,
                (c.b() as u16 * 55 / 100) as u8,
            )
        })
        .unwrap_or(theme.panel);
    for key in &layout.keys {
        let rect = Rect::from_min_size(
            origin + Vec2::new(key.x * scale, key.y * scale),
            Vec2::new(key.w * scale, key.h * scale),
        )
        .shrink(1.5);
        if rect.width() < 4.0 || rect.height() < 4.0 {
            continue;
        }
        ui.painter()
            .rect_filled(rect, CornerRadius::same(3), fill);
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(3),
            Stroke::new(1.0_f32, theme.border_subtle),
            StrokeKind::Inside,
        );
        if rect.width() > 20.0 {
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                key.label.chars().take(3).collect::<String>(),
                font.clone(),
                theme.text_secondary,
            );
        }
    }
}

// ---------------------------------------------------------------------------
// PANNELLO
// ---------------------------------------------------------------------------

fn panel(app: &mut App, ui: &mut Ui, theme: &Theme, actions: &mut Vec<Action>) {
    let Some(state) = app.kb_ui.as_mut() else {
        return;
    };
    let rect = ui.max_rect();
    ui.painter()
        .rect_filled(rect, CornerRadius::ZERO, theme.panel);
    ui.painter().vline(
        rect.left() + tokens::BORDER_W * 0.5,
        rect.y_range(),
        Stroke::new(tokens::BORDER_W, theme.border_subtle),
    );
    let body_rect = rect.shrink2(Vec2::new(tokens::SPACE_5, tokens::SPACE_5));
    let mut body = ui.new_child(
        UiBuilder::new()
            .max_rect(body_rect)
            .layout(Layout::top_down(Align::Min)),
    );
    egui::ScrollArea::vertical()
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .max_height(rect.height() - tokens::SPACE_5 * 2.0)
        .auto_shrink([false, false])
        .show(&mut body, |ui| {
            ui.set_width((rect.width() - tokens::SPACE_5 * 2.0).max(120.0));
            match state.page {
                KbPage::Tasti => panel_keys(ui, theme, state, actions),
                KbPage::Macro => panel_macros(ui, theme, state, actions),
                KbPage::Led => panel_led(ui, theme, state, actions),
                KbPage::Polling => panel_polling(ui, theme, state, actions),
                KbPage::Batteria => panel_battery(ui, theme, state, actions),
            }
            ui.add_space(tokens::SPACE_6);
        });
}

fn write_status(ui: &mut Ui, state: &KbUi) {
    ui.add_space(tokens::SPACE_3);
    hairline(ui);
    ui.add_space(tokens::SPACE_2);
    if !state.status.is_empty() {
        status(ui, &state.status, state.status_ok);
    }
}

fn plain_keyboard_entries(snapshot: &crate::keyboard::KbSnapshot) -> Vec<(String, String)> {
    snapshot
        .catalog
        .iter()
        .filter(|entry| {
            entry.action.get("kind").and_then(Value::as_str) == Some("keyboard")
                && entry.action.get("modifiers").and_then(Value::as_u64).unwrap_or(0) == 0
                && entry.action.get("usage").and_then(Value::as_u64).unwrap_or(0) != 0
        })
        .map(|entry| (entry.id.clone(), entry.name.clone()))
        .collect()
}

fn filter_entries(entries: &[(String, String)], query: &str) -> Vec<(String, String)> {
    let q = query.trim().to_lowercase();
    entries
        .iter()
        .filter(|(_, name)| q.is_empty() || name.to_lowercase().contains(&q))
        .take(48)
        .cloned()
        .collect()
}

fn key_picker(ui: &mut Ui, theme: &Theme, state: &mut KbUi, entries: &[(String, String)]) {
    let _ = input::text_input(
        ui,
        &mut state.edit_key_query,
        "Cerca tasto (es. A, F5, Invio)",
        ui.available_width(),
    );
    ui.add_space(tokens::SPACE_2);
    let filtered = filter_entries(entries, &state.edit_key_query);
    let selected_name = entries
        .iter()
        .find(|(id, _)| *id == state.edit_key_id)
        .map(|(_, name)| name.clone());
    ui.label(
        RichText::new(match &selected_name {
            Some(name) => format!("Scelto: {name}"),
            None => "Nessun tasto scelto".into(),
        })
        .font(theme::font_small())
        .color(if selected_name.is_some() {
            theme.text_primary
        } else {
            theme.text_muted
        }),
    );
    ui.add_space(tokens::SPACE_2);
    ScrollArea::vertical()
        .id_salt("kb_key_picker")
        .max_height(170.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (id, name) in &filtered {
                let active = state.edit_key_id == *id;
                let (rect, response) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 26.0),
                    Sense::click(),
                );
                if active {
                    ui.painter().rect_filled(rect, CornerRadius::ZERO, theme.surface);
                } else if response.hovered() {
                    ui.painter().rect_filled(rect, CornerRadius::ZERO, theme.elevated);
                }
                ui.painter().text(
                    Pos2::new(rect.left() + tokens::SPACE_2, rect.center().y),
                    Align2::LEFT_CENTER,
                    name,
                    theme::font_small(),
                    if active {
                        theme.text_primary
                    } else {
                        theme.text_secondary
                    },
                );
                if response.clicked() {
                    state.edit_key_id = id.clone();
                }
            }
            if filtered.is_empty() {
                ui.label(
                    RichText::new("Nessun tasto trovato")
                        .font(theme::font_small())
                        .color(theme.text_muted),
                );
            }
        });
}

fn panel_keys(ui: &mut Ui, theme: &Theme, state: &mut KbUi, actions: &mut Vec<Action>) {
    section(ui, "Mappatura");
    let writable = state.snapshot.can_write("keymap") && !state.writing;
    if !state.snapshot.can_write("keymap") {
        let _ = badge::status(ui, "Tasti in sola lettura", Tone::Warning);
        ui.add_space(tokens::SPACE_2);
    }

    if state.snapshot.layers.len() > 1 {
        let layers = state.snapshot.layers.clone();
        let options: Vec<(usize, &str)> = layers
            .iter()
            .enumerate()
            .map(|(index, name)| {
                (
                    index,
                    match name.as_str() {
                        "base" => "Base",
                        "fn" => "Fn",
                        "layer2" => "Layer 2",
                        "layer3" => "Layer 3",
                        other => other,
                    },
                )
            })
            .collect();
        let selected = layers.iter().position(|name| *name == state.layer);
        let response = SegmentedControl::new("kb_layer", &options, selected)
            .mono(false)
            .show(ui, theme);
        if response.changed {
            if let Some(index) = response.selected {
                if let Some(layer) = layers.get(index).cloned() {
                    actions.push(Action::Layer(layer));
                }
            }
        }
        ui.add_space(tokens::SPACE_3);
    }

    let Some(slot) = state.selected_slot else {
        let customized = state.present_slots.len();
        let _ = text::hint(
            ui,
            "Seleziona un tasto sulla tastiera per cambiare cosa fa. Puoi assegnare un tasto, una scorciatoia (per esempio Ctrl+C), una macro o disabilitarlo.",
        );
        ui.add_space(tokens::SPACE_3);
        ui.label(
            RichText::new(format!("Tasti personalizzati: {customized}"))
                .font(theme::font_mono(tokens::font::CAPTION_SIZE))
                .color(theme.text_muted),
        );
        write_status(ui, state);
        return;
    };

    let key_label = state
        .snapshot
        .layout
        .as_ref()
        .and_then(|layout| layout.key_for_slot(slot))
        .map(|key| key.label.clone())
        .unwrap_or_else(|| format!("Tasto {slot}"));
    let current = state.action_for(slot);
    let _ = text::h2(ui, &key_label);
    ui.label(
        RichText::new(format!("Ora: {}", state.snapshot.action_label(&current)))
            .font(theme::font_small())
            .color(theme.text_secondary),
    );
    ui.add_space(tokens::SPACE_3);

    let mut kinds: Vec<(usize, &'static str)> = vec![(0, "Predefinito"), (1, "Tasto")];
    if state.snapshot.supports_kind("keyboard") {
        kinds.push((2, "Combinazione"));
    }
    let macro_ok = state.snapshot.supports_kind("macro") && !state.macros.is_empty();
    if macro_ok {
        kinds.push((3, "Macro"));
    }
    if state.snapshot.supports_kind("disabled") {
        kinds.push((4, "Disabilita"));
    }
    if state.edit_kind > 0 && !kinds.iter().any(|(k, _)| *k == state.edit_kind) {
        state.edit_kind = 0;
    }

    ui.horizontal_wrapped(|ui| {
        for (kind, label) in &kinds {
            let active = state.edit_kind == *kind;
            let response = ui.add(
                Button::secondary(label)
                    .size(Size::Small),
            );
            if response.clicked() {
                state.edit_kind = *kind;
            }
            if active {
                ui.painter().rect_stroke(
                    response.rect,
                    CornerRadius::same(tokens::RADIUS_CONTROL as u8),
                    Stroke::new(tokens::FOCUS_W, theme.accent),
                    StrokeKind::Inside,
                );
            }
        }
    });
    ui.add_space(tokens::SPACE_3);

    let entries = plain_keyboard_entries(&state.snapshot);
    match state.edit_kind {
        1 => {
            ui.label(
                RichText::new("Tasto da assegnare")
                    .font(theme::font_small())
                    .color(theme.text_muted),
            );
            ui.add_space(tokens::SPACE_1);
            key_picker(ui, theme, state, &entries);
        }
        2 => {
            ui.label(
                RichText::new("Modificatori (Ctrl, Shift, Alt, Win)")
                    .font(theme::font_small())
                    .color(theme.text_muted),
            );
            ui.add_space(tokens::SPACE_1);
            ui.horizontal_wrapped(|ui| {
                for (bit, label) in [(0x01u8, "Ctrl"), (0x02, "Shift"), (0x04, "Alt"), (0x08, "Win")] {
                    let active = state.edit_mods & bit != 0;
                    let response = ui.add(Button::secondary(label).size(Size::Small));
                    if response.clicked() {
                        if active {
                            state.edit_mods &= !bit;
                        } else {
                            state.edit_mods |= bit;
                        }
                    }
                    if active {
                        ui.painter().rect_stroke(
                            response.rect,
                            CornerRadius::same(tokens::RADIUS_CONTROL as u8),
                            Stroke::new(tokens::FOCUS_W, theme.accent),
                            StrokeKind::Inside,
                        );
                    }
                }
            });
            ui.add_space(tokens::SPACE_2);
            let usage = state
                .snapshot
                .key_entry(&state.edit_key_id.clone())
                .and_then(|entry| entry.action.get("usage"))
                .and_then(Value::as_u64)
                .unwrap_or(0);
            let preview = json!({
                "kind": "keyboard",
                "usage": usage,
                "modifiers": state.edit_mods,
            });
            ui.label(
                RichText::new(format!(
                    "Combinazione: {}",
                    state.snapshot.action_label(&preview)
                ))
                .font(theme::font_mono(tokens::font::CAPTION_SIZE))
                .color(theme.text_primary),
            );
            ui.add_space(tokens::SPACE_2);
            ui.label(
                RichText::new("Tasto della combinazione")
                    .font(theme::font_small())
                    .color(theme.text_muted),
            );
            ui.add_space(tokens::SPACE_1);
            key_picker(ui, theme, state, &entries);
        }
        3 => {
            let names: Vec<String> = state
                .macros
                .iter()
                .map(|m| {
                    m.name
                        .clone()
                        .filter(|n| !n.trim().is_empty())
                        .unwrap_or_else(|| format!("Macro {}", m.index + 1))
                })
                .collect();
            let options: Vec<(usize, &str)> = state
                .macros
                .iter()
                .zip(names.iter())
                .map(|(m, name)| (m.index, name.as_str()))
                .collect();
            let selected = options
                .iter()
                .position(|(index, _)| *index == state.edit_macro);
            let response = Select::new("kb_key_macro", &options, selected)
                .width(ui.available_width())
                .show(ui, theme);
            if response.changed {
                if let Some(position) = response.selected {
                    if let Some((index, _)) = options.get(position) {
                        state.edit_macro = *index;
                    }
                }
            }
        }
        4 => {
            let _ = text::hint(ui, "Il tasto non invia nulla alla tastiera.");
        }
        _ => {
            let _ = text::hint(ui, "Il tasto usa la funzione predefinita.");
        }
    }

    ui.add_space(tokens::SPACE_3);
    if state.edit_kind != 0
        && ui
            .add(
                Button::primary("Assegna")
                    .icon(Icon::Check)
                    .enabled(writable),
            )
            .clicked()
    {
        actions.push(Action::UpdateAction);
    }

    if state.keymap_dirty {
        ui.add_space(tokens::SPACE_3);
        hairline(ui);
        ui.add_space(tokens::SPACE_2);
        if ui
            .add(Button::primary("Applica alla tastiera").enabled(writable))
            .clicked()
        {
            actions.push(Action::ApplyKeymap);
        }
        ui.add_space(tokens::SPACE_2);
        if ui
            .add(Button::secondary("Annulla modifiche"))
            .clicked()
        {
            actions.push(Action::ResetKeymap);
        }
    }
    write_status(ui, state);
}

fn panel_macros(ui: &mut Ui, theme: &Theme, state: &mut KbUi, actions: &mut Vec<Action>) {
    section(ui, "Macro");
    if !state.snapshot.supports("macros") && state.macros.is_empty() {
        let message = state
            .snapshot
            .macro_error
            .clone()
            .unwrap_or_else(|| "Questa tastiera non gestisce macro tramite OpenKey.".into());
        let _ = text::hint(ui, &message);
        write_status(ui, state);
        return;
    }
    if let Some(limits) = state.snapshot.macro_limits.clone() {
        ui.label(
            RichText::new(format!(
                "Slot: {} · Attesa {}–{} ms",
                limits.slots.max(1),
                limits.min_delay_ms.max(1),
                limits.max_delay_ms.max(limits.min_delay_ms.max(1))
            ))
            .font(theme::font_mono(tokens::font::CAPTION_SIZE))
            .color(theme.text_muted),
        );
        ui.add_space(tokens::SPACE_2);
    }
    let writable = state.snapshot.can_write("macros") && !state.writing;
    if ui
        .add(
            Button::secondary("Nuova macro")
                .icon(Icon::Terminal)
                .size(Size::Small)
                .enabled(writable),
        )
        .clicked()
    {
        actions.push(Action::NewMacro);
    }
    ui.add_space(tokens::SPACE_3);

    if !state.macros.is_empty() {
        let names: Vec<(usize, String)> = state
            .macros
            .iter()
            .enumerate()
            .map(|(pos, m)| {
                (
                    pos,
                    m.name
                        .clone()
                        .filter(|n| !n.trim().is_empty())
                        .unwrap_or_else(|| format!("Macro {}", m.index + 1)),
                )
            })
            .collect();
        ScrollArea::vertical()
            .id_salt("kb_macro_list")
            .max_height(120.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (pos, name) in &names {
                    let active = state.selected_macro == Some(*pos);
                    let (rect, response) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 28.0),
                        Sense::click(),
                    );
                    if active {
                        ui.painter().rect_filled(rect, CornerRadius::ZERO, theme.surface);
                    } else if response.hovered() {
                        ui.painter().rect_filled(rect, CornerRadius::ZERO, theme.elevated);
                    }
                    ui.painter().text(
                        Pos2::new(rect.left() + tokens::SPACE_2, rect.center().y),
                        Align2::LEFT_CENTER,
                        crate::app::truncate_chars(name, 30),
                        theme::font_small(),
                        if active {
                            theme.text_primary
                        } else {
                            theme.text_secondary
                        },
                    );
                    if response.clicked() {
                        actions.push(Action::SelectMacro(*pos));
                    }
                }
            });
        ui.add_space(tokens::SPACE_3);
    }

    let Some(pos) = state.selected_macro.filter(|pos| *pos < state.macros.len()) else {
        let _ = text::hint(ui, "Scegli una macro o creane una nuova.");
        write_status(ui, state);
        return;
    };

    // Nome
    let mut name = state.macros[pos].name.clone().unwrap_or_default();
    if input::text_input(ui, &mut name, "Nome macro", ui.available_width()).changed() {
        state.macros[pos].name = Some(name);
        state.macro_dirty = true;
    }
    ui.add_space(tokens::SPACE_3);

    // Azioni della macro
    ui.label(
        RichText::new("Azioni")
            .font(theme::font_small())
            .color(theme.text_muted),
    );
    ui.add_space(tokens::SPACE_1);
    let snapshot_ref = &state.snapshot;
    let events = state.macros[pos].events.clone();
    let mut remove_event: Option<usize> = None;
    ScrollArea::vertical()
        .id_salt("kb_macro_events")
        .max_height(150.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if events.is_empty() {
                ui.label(
                    RichText::new("Nessuna azione: aggiungi un tasto o un'attesa.")
                        .font(theme::font_small())
                        .color(theme.text_muted),
                );
            }
            for (index, event) in events.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{:02}", index + 1))
                            .font(theme::font_numeric(tokens::font::CAPTION_SIZE))
                            .color(theme.text_muted),
                    );
                    ui.label(
                        RichText::new(macro_event_label(event, snapshot_ref))
                            .font(theme::font_small())
                            .color(theme.text_primary),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button_sm(ui, Icon::X, "Elimina azione", false).clicked() {
                            remove_event = Some(index);
                        }
                    });
                });
            }
        });
    if let Some(index) = remove_event {
        actions.push(Action::RemoveMacroEvent(index));
    }
    ui.add_space(tokens::SPACE_3);

    // Aggiungi tasto
    let entries = plain_keyboard_entries(&state.snapshot);
    let names: Vec<String> = entries.iter().map(|(_, name)| name.clone()).collect();
    let options: Vec<(usize, &str)> = names
        .iter()
        .enumerate()
        .map(|(index, name)| (index, name.as_str()))
        .collect();
    let selected = entries
        .iter()
        .position(|(id, _)| *id == state.macro_key_id);
    let response = Select::new("kb_macro_key", &options, selected)
        .width(ui.available_width())
        .show(ui, theme);
    if response.changed {
        if let Some(index) = response.selected {
            if let Some((id, _)) = entries.get(index) {
                state.macro_key_id = id.clone();
            }
        }
    }
    ui.add_space(tokens::SPACE_2);
    ui.horizontal(|ui| {
        if ui
            .add(
                Button::secondary("Aggiungi tasto")
                    .size(Size::Small)
                    .enabled(writable),
            )
            .clicked()
        {
            actions.push(Action::AddMacroKey);
        }
        ui.add_space(tokens::SPACE_2);
        let mut delay = state.macro_delay_ms;
        if input::number_input(ui, &mut delay, 1..=10000, "ms", 96.0) {
            state.macro_delay_ms = delay;
        }
        if ui
            .add(
                Button::secondary("Aggiungi attesa")
                    .size(Size::Small)
                    .enabled(writable),
            )
            .clicked()
        {
            actions.push(Action::AddMacroDelay);
        }
    });

    ui.add_space(tokens::SPACE_3);
    if ui
        .add(Button::primary("Applica macro").enabled(writable && state.macro_dirty))
        .clicked()
    {
        actions.push(Action::ApplyMacros);
    }
    ui.add_space(tokens::SPACE_2);
    if ui
        .add(Button::danger("Elimina macro").size(Size::Small).enabled(writable))
        .clicked()
    {
        actions.push(Action::RemoveMacro);
    }
    write_status(ui, state);
}

fn panel_led(ui: &mut Ui, theme: &Theme, state: &mut KbUi, actions: &mut Vec<Action>) {
    section(ui, "Illuminazione");
    let Some(catalog) = state.snapshot.rgb_catalog.clone() else {
        let message = state
            .snapshot
            .rgb_error
            .clone()
            .unwrap_or_else(|| "Questa tastiera non espone effetti LED tramite OpenKey.".into());
        let _ = text::hint(ui, &message);
        write_status(ui, state);
        return;
    };
    if state.rgb.is_none() {
        state.rgb = default_rgb_from(&state.snapshot, &catalog);
    }
    let Some(rgb) = state.rgb.as_mut() else {
        let _ = text::hint(ui, "LED non disponibili su questa tastiera.");
        write_status(ui, state);
        return;
    };
    let writable = state.snapshot.can_write("rgb") && !state.writing;

    // Effetti
    if !catalog.effects.is_empty() {
        let options: Vec<(i32, &str)> = catalog
            .effects
            .iter()
            .map(|effect| (effect.id, effect.name.as_str()))
            .collect();
        let selected = options
            .iter()
            .position(|(id, _)| *id == rgb.effect)
            .and_then(|position| options.get(position))
            .map(|(id, _)| *id);
        ui.label(
            RichText::new("Effetto")
                .font(theme::font_small())
                .color(theme.text_muted),
        );
        ui.add_space(tokens::SPACE_1);
        let response = Select::new("kb_rgb_effect", &options, selected)
            .width(ui.available_width())
            .show(ui, theme);
        if response.changed {
            if let Some(id) = response.selected {
                rgb.effect = id;
                state.rgb_dirty = true;
            }
        }
        ui.add_space(tokens::SPACE_3);
    }

    let controls = catalog
        .effect(rgb.effect)
        .map(|effect| effect.controls.clone())
        .unwrap_or_default();

    if controls.color {
        ui.label(
            RichText::new(format!("Colore {}", rgb.color.hex()))
                .font(theme::font_small())
                .color(theme.text_muted),
        );
        ui.add_space(tokens::SPACE_1);
        for (label, id) in [("R", "kb_rgb_r"), ("G", "kb_rgb_g"), ("B", "kb_rgb_b")] {
            let current = match label {
                "R" => rgb.color.r,
                "G" => rgb.color.g,
                _ => rgb.color.b,
            };
            let slider = crate::ui::widgets::slider::Slider::new(id, current, 0, 255)
                .unit(label)
                .show(ui, theme);
            if slider.changed {
                match label {
                    "R" => rgb.color.r = slider.value,
                    "G" => rgb.color.g = slider.value,
                    _ => rgb.color.b = slider.value,
                }
                state.rgb_dirty = true;
            }
        }
        ui.add_space(tokens::SPACE_2);
    }

    if controls.colorful {
        let mut colorful = rgb.colorful;
        if ui.checkbox(&mut colorful, "Colori arcobaleno").changed() {
            rgb.colorful = colorful;
            state.rgb_dirty = true;
        }
        ui.add_space(tokens::SPACE_2);
    }

    if controls.brightness {
        let (min, max) = catalog.brightness_range();
        let slider = crate::ui::widgets::slider::Slider::new("kb_rgb_bright", rgb.brightness, min, max)
            .unit("Luminosità")
            .show(ui, theme);
        if slider.changed {
            rgb.brightness = slider.value;
            state.rgb_dirty = true;
        }
    }
    if controls.speed {
        let (min, max) = catalog.speed_range();
        let slider = crate::ui::widgets::slider::Slider::new("kb_rgb_speed", rgb.speed, min, max)
            .unit("Velocità")
            .show(ui, theme);
        if slider.changed {
            rgb.speed = slider.value;
            state.rgb_dirty = true;
        }
    }
    if !controls.direction.is_empty() {
        let options: Vec<(usize, &str)> = controls
            .direction
            .iter()
            .enumerate()
            .map(|(index, dir)| {
                (
                    index,
                    match dir.as_str() {
                        "left" => "Sinistra",
                        "right" => "Destra",
                        "up" => "Su",
                        "down" => "Giù",
                        "clockwise" => "Orario",
                        "anticlockwise" => "Antiorario",
                        "inwards" => "Verso dentro",
                        "outwards" => "Verso fuori",
                        other => other,
                    },
                )
            })
            .collect();
        let selected = controls.direction.iter().position(|d| *d == rgb.direction);
        ui.add_space(tokens::SPACE_2);
        let response = Select::new("kb_rgb_dir", &options, selected)
            .width(ui.available_width())
            .show(ui, theme);
        if response.changed {
            if let Some(position) = response.selected {
                if let Some((_, dir)) = controls.direction.iter().enumerate().nth(position) {
                    rgb.direction = dir.clone();
                    state.rgb_dirty = true;
                }
            }
        }
    }

    ui.add_space(tokens::SPACE_3);
    if ui
        .add(Button::primary("Applica LED").enabled(writable))
        .clicked()
    {
        actions.push(Action::ApplyRgb);
    }
    write_status(ui, state);
}

fn default_rgb_from(
    snapshot: &crate::keyboard::KbSnapshot,
    catalog: &KbRgbCatalog,
) -> Option<crate::keyboard::KbRgb> {
    if !snapshot.supports("rgb") {
        return None;
    }
    let effect = catalog
        .effects
        .first()
        .map(|e| e.id)
        .or(catalog.custom_effect)
        .unwrap_or(1);
    let (bmin, bmax) = catalog.brightness_range();
    let (smin, smax) = catalog.speed_range();
    let direction = catalog
        .effect(effect)
        .and_then(|e| e.controls.direction.first().cloned())
        .unwrap_or_else(|| "left".into());
    Some(crate::keyboard::KbRgb {
        effect,
        color: crate::keyboard::KbColor { r: 255, g: 255, b: 255 },
        colorful: false,
        color2: None,
        brightness: ((bmin + bmax) / 2).max(bmin),
        speed: ((smin + smax) / 2).max(smin),
        direction,
    })
}

fn panel_polling(ui: &mut Ui, theme: &Theme, state: &mut KbUi, actions: &mut Vec<Action>) {
    section(ui, "Frequenza di polling");
    let read_value = state.snapshot.polling;
    ui.label(
        RichText::new(match read_value {
            Some(hz) => format!("Letta dalla tastiera: {hz} Hz"),
            None => "Valore letto non disponibile".into(),
        })
        .font(theme::font_mono(tokens::font::CAPTION_SIZE))
        .color(theme.text_secondary),
    );
    ui.add_space(tokens::SPACE_3);
    let writable = state.snapshot.can_write("pollingRate") && !state.writing;
    if !state.snapshot.supports("pollingRate") {
        let _ = badge::status(ui, "Polling non configurabile", Tone::Warning);
        ui.add_space(tokens::SPACE_2);
    }
    ui.horizontal_wrapped(|ui| {
        for rate in POLLING_RATES {
            let active = state.polling_draft == Some(rate);
            let label = format!("{rate} Hz");
            let response = ui.add(Button::secondary(&label).size(Size::Small));
            if response.clicked() {
                state.polling_draft = Some(rate);
                actions.push(Action::SetPolling(rate));
            }
            if active {
                ui.painter().rect_stroke(
                    response.rect,
                    CornerRadius::same(tokens::RADIUS_CONTROL as u8),
                    Stroke::new(tokens::FOCUS_W, theme.accent),
                    StrokeKind::Inside,
                );
            }
        }
    });
    ui.add_space(tokens::SPACE_3);
    ui.horizontal(|ui| {
        if ui
            .add(Button::primary("Applica polling").enabled(writable && state.polling_draft.is_some()))
            .clicked()
        {
            actions.push(Action::ApplyPolling);
        }
        ui.add_space(tokens::SPACE_2);
        if ui
            .add(Button::secondary("Rileggi").icon(Icon::RotateCcw))
            .clicked()
        {
            actions.push(Action::RefreshPolling);
        }
    });
    if let Some(error) = &state.snapshot.polling_error {
        ui.add_space(tokens::SPACE_2);
        status(ui, error, false);
    }
    write_status(ui, state);
}

fn panel_battery(ui: &mut Ui, theme: &Theme, state: &mut KbUi, actions: &mut Vec<Action>) {
    section(ui, "Batteria");
    let battery = state.snapshot.battery.clone();
    let transport = state.snapshot.transport();
    match &battery {
        Some(battery) => {
            let level = battery.level.clamp(0, 100) as u8;
            let charging = battery.charging.unwrap_or(false);
            ui.label(
                RichText::new(format!("{level}%"))
                    .font(theme::font_numeric(tokens::font::DISPLAY_SIZE))
                    .color(theme.text_primary),
            );
            ui.add_space(tokens::SPACE_2);
            bar(
                ui,
                theme,
                level as f32 / 100.0,
                if level <= 20 && !charging {
                    theme.error
                } else {
                    theme.accent
                },
            );
            ui.add_space(tokens::SPACE_3);
            ui.label(
                RichText::new(if charging {
                    "In carica".to_string()
                } else {
                    "A batteria".to_string()
                })
                .font(theme::font_mono(tokens::font::CAPTION_SIZE))
                .color(theme.text_secondary),
            );
            ui.add_space(tokens::SPACE_1);
            ui.label(
                RichText::new(format!("Collegamento: {transport}"))
                    .font(theme::font_mono(tokens::font::CAPTION_SIZE))
                    .color(theme.text_secondary),
            );
        }
        None => {
            let message = state
                .snapshot
                .battery_error
                .clone()
                .unwrap_or_else(|| {
                    "La tastiera non riporta il livello della batteria su questo collegamento."
                        .into()
                });
            let _ = text::hint(ui, &message);
            ui.add_space(tokens::SPACE_2);
            ui.label(
                RichText::new(format!("Collegamento: {transport}"))
                    .font(theme::font_mono(tokens::font::CAPTION_SIZE))
                    .color(theme.text_secondary),
            );
        }
    }
    ui.add_space(tokens::SPACE_4);
    if ui
        .add(Button::secondary("Rileggi batteria").icon(Icon::RotateCcw).enabled(!state.writing))
        .clicked()
    {
        actions.push(Action::RefreshBattery);
    }
    let _ = readout;
    write_status(ui, state);
}

// ---------------------------------------------------------------------------
// AZIONI
// ---------------------------------------------------------------------------

fn apply_action(app: &mut App, action: Action) {
    match action {
        Action::Picker => app.open_picker(),
        Action::Page(page) => {
            if let Some(ui) = app.kb_ui.as_mut() {
                ui.page = page;
            }
        }
        Action::Layer(layer) => {
            if let Some(ui) = app.kb_ui.as_mut() {
                ui.load_layer(&layer);
            }
        }
        Action::SelectSlot(slot) => {
            if let Some(ui) = app.kb_ui.as_mut() {
                ui.select_slot(slot);
            }
        }
        Action::UpdateAction => {
            if let Some(ui) = app.kb_ui.as_mut() {
                ui.update_selected_action();
            }
        }
        Action::ResetKeymap => {
            if let Some(ui) = app.kb_ui.as_mut() {
                let layer = ui.layer.clone();
                ui.load_layer(&layer);
                ui.status = "Modifiche annullate.".into();
                ui.status_ok = true;
            }
        }
        Action::ApplyKeymap => {
            let payload = app.kb_ui.as_ref().map(|ui| ui.keymap_payload());
            if let Some(payload) = payload {
                app.kb_write("setKeymap", payload);
            }
        }
        Action::NewMacro => {
            if let Some(ui) = app.kb_ui.as_mut() {
                ui.new_macro();
            }
        }
        Action::SelectMacro(pos) => {
            if let Some(ui) = app.kb_ui.as_mut() {
                ui.selected_macro = Some(pos);
            }
        }
        Action::AddMacroKey => {
            if let Some(ui) = app.kb_ui.as_mut() {
                ui.add_macro_key();
            }
        }
        Action::AddMacroDelay => {
            if let Some(ui) = app.kb_ui.as_mut() {
                ui.add_macro_delay();
            }
        }
        Action::RemoveMacroEvent(index) => {
            if let Some(ui) = app.kb_ui.as_mut() {
                ui.remove_macro_event(index);
            }
        }
        Action::RemoveMacro => {
            if let Some(ui) = app.kb_ui.as_mut() {
                ui.remove_selected_macro();
            }
        }
        Action::ApplyMacros => {
            let payload = app.kb_ui.as_ref().map(|ui| json!({ "macros": ui.macros }));
            if let Some(payload) = payload {
                app.kb_write("setMacros", payload);
            }
        }
        Action::ApplyRgb => {
            let rgb = app.kb_ui.as_ref().and_then(|ui| ui.rgb.clone());
            if let Some(rgb) = rgb {
                if let Ok(value) = serde_json::to_value(&rgb) {
                    app.kb_write("setRgb", value);
                }
            }
        }
        Action::SetPolling(rate) => {
            if let Some(ui) = app.kb_ui.as_mut() {
                ui.polling_draft = Some(rate);
            }
        }
        Action::ApplyPolling => {
            let rate = app.kb_ui.as_ref().and_then(|ui| ui.polling_draft);
            if let Some(rate) = rate {
                app.kb_write("setPolling", json!(rate));
            }
        }
        Action::RefreshPolling => app.kb_write("polling", Value::Null),
        Action::RefreshBattery => app.kb_write("battery", Value::Null),
    }
}

// Import non usati tenuti per chiarezza dei tipi nelle firme pubbliche.
#[allow(dead_code)]
fn _unused(_: &KbKeyEntry) {}
