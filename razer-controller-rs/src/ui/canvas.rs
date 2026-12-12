//! Fase 3: disegno vettoriale del mouse con pin numerati.
//!
//! Il disegno non usa immagini: solo rettangoli, linee e testo del tema. I pin
//! 01-05 corrispondono ai cinque tasti rimappabili e condividono lo stato di
//! evidenziazione con l'elenco accanto (hover bidirezionale).

use crate::ui::theme::{self, tokens, Theme};
use eframe::egui::{
    self, Align2, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};

/// Tasti rimappabili nell'ordine dei pin.
pub const BUTTONS: [(&str, &str); 5] = [
    ("button_left", "Pulsante sinistro"),
    ("button_right", "Pulsante destro"),
    ("button_middle", "Rotellina"),
    ("button_x1", "Laterale 1"),
    ("button_x2", "Laterale 2"),
];

const CANVAS_H: f32 = 320.0;
/// Curve del guscio del mouse: non sono angoli di interfaccia.
const SHELL_TOP_RADIUS: f32 = 46.0;
const SHELL_BOTTOM_RADIUS: f32 = 22.0;
const PIN_SIZE: f32 = 18.0;

const HOT_KEY: &str = "remap_hot_button";

/// Indice del tasto evidenziato, condiviso tra disegno ed elenco.
pub fn hot(ui: &egui::Ui) -> Option<usize> {
    ui.ctx().data(|data| data.get_temp(egui::Id::new(HOT_KEY)))
}

pub fn set_hot(ui: &egui::Ui, value: Option<usize>) {
    ui.ctx()
        .data_mut(|data| data.insert_temp(egui::Id::new(HOT_KEY), value));
}

pub struct CanvasResponse {
    /// Tasto cliccato in questo frame.
    pub clicked: Option<usize>,
}

pub fn mouse_canvas(ui: &mut egui::Ui, theme: &Theme) -> CanvasResponse {
    let (rect, _response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), CANVAS_H), Sense::hover());
    let painter = ui.painter_at(rect);

    grid(&painter, rect, theme);

    let body_h = rect.height() * 0.78;
    let body_w = body_h * 0.52;
    let body = Rect::from_center_size(rect.center(), Vec2::new(body_w, body_h));

    // Guscio.
    painter.rect(
        body,
        CornerRadius {
            nw: SHELL_TOP_RADIUS as u8,
            ne: SHELL_TOP_RADIUS as u8,
            sw: SHELL_BOTTOM_RADIUS as u8,
            se: SHELL_BOTTOM_RADIUS as u8,
        },
        theme.control,
        Stroke::new(tokens::BORDER_WIDTH, theme.border_active),
        StrokeKind::Inside,
    );

    let current_hot = hot(ui);
    let top = body.top() + tokens::BORDER_WIDTH;
    let button_h = body.height() * 0.36;
    let gap = tokens::BORDER_WIDTH;
    let left_button = Rect::from_min_max(
        egui::pos2(body.left() + tokens::BORDER_WIDTH, top),
        egui::pos2(body.center().x - gap * 0.5, top + button_h),
    );
    let right_button = Rect::from_min_max(
        egui::pos2(body.center().x + gap * 0.5, top),
        egui::pos2(body.right() - tokens::BORDER_WIDTH, top + button_h),
    );

    paint_button(&painter, left_button, theme, current_hot == Some(0), true);
    paint_button(&painter, right_button, theme, current_hot == Some(1), false);

    // Rotellina.
    let wheel = Rect::from_center_size(
        egui::pos2(body.center().x, top + button_h * 0.48),
        Vec2::new(12.0, 34.0),
    );
    let wheel_stroke = if current_hot == Some(2) {
        Stroke::new(tokens::BORDER_WIDTH, theme.accent)
    } else {
        Stroke::new(tokens::BORDER_WIDTH, theme.border_active)
    };
    painter.rect(
        wheel,
        CornerRadius::same(tokens::RADIUS_MD as u8),
        theme.panel,
        wheel_stroke,
        StrokeKind::Inside,
    );
    for step in 1..4 {
        let y = wheel.top() + wheel.height() * step as f32 / 4.0;
        painter.line_segment(
            [egui::pos2(wheel.left() + 2.0, y), egui::pos2(wheel.right() - 2.0, y)],
            Stroke::new(tokens::BORDER_WIDTH, theme.border_subtle),
        );
    }

    // Tasto DPI dietro la rotellina: non è rimappabile, nessun pin.
    let dpi_button = Rect::from_center_size(
        egui::pos2(body.center().x, top + button_h + 10.0),
        Vec2::new(18.0, 10.0),
    );
    painter.rect(
        dpi_button,
        CornerRadius::same(tokens::RADIUS_SM as u8),
        theme.elevated,
        Stroke::new(tokens::BORDER_WIDTH, theme.border_subtle),
        StrokeKind::Inside,
    );
    painter.text(
        egui::pos2(dpi_button.center().x, dpi_button.bottom() + 8.0),
        Align2::CENTER_CENTER,
        "DPI",
        FontId::new(tokens::SIZE_SMALL * 0.9, theme::family_medium()),
        theme.text_muted,
    );

    // Pulsanti laterali sinistri.
    let side_1 = Rect::from_min_size(
        egui::pos2(body.left() + tokens::BORDER_WIDTH, body.top() + body.height() * 0.50),
        Vec2::new(6.0, 22.0),
    );
    let side_2 = Rect::from_min_size(
        egui::pos2(body.left() + tokens::BORDER_WIDTH, body.top() + body.height() * 0.65),
        Vec2::new(6.0, 22.0),
    );
    for (rect, is_hot) in [(side_1, current_hot == Some(3)), (side_2, current_hot == Some(4))] {
        painter.rect(
            rect,
            CornerRadius::same(tokens::RADIUS_SM as u8),
            if is_hot { theme.elevated } else { theme.panel },
            Stroke::new(
                tokens::BORDER_WIDTH,
                if is_hot { theme.accent } else { theme.border_subtle },
            ),
            StrokeKind::Inside,
        );
    }

    // Cucitura centrale.
    painter.line_segment(
        [
            egui::pos2(body.center().x, top + button_h),
            egui::pos2(body.center().x, body.bottom() - SHELL_BOTTOM_RADIUS),
        ],
        Stroke::new(tokens::BORDER_WIDTH, theme.border_subtle),
    );

    let side_x = body.left() - 44.0;
    let pins: [(usize, Pos2, Pos2); 5] = [
        (
            0,
            egui::pos2(left_button.center().x, left_button.bottom() - 14.0),
            egui::pos2(side_x, body.top() + 26.0),
        ),
        (
            1,
            egui::pos2(right_button.center().x, right_button.bottom() - 14.0),
            egui::pos2(body.right() + 44.0, body.top() + 26.0),
        ),
        (
            2,
            egui::pos2(wheel.center().x, wheel.top()),
            egui::pos2(body.center().x, body.top() - 24.0),
        ),
        (
            3,
            egui::pos2(side_1.right(), side_1.center().y),
            egui::pos2(side_x, side_1.center().y),
        ),
        (
            4,
            egui::pos2(side_2.right(), side_2.center().y),
            egui::pos2(side_x, side_2.center().y),
        ),
    ];

    let mut clicked = None;
    for (index, from, center) in pins {
        let is_hot = current_hot == Some(index);
        painter.line_segment(
            [from, center],
            Stroke::new(
                tokens::BORDER_WIDTH,
                if is_hot { theme.accent } else { theme.border_subtle },
            ),
        );
        let pin = Rect::from_center_size(center, Vec2::splat(PIN_SIZE));
        painter.rect(
            pin,
            CornerRadius::same(tokens::RADIUS_SM as u8),
            if is_hot { theme.accent } else { theme.panel },
            Stroke::new(
                tokens::BORDER_WIDTH,
                if is_hot { theme.accent } else { theme.border_active },
            ),
            StrokeKind::Inside,
        );
        painter.text(
            pin.center(),
            Align2::CENTER_CENTER,
            format!("{:02}", index + 1),
            FontId::new(tokens::SIZE_SMALL, theme::family_mono_medium()),
            if is_hot { theme.canvas } else { theme.text_secondary },
        );

        let hit = ui.interact(
            pin.expand(4.0),
            ui.id().with(("remap_pin", index)),
            Sense::click(),
        );
        if hit.hovered() {
            set_hot(ui, Some(index));
        }
        if hit.clicked() {
            clicked = Some(index);
        }
    }

    CanvasResponse { clicked }
}

fn paint_button(painter: &egui::Painter, rect: Rect, theme: &Theme, is_hot: bool, is_left: bool) {
    let radius = CornerRadius {
        nw: if is_left { SHELL_TOP_RADIUS as u8 } else { 6 },
        ne: if is_left { 6 } else { SHELL_TOP_RADIUS as u8 },
        sw: 3,
        se: 3,
    };
    let fill = if is_hot { theme.elevated } else { theme.panel };
    let stroke = if is_hot {
        theme.accent
    } else {
        theme.border_subtle
    };
    painter.rect(
        rect,
        radius,
        fill,
        Stroke::new(tokens::BORDER_WIDTH, stroke),
        StrokeKind::Inside,
    );
}

fn grid(painter: &egui::Painter, rect: Rect, theme: &Theme) {
    let step = 32.0;
    let stroke = Stroke::new(tokens::BORDER_WIDTH, theme.border_subtle);
    let mut x = rect.left() + step;
    while x < rect.right() {
        painter.line_segment([egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())], stroke);
        x += step;
    }
    let mut y = rect.top() + step;
    while y < rect.bottom() {
        painter.line_segment([egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)], stroke);
        y += step;
    }
    painter.line_segment(
        [
            egui::pos2(rect.center().x, rect.top()),
            egui::pos2(rect.center().x, rect.bottom()),
        ],
        Stroke::new(tokens::BORDER_WIDTH, theme.border_active),
    );
}
