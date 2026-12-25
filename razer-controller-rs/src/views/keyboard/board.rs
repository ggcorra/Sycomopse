//! Disegno della tastiera dal layout del driver: un solo widget per click,
//! trascinamento e suggerimenti.

use crate::keyboard::{KbLayout, KbPhysicalKey};
use crate::ui::theme::{self, Theme};
use eframe::egui::{
    self, text::LayoutJob, Align, Color32, CornerRadius, FontId, Rect, Sense, Stroke, StrokeKind,
    TextFormat, Ui, Vec2,
};

/// Colore delle modifiche non ancora applicate.
pub const DRAFT: Color32 = Color32::from_rgb(255, 176, 32);

/// Lato massimo e minimo di un tasto da 1u.
const UNIT: (f32, f32) = (28.0, 56.0);

/// Come mostrare un tasto.
#[derive(Default)]
pub struct Face {
    pub label: String,
    /// Legenda piccola sopra l'etichetta.
    pub corner: String,
    pub fill: Option<Color32>,
    pub selected: bool,
    /// Modificato ma non applicato.
    pub draft: bool,
    /// Non modificabile.
    pub dim: bool,
    pub bright: bool,
    pub tip: String,
}

#[derive(Default)]
pub struct Hit {
    /// Tasto cliccato (indice nel layout).
    pub clicked: Option<usize>,
    /// Tasto sotto il puntatore a pulsante premuto, per dipingere.
    pub pressed: Option<usize>,
}

pub fn show(
    ui: &mut Ui,
    theme: &Theme,
    layout: &KbLayout,
    face: impl Fn(&KbPhysicalKey) -> Face,
) -> Hit {
    let size = Vec2::new(layout.width.max(1.0), layout.height.max(1.0));
    let unit = (ui.available_width() / size.x).clamp(UNIT.0, UNIT.1);
    egui::ScrollArea::horizontal()
        .id_salt("kb_board")
        .show(ui, |ui| {
            let width = ui.available_width().max(size.x * unit);
            let (area, response) = ui.allocate_exact_size(
                Vec2::new(width, size.y * unit),
                Sense::click_and_drag(),
            );
            let origin = area.min + Vec2::new((width - size.x * unit) * 0.5, 0.0);
            let pointer = response.hover_pos();
            let mut hovered = None;
            let mut hit = Hit::default();
            for (index, key) in layout.keys.iter().enumerate() {
                let rect = Rect::from_min_size(
                    origin + Vec2::new(key.x, key.y) * unit,
                    Vec2::new(key.w, key.h) * unit,
                )
                .shrink(1.5);
                let over = pointer.is_some_and(|p| rect.contains(p));
                let face = face(key);
                paint(ui, theme, rect, unit, over, &face);
                if over {
                    hovered = Some(face.tip);
                    if response.clicked() {
                        hit.clicked = Some(index);
                    }
                    if response.is_pointer_button_down_on() {
                        hit.pressed = Some(index);
                    }
                }
            }
            if let Some(tip) = hovered.filter(|t| !t.is_empty()) {
                response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text_at_pointer(tip);
            }
            hit
        })
        .inner
}

fn paint(ui: &Ui, theme: &Theme, rect: Rect, unit: f32, hovered: bool, face: &Face) {
    let painter = ui.painter();
    let radius = CornerRadius::same(3);
    let fill = face.fill.unwrap_or(if face.selected {
        theme.elevated
    } else if hovered {
        theme.surface
    } else {
        theme.panel
    });
    painter.rect_filled(rect, radius, fill);
    let stroke = if face.selected {
        Stroke::new(2.5_f32, theme.accent)
    } else if face.draft {
        Stroke::new(1.5_f32, DRAFT)
    } else if face.dim {
        Stroke::new(1.0_f32, theme.border_subtle)
    } else {
        Stroke::new(1.0_f32, theme.border_active)
    };
    painter.rect_stroke(rect, radius, stroke, StrokeKind::Inside);
    // Su un colore chiaro (luci per tasto) il testo diventa nero.
    let light = face.fill.is_some_and(|c| {
        u32::from(c.r()) * 3 + u32::from(c.g()) * 6 + u32::from(c.b()) > 1400
    });
    let color = if light {
        Color32::BLACK
    } else if face.dim {
        theme.text_muted
    } else if face.bright || face.selected {
        theme.text_primary
    } else {
        theme.text_secondary
    };
    let small = (unit * 0.2).clamp(8.0, 10.5);
    let font = (unit * 0.25).clamp(9.0, 12.5);
    let mut body = rect.shrink2(Vec2::new(2.0, 1.0));
    if !face.corner.is_empty() {
        let galley = text(ui, &face.corner, small, theme.text_muted, body.width(), 1);
        let height = galley.size().y;
        painter.galley(egui::pos2(body.center().x, body.top() + 1.0), galley, color);
        body.min.y += height;
    }
    let rows = if body.height() >= font * 2.4 { 2 } else { 1 };
    let galley = text(ui, &face.label, font, color, body.width(), rows);
    let top = body.center().y - galley.size().y * 0.5;
    painter.galley(egui::pos2(body.center().x, top), galley, color);
    if face.draft {
        painter.circle_filled(rect.right_top() + Vec2::new(-4.0, 4.0), 3.0, DRAFT);
    }
}

fn text(
    ui: &Ui,
    content: &str,
    size: f32,
    color: Color32,
    width: f32,
    rows: usize,
) -> std::sync::Arc<egui::Galley> {
    let layout = |size: f32| {
        let format = TextFormat::simple(FontId::new(size, theme::family_medium()), color);
        let mut job = LayoutJob::single_section(content.to_owned(), format);
        job.halign = Align::Center;
        job.wrap.max_width = width;
        job.wrap.max_rows = rows;
        job.wrap.break_anywhere = rows == 1;
        ui.painter().layout_job(job)
    };
    let galley = layout(size);
    // Prima di tagliare si prova a rimpicciolire.
    if galley.elided && size > 8.0 {
        layout((size - 2.0).max(8.0))
    } else {
        galley
    }
}
