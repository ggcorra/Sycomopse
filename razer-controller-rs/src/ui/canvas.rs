//! Vetrina del mouse: PNG trasparente, ombra morbida e hotspot percentuali.
//!
//! Le coordinate degli hotspot sono percentuali rispetto al rettangolo
//! dell'immagine. Modifica `HOTSPOT_CONFIG` per spostarli.

#![allow(dead_code)]

use crate::ui::theme::{self, Theme};
use crate::ui::tokens;
use std::sync::Arc;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Id, Rect, Sense, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Ui, Vec2,
};

/// Tasti rimappabili nell'ordine dei pin.
pub const BUTTONS: [(&str, &str); 5] = [
    ("button_left", "Pulsante sinistro"),
    ("button_right", "Pulsante destro"),
    ("button_middle", "Rotellina"),
    ("button_x1", "Laterale 1"),
    ("button_x2", "Laterale 2"),
];

/// Percentuali (x, y) rispetto all'immagine. Indice = numero del tasto - 1.
pub const HOTSPOT_CONFIG: [(f32, f32); 5] = [
    (0.27, 0.18), // 01 sinistro
    (0.73, 0.18), // 02 destro
    (0.50, 0.12), // 03 rotellina
    (0.08, 0.50), // 04 laterale 1
    (0.08, 0.62), // 05 laterale 2
];

const IMAGE_BYTES: &[u8] = include_bytes!("../../assets/images/mouse_rgba.bin");
const HOT_KEY: &str = "remap_hot_button";
const TEXTURE_KEY: &str = "mouse_texture";

#[derive(Clone, Copy)]
pub struct Annotation<'a> {
    pub hotspot: usize,
    pub label: &'a str,
    pub value: &'a str,
}

/// Foto del modello scaricata da OpenMouse e decodificata in RGBA.
pub struct MousePhoto {
    pub filename: String,
    pub width: usize,
    pub height: usize,
    pub rgba: Arc<Vec<u8>>,
    /// Rettangolo del soggetto (x0, y0, x1, y1) inclusivo, in pixel.
    pub crop: (usize, usize, usize, usize),
}

pub fn hovered_pin(ui: &Ui) -> Option<usize> {
    ui.ctx().data(|data| data.get_temp(Id::new(HOT_KEY)))
}

pub fn set_hovered_pin(ui: &Ui, value: Option<usize>) {
    ui.ctx()
        .data_mut(|data| data.insert_temp(Id::new(HOT_KEY), value));
}


/// Disegna la foto del mouse (o la sagoma di riserva) e gli hotspot.
/// Ritorna l'indice del tasto cliccato.
pub fn mouse_canvas(
    ui: &mut Ui,
    theme: &Theme,
    area: Rect,
    annotation: Option<Annotation<'_>>,
    photo: Option<&MousePhoto>,
) -> Option<usize> {
    let painter = ui.painter().with_clip_rect(area);
    let image = if let Some(photo) = photo {
        let (x0, y0, x1, y1) = photo.crop;
        let x1 = x1.min(photo.width.saturating_sub(1));
        let y1 = y1.min(photo.height.saturating_sub(1));
        let crop_w = (x1.saturating_sub(x0) + 1).max(1) as f32;
        let crop_h = (y1.saturating_sub(y0) + 1).max(1) as f32;
        let rect = fit_rect(area, crop_w, crop_h, 2.5);
        let uv = Rect::from_min_max(
            egui::pos2(
                x0 as f32 / photo.width.max(1) as f32,
                y0 as f32 / photo.height.max(1) as f32,
            ),
            egui::pos2(
                (x1 + 1).min(photo.width) as f32 / photo.width.max(1) as f32,
                (y1 + 1).min(photo.height) as f32 / photo.height.max(1) as f32,
            ),
        );
        let texture = photo_texture(ui.ctx(), photo);
        painter.image(texture.id(), rect, uv, Color32::WHITE);
        rect
    } else {
        let (width, height) = image_size();
        let rect = fit_rect(area, width as f32, height as f32, 1.0);
        let texture = mouse_texture(ui.ctx());
        painter.image(
            texture.id(),
            rect,
            Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        rect
    };

    let current_hot = hovered_pin(ui);
    if let Some(annotation) = annotation {
        if let Some(&(x, y)) = HOTSPOT_CONFIG.get(annotation.hotspot) {
            draw_annotation(
                &painter,
                theme,
                area,
                image.lerp_inside(Vec2::new(x, y)),
                annotation,
                current_hot == Some(annotation.hotspot),
            );
        }
    }

    let mut clicked = None;
    let mut any_hovered = false;
    for (index, &(x, y)) in HOTSPOT_CONFIG.iter().enumerate() {
        let center = image.lerp_inside(Vec2::new(x, y));
        let hit = ui.interact(
            Rect::from_center_size(center, Vec2::splat(tokens::HOTSPOT_SIZE + tokens::SPACE_2)),
            ui.id().with(("hotspot", index)),
            Sense::click(),
        );
        let hot = current_hot == Some(index) || hit.hovered();
        paint_hotspot(&painter, theme, center, index, hot);
        if hit.hovered() {
            any_hovered = true;
            set_hovered_pin(ui, Some(index));
        }
        if hit.clicked() {
            clicked = Some(index);
        }
        let _ = hit.on_hover_cursor(egui::CursorIcon::PointingHand);
    }

    if !any_hovered {
        if let Some(pointer) = ui.ctx().pointer_hover_pos() {
            if area.contains(pointer) {
                set_hovered_pin(ui, None);
            }
        }
    }

    clicked
}

fn paint_hotspot(
    painter: &egui::Painter,
    theme: &Theme,
    center: egui::Pos2,
    index: usize,
    hot: bool,
) {
    let rect = Rect::from_center_size(center, Vec2::splat(tokens::HOTSPOT_SIZE));
    let fill = if hot { theme.accent } else { theme.canvas };
    let border = theme.accent;
    painter.rect(
        rect,
        CornerRadius::same(tokens::RADIUS_SM as u8),
        fill,
        Stroke::new(tokens::BORDER_W, border),
        StrokeKind::Inside,
    );
    painter.text(
        center,
        Align2::CENTER_CENTER,
        format!("{:02}", index + 1),
        FontId::new(tokens::font::OVERLINE_SIZE, theme::family_semibold()),
        if hot {
            theme.text_on_accent
        } else {
            theme.text_primary
        },
    );
}

fn draw_annotation(
    painter: &egui::Painter,
    theme: &Theme,
    area: Rect,
    pin: egui::Pos2,
    annotation: Annotation<'_>,
    hot: bool,
) {
    let label_font = FontId::new(tokens::font::CAPTION_SIZE, theme::family_medium());
    let value_font = FontId::new(tokens::font::CAPTION_SIZE, theme::family_regular());
    let label_w = painter
        .layout_no_wrap(
            annotation.label.to_owned(),
            label_font.clone(),
            theme.text_primary,
        )
        .size()
        .x;
    let value_w = painter
        .layout_no_wrap(
            annotation.value.to_owned(),
            value_font.clone(),
            theme.text_secondary,
        )
        .size()
        .x;
    let text_w = label_w.max(value_w);

    let gap = tokens::HOTSPOT_SIZE * 0.5 + tokens::SPACE_3;
    let mut left = matches!(HOTSPOT_CONFIG.get(annotation.hotspot), Some((x, _)) if *x < 0.5);
    if !left && pin.x + gap + text_w > area.right() - tokens::SPACE_3 {
        left = true;
    }
    if left && pin.x - gap - text_w < area.left() + tokens::SPACE_3 {
        left = false;
    }

    let anchor = egui::pos2(if left { pin.x - gap } else { pin.x + gap }, pin.y);
    painter.line_segment(
        [pin, anchor],
        Stroke::new(
            tokens::BORDER_W,
            if hot {
                theme.accent
            } else {
                theme.border_active
            },
        ),
    );

    let align = if left {
        Align2::RIGHT_CENTER
    } else {
        Align2::LEFT_CENTER
    };
    painter.text(
        egui::pos2(anchor.x, pin.y - tokens::SPACE_2),
        align,
        annotation.label,
        label_font,
        theme.text_primary,
    );
    painter.text(
        egui::pos2(anchor.x, pin.y + tokens::SPACE_2),
        align,
        annotation.value,
        value_font,
        theme.text_secondary,
    );
}

/// Rettangolo dell'immagine centrato nella vetrina, con gli stessi margini
/// della sagoma di riserva.
fn fit_rect(area: Rect, width: f32, height: f32, max_scale: f32) -> Rect {
    let max_h = area.height() * tokens::IMAGE_MAX_RATIO;
    let max_w = area.width() * 0.55;
    let scale = (max_h / height.max(1.0))
        .min(max_w / width.max(1.0))
        .min(max_scale);
    Rect::from_center_size(
        egui::pos2(
            area.center().x,
            area.top() + area.height() * tokens::IMAGE_CENTER_Y,
        ),
        Vec2::new(width, height) * scale,
    )
}

fn photo_texture(ctx: &egui::Context, photo: &MousePhoto) -> TextureHandle {
    let id = Id::new("device_photo_texture");
    if let Some((name, texture)) = ctx.data(|data| data.get_temp::<(String, TextureHandle)>(id)) {
        if name == photo.filename {
            return texture;
        }
    }
    let image = egui::ColorImage::from_rgba_unmultiplied(
        [photo.width, photo.height],
        &photo.rgba,
    );
    let texture = ctx.load_texture(
        format!("device_photo_{}", photo.filename),
        image,
        TextureOptions::LINEAR,
    );
    ctx.data_mut(|data| {
        data.insert_temp(id, (photo.filename.clone(), texture.clone()));
    });
    texture
}

fn image_size() -> (usize, usize) {
    let width = u32::from_le_bytes(IMAGE_BYTES[0..4].try_into().unwrap_or([0; 4]));
    let height = u32::from_le_bytes(IMAGE_BYTES[4..8].try_into().unwrap_or([0; 4]));
    (width as usize, height as usize)
}

fn mouse_texture(ctx: &egui::Context) -> TextureHandle {
    let id = Id::new(TEXTURE_KEY);
    if let Some(texture) = ctx.data(|data| data.get_temp::<TextureHandle>(id)) {
        return texture;
    }
    let (width, height) = image_size();
    let image = egui::ColorImage::from_rgba_unmultiplied(
        [width, height],
        &IMAGE_BYTES[8..width * height * 4 + 8],
    );
    let texture = ctx.load_texture("mouse_png", image, TextureOptions::LINEAR);
    ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
    texture
}
