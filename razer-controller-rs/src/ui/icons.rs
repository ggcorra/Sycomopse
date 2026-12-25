//! Set unico di icone disegnate a mano: griglia 24, tratto 2, estremità tonde.
//!
//! Non c'è una crate di icone: i tracciati sono disegnati con le primitive di
//! egui. Un solo set, nessun font di icone.

use crate::ui::tokens;
use eframe::egui::{self, Color32, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Pointer,
    Crosshair,
    Terminal,
    Pulse,
    Settings,
    BatteryLow,
    BatteryMedium,
    BatteryFull,
    BatteryCharging,
    RotateCcw,
    Info,
    X,
    ChevronDown,
    ChevronUp,
    Check,
    Pencil,
    Mouse,
    Magnet,
    Keyboard,
    Headphones,
    Lightbulb,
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
        color,
        width: tokens::ICON_STROKE,
    };

    match icon {
        Icon::Pointer => {
            pen.closed(&[(7.6, 7.1), (21.5, 11.9), (15.6, 13.8), (12.5, 20.9)]);
            for (from, to) in [
                ((7.4, 3.2), (7.4, 2.0)),
                ((4.78, 4.28), (3.94, 3.44)),
                ((10.02, 4.28), (10.86, 3.44)),
                ((3.7, 6.9), (2.5, 6.9)),
                ((4.78, 9.52), (3.94, 10.36)),
            ] {
                pen.line(from, to);
            }
        }
        Icon::Headphones => {
            pen.arc(12.0, 12.6, 8.4, 180.0, 360.0);
            pen.rrect(3.6, 12.6, 4.2, 7.0, 1.6);
            pen.rrect(16.2, 12.6, 4.2, 7.0, 1.6);
        }
        Icon::Lightbulb => {
            pen.arc(12.0, 9.6, 6.4, 130.0, 410.0);
            pen.line((7.9, 14.5), (9.4, 17.2));
            pen.line((16.1, 14.5), (14.6, 17.2));
            pen.line((9.4, 17.2), (14.6, 17.2));
            pen.line((9.9, 20.2), (14.1, 20.2));
        }
        Icon::Crosshair => {
            pen.circle(12.0, 12.0, 7.75);
            pen.line((12.0, 1.5), (12.0, 7.25));
            pen.line((12.0, 16.75), (12.0, 22.5));
            pen.line((1.5, 12.0), (7.25, 12.0));
            pen.line((16.75, 12.0), (22.5, 12.0));
        }
        Icon::Terminal => {
            pen.rrect(3.2, 5.2, 17.6, 13.6, 3.4);
            pen.poly(&[(7.0, 8.6), (10.4, 11.8), (7.0, 15.0)]);
            pen.line((12.4, 15.0), (16.5, 15.0));
        }
        Icon::Pulse => {
            let mut pts: Vec<(f32, f32)> = vec![(1.2, 15.2), (1.2, 8.4)];
            arc_into(&mut pts, 3.0, 8.4, 1.8, 180.0, 360.0, 8);
            pts.push((4.8, 15.9));
            arc_into(&mut pts, 6.65, 15.9, 1.85, 180.0, 0.0, 8);
            pts.push((8.5, 3.65));
            arc_into(&mut pts, 10.4, 3.65, 1.9, 180.0, 360.0, 8);
            pts.push((12.3, 20.35));
            arc_into(&mut pts, 14.2, 20.35, 1.9, 180.0, 0.0, 8);
            pts.push((16.1, 8.4));
            arc_into(&mut pts, 18.0, 8.4, 1.9, 180.0, 360.0, 8);
            pts.push((19.9, 15.9));
            arc_into(&mut pts, 21.35, 15.9, 1.45, 180.0, 0.0, 6);
            pts.push((22.8, 8.6));
            pen.poly(&pts);
        }
        Icon::Settings => {
            pen.fill(&[(10.65, 3.7), (13.35, 3.7), (13.35, 9.0), (10.65, 9.0)]);
            pen.fill(&[(11.26, 7.85), (6.26, 11.75), (7.74, 13.65), (12.74, 9.75)]);
            pen.fill(&[(12.74, 7.85), (11.26, 9.75), (16.26, 13.65), (17.74, 11.75)]);
            pen.fill(&[(10.7, 8.3), (13.3, 8.3), (13.3, 15.7), (10.7, 15.7)]);
            pen.fill(&[(8.9, 15.5), (15.1, 15.5), (12.0, 20.3)]);
            pen.fill(&[(5.53, 10.74), (8.47, 14.66), (3.8, 15.1)]);
            pen.fill(&[(18.47, 10.74), (20.2, 15.1), (15.53, 14.66)]);
        }
        Icon::BatteryLow | Icon::BatteryMedium | Icon::BatteryFull => {
            pen.closed(&battery_outline(false));
            let bars = match icon {
                Icon::BatteryLow => 1,
                Icon::BatteryMedium => 2,
                _ => 3,
            };
            for index in 0..bars {
                let y = 18.6 - index as f32 * 2.9;
                pen.fill(&rrect_points(8.2, y, 7.6, 2.0, 0.6));
            }
        }
        Icon::BatteryCharging => {
            pen.poly(&battery_outline(true));
            pen.fill(&[
                (13.6, 8.6),
                (8.9, 13.0),
                (11.8, 13.0),
                (10.4, 18.0),
                (15.4, 12.7),
                (12.4, 12.7),
            ]);
        }
        Icon::RotateCcw => {
            let pen = pen.ink(2.2);
            pen.arc(12.0, 12.0, 9.2, 27.0, 340.0);
            pen.poly(&[(20.65, 4.4), (20.65, 8.85), (15.9, 8.85)]);
        }
        Icon::Info => {
            let pen = pen.ink(2.2);
            pen.circle(12.0, 12.0, 10.4);
            pen.line((12.0, 10.9), (12.0, 17.6));
            pen.disc(12.0, 6.8, 1.75);
        }
        Icon::X => {
            pen.line((6.0, 6.0), (18.0, 18.0));
            pen.line((18.0, 6.0), (6.0, 18.0));
        }
        Icon::ChevronDown => {
            pen.line((12.0, 2.0), (12.0, 21.6));
            pen.poly(&[(6.2, 15.9), (12.0, 21.6), (17.8, 15.9)]);
        }
        Icon::ChevronUp => {
            pen.line((12.0, 22.0), (12.0, 2.4));
            pen.poly(&[(6.2, 8.1), (12.0, 2.4), (17.8, 8.1)]);
        }
        Icon::Check => {
            let pen = pen.ink(2.4);
            pen.poly(&[(2.6, 11.8), (9.2, 18.4), (21.9, 4.7)]);
        }
        Icon::Pencil => {
            pen.closed(&[(16.0, 3.0), (21.0, 8.0), (8.0, 21.0), (3.0, 21.0), (3.0, 16.0)]);
            pen.line((14.0, 5.0), (19.0, 10.0));
        }
        Icon::Mouse => {
            pen.rrect(5.5, 2.0, 13.0, 20.0, 6.5);
            pen.line((5.5, 11.0), (18.5, 11.0));
            pen.segment((12.0, 2.0), (12.0, 4.15));
            pen.segment((12.0, 8.85), (12.0, 11.0));
            pen.ink(0.8).rrect(11.05, 4.15, 1.9, 4.7, 0.95);
        }
        Icon::Magnet => {
            let cos = std::f32::consts::FRAC_1_SQRT_2;
            let at = |x: f32, y: f32| -> (f32, f32) {
                (16.3 + (x - y) * cos, 8.6 + (x + y) * cos)
            };
            let mut local: Vec<(f32, f32)> = vec![(-7.3, 0.0)];
            arc_into(&mut local, 0.0, 0.0, 7.3, 180.0, 360.0, 14);
            local.push((7.3, 5.3));
            local.push((3.4, 5.3));
            local.push((3.4, 0.0));
            arc_into(&mut local, 0.0, 0.0, 3.4, 360.0, 180.0, 14);
            local.push((-3.4, 5.3));
            local.push((-7.3, 5.3));
            let band: Vec<(f32, f32)> = local.iter().map(|&(x, y)| at(x, y)).collect();
            pen.fill(&band);
            pen.fill(&[at(-7.3, 6.3), at(-3.4, 6.3), at(-3.4, 7.9), at(-7.3, 7.9)]);
            pen.fill(&[at(3.4, 6.3), at(7.3, 6.3), at(7.3, 7.9), at(3.4, 7.9)]);
            pen.line((2.3, 14.7), (4.2, 14.7));
            pen.line((4.8, 16.6), (2.9, 18.7));
            pen.line((8.1, 16.8), (8.1, 19.6));
        }
        Icon::Keyboard => {
            pen.rrect(2.2, 6.4, 19.6, 11.2, 2.2);
            for x in [5.2, 8.2, 11.2, 14.2, 17.2] {
                pen.line((x, 9.6), (x + 0.9, 9.6));
            }
            for x in [5.2, 8.2, 11.2, 14.2, 17.2] {
                pen.line((x, 12.0), (x + 0.9, 12.0));
            }
            pen.line((8.4, 14.4), (15.0, 14.4));
        }
    }
}

/// Contorno della batteria verticale: corpo con terminale in alto.
/// Con `open` il lato destro resta aperto in basso, come nell'icona di ricarica.
fn battery_outline(open: bool) -> Vec<(f32, f32)> {
    let mut pts: Vec<(f32, f32)> = Vec::new();
    if open {
        pts.push((18.0, 15.2));
    }
    pts.push((18.0, 5.4));
    arc_into(&mut pts, 15.4, 5.4, 2.6, 0.0, -90.0, 6);
    pts.push((14.0, 2.8));
    pts.push((14.0, 2.4));
    arc_into(&mut pts, 13.1, 2.4, 0.9, 0.0, -90.0, 4);
    pts.push((10.9, 1.5));
    arc_into(&mut pts, 10.9, 2.4, 0.9, -90.0, -180.0, 4);
    pts.push((10.0, 2.8));
    pts.push((8.5, 2.8));
    arc_into(&mut pts, 8.5, 5.4, 2.6, -90.0, -180.0, 6);
    pts.push((5.9, 19.6));
    arc_into(&mut pts, 8.5, 19.6, 2.6, 180.0, 90.0, 6);
    pts.push((15.4, 22.2));
    arc_into(&mut pts, 15.4, 19.6, 2.6, 90.0, 0.0, 6);
    pts
}

/// Punti di un rettangolo con angoli tondi, in senso orario.
fn rrect_points(x: f32, y: f32, width: f32, height: f32, radius: f32) -> Vec<(f32, f32)> {
    let r = radius.min(width * 0.5).min(height * 0.5);
    let mut pts = vec![(x + r, y), (x + width - r, y)];
    arc_into(&mut pts, x + width - r, y + r, r, -90.0, 0.0, 6);
    pts.push((x + width, y + height - r));
    arc_into(&mut pts, x + width - r, y + height - r, r, 0.0, 90.0, 6);
    pts.push((x + r, y + height));
    arc_into(&mut pts, x + r, y + height - r, r, 90.0, 180.0, 6);
    pts.push((x, y + r));
    arc_into(&mut pts, x + r, y + r, r, 180.0, 270.0, 6);
    pts.pop();
    pts
}

/// Aggiunge i punti di un arco (gradi, 0 = destra, senso orario) saltando il primo.
fn arc_into(
    points: &mut Vec<(f32, f32)>,
    cx: f32,
    cy: f32,
    radius: f32,
    from: f32,
    to: f32,
    steps: usize,
) {
    for index in 1..=steps {
        let t = index as f32 / steps as f32;
        let angle = (from + (to - from) * t).to_radians();
        points.push((cx + radius * angle.cos(), cy + radius * angle.sin()));
    }
}

struct Pen<'a> {
    painter: &'a egui::Painter,
    origin: Pos2,
    unit: f32,
    color: Color32,
    width: f32,
}

impl<'a> Pen<'a> {
    /// Stessa penna con uno spessore diverso, in unità della griglia 24.
    fn ink(&self, width: f32) -> Pen<'a> {
        Pen {
            painter: self.painter,
            origin: self.origin,
            unit: self.unit,
            color: self.color,
            width,
        }
    }

    fn pos(&self, x: f32, y: f32) -> Pos2 {
        self.origin + Vec2::new(x * self.unit, y * self.unit)
    }

    fn stroke(&self) -> Stroke {
        Stroke::new(self.width * self.unit, self.color)
    }

    fn dot(&self, x: f32, y: f32, radius: f32) {
        self.painter
            .circle_filled(self.pos(x, y), radius * self.unit, self.color);
    }

    /// Tratto senza estremità tonde.
    fn segment(&self, from: (f32, f32), to: (f32, f32)) {
        self.painter.line_segment(
            [self.pos(from.0, from.1), self.pos(to.0, to.1)],
            self.stroke(),
        );
    }

    /// Tratto con estremità tonde.
    fn line(&self, from: (f32, f32), to: (f32, f32)) {
        self.segment(from, to);
        let radius = self.width * 0.5;
        self.dot(from.0, from.1, radius);
        self.dot(to.0, to.1, radius);
    }

    /// Spezzata aperta con giunti e estremità tonde.
    fn poly(&self, points: &[(f32, f32)]) {
        for pair in points.windows(2) {
            self.segment(pair[0], pair[1]);
        }
        let radius = self.width * 0.5;
        for &(x, y) in points {
            self.dot(x, y, radius);
        }
    }

    /// Poligono a contorno con giunti tonde.
    fn closed(&self, points: &[(f32, f32)]) {
        let count = points.len();
        for index in 0..count {
            self.segment(points[index], points[(index + 1) % count]);
        }
        let radius = self.width * 0.5;
        for &(x, y) in points {
            self.dot(x, y, radius);
        }
    }

    /// Riempie un poligono semplice (anche concavo) con triangolazione a orecchie.
    fn fill(&self, points: &[(f32, f32)]) {
        if points.len() < 3 {
            return;
        }
        let mut poly: Vec<(f32, f32)> = points.to_vec();
        let area: f32 = (0..poly.len())
            .map(|index| {
                let a = poly[index];
                let b = poly[(index + 1) % poly.len()];
                a.0 * b.1 - b.0 * a.1
            })
            .sum();
        if area < 0.0 {
            poly.reverse();
        }

        let mut triangles: Vec<[(f32, f32); 3]> = Vec::new();
        let mut guard = 0;
        while poly.len() > 3 && guard < 4096 {
            guard += 1;
            let count = poly.len();
            let mut ear = None;
            for index in 0..count {
                let prev = poly[(index + count - 1) % count];
                let curr = poly[index];
                let next = poly[(index + 1) % count];
                let turn = (curr.0 - prev.0) * (next.1 - curr.1)
                    - (curr.1 - prev.1) * (next.0 - curr.0);
                if turn <= 1e-6 {
                    continue;
                }
                let mut blocked = false;
                for (other, &point) in poly.iter().enumerate() {
                    if other == index
                        || other == (index + count - 1) % count
                        || other == (index + 1) % count
                    {
                        continue;
                    }
                    if strictly_inside(point, prev, curr, next) {
                        blocked = true;
                        break;
                    }
                }
                if !blocked {
                    ear = Some((prev, curr, next, index));
                    break;
                }
            }
            let Some((prev, curr, next, index)) = ear else {
                break;
            };
            triangles.push([prev, curr, next]);
            poly.remove(index);
        }
        if poly.len() == 3 {
            triangles.push([poly[0], poly[1], poly[2]]);
        }

        let mut mesh = egui::Mesh::default();
        for triangle in triangles {
            let base = mesh.vertices.len() as u32;
            for point in triangle {
                mesh.colored_vertex(self.pos(point.0, point.1), self.color);
            }
            mesh.add_triangle(base, base + 1, base + 2);
        }
        if !mesh.vertices.is_empty() {
            self.painter.add(egui::Shape::mesh(mesh));
        }
    }

    fn disc(&self, x: f32, y: f32, radius: f32) {
        self.dot(x, y, radius);
    }

    fn circle(&self, x: f32, y: f32, radius: f32) {
        self.painter
            .circle_stroke(self.pos(x, y), radius * self.unit, self.stroke());
    }

    fn rrect(&self, x: f32, y: f32, width: f32, height: f32, radius: f32) {
        self.closed(&rrect_points(x, y, width, height, radius));
    }

    /// Arco campionato: `from` e `to` in gradi, 0 = destra, senso orario.
    fn arc(&self, cx: f32, cy: f32, radius: f32, from: f32, to: f32) {
        let steps = (((to - from).abs() / 10.0).ceil() as usize).max(4);
        let start = from.to_radians();
        let mut pts = vec![(cx + radius * start.cos(), cy + radius * start.sin())];
        arc_into(&mut pts, cx, cy, radius, from, to, steps);
        self.poly(&pts);
    }
}

fn cross(a: (f32, f32), b: (f32, f32), p: (f32, f32)) -> f32 {
    (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)
}

fn strictly_inside(p: (f32, f32), a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
    cross(a, b, p) > 1e-5 && cross(b, c, p) > 1e-5 && cross(c, a, p) > 1e-5
}
