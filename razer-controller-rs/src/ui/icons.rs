//! Set unico di icone in stile Lucide, griglia 24, tratto 1.75, angoli tondi.
//!
//! Non c'è una crate di icone: i tracciati sono disegnati con le primitive di
//! egui. Un solo set, nessun font di icone.

#![allow(dead_code)] // transitorio: le schermate arrivano al passo 4

use crate::ui::tokens;
use eframe::egui::{self, Color32, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2};


#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Grid,
    Pointer,
    Crosshair,
    Layers,
    Zap,
    Settings,
    BatteryLow,
    BatteryMedium,
    BatteryFull,
    BatteryCharging,
    Bluetooth,
    Wifi,
    Usb,
    Download,
    RotateCcw,
    Info,
    X,
    ChevronDown,
    ChevronUp,
    ChevronRight,
    Check,
    AlertTriangle,
    Pencil,
    Bell,
    Mouse,
}

/// Icona per il livello di batteria (0-100) e lo stato di ricarica.
pub fn battery_icon(level: u8, charging: bool) -> Icon {
    if charging {
        Icon::BatteryCharging
    } else if level <= 20 {
        Icon::BatteryLow
    } else if level <= 60 {
        Icon::BatteryMedium
    } else {
        Icon::BatteryFull
    }
}

/// Disegna una icona e riserva il suo quadrato.
pub fn icon(ui: &mut Ui, icon: Icon, size: f32, color: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint(ui.painter(), rect, icon, color);
    response
}

/// Disegna una icona dentro un rettangolo già riservato.
pub fn paint(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let size = rect.width().min(rect.height());
    if size <= 0.0 {
        return;
    }
    let pen = Pen {
        painter,
        origin: rect.center() - Vec2::splat(size * 0.5),
        unit: size / tokens::ICON_GRID,
        stroke: Stroke::new(tokens::ICON_STROKE * size / tokens::ICON_GRID, color),
    };

    match icon {
        Icon::Grid => {
            pen.rounded_rect(3.0, 3.0, 7.0, 7.0);
            pen.rounded_rect(14.0, 3.0, 7.0, 7.0);
            pen.rounded_rect(3.0, 14.0, 7.0, 7.0);
            pen.rounded_rect(14.0, 14.0, 7.0, 7.0);
        }
        Icon::Pointer => {
            pen.poly(&[
                (9.0, 9.0),
                (14.0, 21.0),
                (15.8, 15.8),
                (21.0, 14.0),
            ]);
            pen.line((4.0, 4.0), (6.5, 6.5));
            pen.line((5.5, 12.0), (9.0, 12.0));
            pen.line((12.0, 5.5), (12.0, 9.0));
        }
        Icon::Crosshair => {
            pen.circle(12.0, 12.0, 8.0);
            pen.line((12.0, 2.0), (12.0, 6.0));
            pen.line((12.0, 18.0), (12.0, 22.0));
            pen.line((2.0, 12.0), (6.0, 12.0));
            pen.line((18.0, 12.0), (22.0, 12.0));
        }
        Icon::Layers => {
            pen.poly(&[(12.0, 2.0), (22.0, 8.0), (12.0, 14.0), (2.0, 8.0), (12.0, 2.0)]);
            pen.poly(&[(2.0, 12.0), (12.0, 18.0), (22.0, 12.0)]);
            pen.poly(&[(2.0, 16.0), (12.0, 22.0), (22.0, 16.0)]);
        }
        Icon::Zap => {
            pen.poly(&[
                (13.0, 2.0),
                (3.0, 14.0),
                (12.0, 14.0),
                (11.0, 22.0),
                (21.0, 10.0),
                (12.0, 10.0),
                (13.0, 2.0),
            ]);
        }
        Icon::Settings => {
            pen.line((3.0, 6.0), (21.0, 6.0));
            pen.line((3.0, 12.0), (21.0, 12.0));
            pen.line((3.0, 18.0), (21.0, 18.0));
            pen.circle(9.0, 6.0, 2.0);
            pen.circle(15.0, 12.0, 2.0);
            pen.circle(7.0, 18.0, 2.0);
        }
        Icon::BatteryLow | Icon::BatteryMedium | Icon::BatteryFull => {
            pen.rounded_rect(2.0, 7.0, 18.0, 10.0);
            pen.line((22.0, 10.0), (22.0, 14.0));
            let bars = match icon {
                Icon::BatteryLow => 1,
                Icon::BatteryMedium => 2,
                _ => 3,
            };
            for index in 0..bars {
                let x = 5.0 + index as f32 * 4.5;
                pen.line((x, 10.0), (x, 14.0));
            }
        }
        Icon::BatteryCharging => {
            pen.rounded_rect(2.0, 7.0, 18.0, 10.0);
            pen.line((22.0, 10.0), (22.0, 14.0));
            pen.poly(&[(12.0, 9.0), (9.0, 13.0), (11.5, 13.0), (10.5, 16.0), (14.0, 12.0), (11.5, 12.0)]);
        }
        Icon::Bluetooth => {
            pen.poly(&[
                (7.0, 7.0),
                (17.0, 17.0),
                (12.0, 22.0),
                (12.0, 2.0),
                (17.0, 7.0),
                (7.0, 17.0),
            ]);
        }
        Icon::Wifi => {
            pen.arc(12.0, 26.0, 20.0, 222.0, 318.0);
            pen.arc(12.0, 26.0, 15.0, 222.0, 318.0);
            pen.arc(12.0, 26.0, 10.0, 222.0, 318.0);
            pen.circle(12.0, 19.0, 1.0);
        }
        Icon::Usb => {
            pen.line((12.0, 22.0), (12.0, 4.0));
            pen.circle(12.0, 21.0, 1.0);
            pen.poly(&[(10.0, 6.0), (12.0, 3.5), (14.0, 6.0)]);
            pen.line((12.0, 15.0), (16.0, 11.0));
            pen.rounded_rect(16.0, 9.0, 3.5, 3.5);
            pen.circle(8.0, 13.0, 1.5);
        }
        Icon::Download => {
            pen.line((12.0, 3.0), (12.0, 15.0));
            pen.poly(&[(7.0, 10.0), (12.0, 15.0), (17.0, 10.0)]);
            pen.line((4.0, 20.0), (20.0, 20.0));
        }
        Icon::RotateCcw => {
            pen.arc(12.0, 12.0, 9.0, 40.0, 320.0);
            pen.poly(&[(3.0, 3.0), (3.0, 8.0), (8.0, 8.0)]);
        }
        Icon::Info => {
            pen.circle(12.0, 12.0, 9.0);
            pen.line((12.0, 16.0), (12.0, 11.5));
            pen.circle(12.0, 8.0, 0.9);
        }
        Icon::X => {
            pen.line((6.0, 6.0), (18.0, 18.0));
            pen.line((18.0, 6.0), (6.0, 18.0));
        }
        Icon::ChevronDown => {
            pen.poly(&[(6.0, 9.0), (12.0, 15.0), (18.0, 9.0)]);
        }
        Icon::ChevronUp => {
            pen.poly(&[(6.0, 15.0), (12.0, 9.0), (18.0, 15.0)]);
        }
        Icon::ChevronRight => {
            pen.poly(&[(9.0, 6.0), (15.0, 12.0), (9.0, 18.0)]);
        }
        Icon::Check => {
            pen.poly(&[(4.0, 12.5), (9.0, 17.5), (20.0, 6.5)]);
        }
        Icon::AlertTriangle => {
            pen.poly(&[(12.0, 3.0), (22.0, 20.0), (2.0, 20.0), (12.0, 3.0)]);
            pen.line((12.0, 9.0), (12.0, 14.0));
            pen.circle(12.0, 17.0, 0.9);
        }
        Icon::Pencil => {
            pen.poly(&[
                (16.0, 3.0),
                (21.0, 8.0),
                (8.0, 21.0),
                (3.0, 21.0),
                (3.0, 16.0),
                (16.0, 3.0),
            ]);
            pen.line((14.0, 5.0), (19.0, 10.0));
        }
        Icon::Bell => {
            pen.poly(&[(6.0, 16.0), (6.0, 11.0), (8.4, 6.4), (12.0, 5.0), (15.6, 6.4), (18.0, 11.0), (18.0, 16.0)]);
            pen.line((4.0, 16.0), (20.0, 16.0));
            pen.arc(12.0, 17.0, 2.5, 0.0, 180.0);
        }
        Icon::Mouse => {
            pen.rounded_rect(7.0, 2.0, 10.0, 20.0);
            pen.line((12.0, 2.0), (12.0, 9.0));
            pen.rounded_rect(10.5, 11.0, 3.0, 5.0);
        }
    }
}

struct Pen<'a> {
    painter: &'a egui::Painter,
    origin: Pos2,
    unit: f32,
    stroke: Stroke,
}

impl Pen<'_> {
    fn pos(&self, x: f32, y: f32) -> Pos2 {
        self.origin + Vec2::new(x * self.unit, y * self.unit)
    }

    fn line(&self, from: (f32, f32), to: (f32, f32)) {
        self.painter.line_segment(
            [self.pos(from.0, from.1), self.pos(to.0, to.1)],
            self.stroke,
        );
    }

    fn poly(&self, points: &[(f32, f32)]) {
        let points: Vec<Pos2> = points.iter().map(|(x, y)| self.pos(*x, *y)).collect();
        self.painter.add(Shape::line(points, self.stroke));
    }

    fn circle(&self, x: f32, y: f32, radius: f32) {
        self.painter
            .circle_stroke(self.pos(x, y), radius * self.unit, self.stroke);
    }

    fn rounded_rect(&self, x: f32, y: f32, width: f32, height: f32) {
        let rect = Rect::from_min_size(
            self.pos(x, y),
            Vec2::new(width * self.unit, height * self.unit),
        );
        self.painter.rect_stroke(
            rect,
            egui::CornerRadius::same(2),
            self.stroke,
            egui::StrokeKind::Inside,
        );
    }

    /// Arco campionato: `from` e `to` in gradi, 0 = destra, senso orario.
    fn arc(&self, cx: f32, cy: f32, radius: f32, from: f32, to: f32) {
        const STEPS: usize = 28;
        let points: Vec<Pos2> = (0..=STEPS)
            .map(|index| {
                let t = index as f32 / STEPS as f32;
                let angle = (from + (to - from) * t).to_radians();
                self.pos(
                    cx + radius * angle.cos(),
                    cy + radius * angle.sin(),
                )
            })
            .collect();
        self.painter.add(Shape::line(points, self.stroke));
    }
}

/// Icona "info" piccola con tooltip: usata accanto alle etichette.
pub fn info(ui: &mut Ui, text: &str) {
    let color = tokens::color(tokens::color::TEXT_TERTIARY);
    icon(ui, Icon::Info, tokens::ICON_BADGE, color).on_hover_text(text);
}
