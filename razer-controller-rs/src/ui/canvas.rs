//! Vetrina del mouse: PNG trasparente e hotspot percentuali.
//!
//! Le coordinate degli hotspot vivono in [`crate::ui::layouts`]: ogni mouse
//! ha i suoi tasti e le sue posizioni, misurate sul rettangolo dell'immagine
//! ritagliata (o sulla sagoma di riserva).

use crate::ui::layouts::MouseLayout;
use crate::ui::theme::{self, Theme};
use crate::ui::tokens;
use std::sync::Arc;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Id, Rect, Sense, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Ui, Vec2,
};

const IMAGE_BYTES: &[u8] = include_bytes!("../../assets/images/mouse_rgba.bin");
const HOT_KEY: &str = "remap_hot_button";
const TEXTURE_KEY: &str = "mouse_texture";

#[derive(Clone, Copy)]
pub struct Annotation<'a> {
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

/// Disegna la foto del mouse (o la sagoma di riserva) e gli hotspot del suo
/// layout. Ritorna l'indice del tasto cliccato.
pub fn mouse_canvas(
    ui: &mut Ui,
    theme: &Theme,
    area: Rect,
    layout: &MouseLayout,
    annotation: Option<Annotation<'_>>,
    photo: Option<&MousePhoto>,
) -> Option<usize> {
    let painter = ui.painter().with_clip_rect(area);
    let image = if let Some(photo) = photo {
        let (x0, y0, x1, y1) = photo.crop;
        let x0 = x0.min(photo.width.saturating_sub(1));
        let y0 = y0.min(photo.height.saturating_sub(1));
        let x1 = x1.min(photo.width.saturating_sub(1)).max(x0);
        let y1 = y1.min(photo.height.saturating_sub(1)).max(y0);
        let crop_w = (x1 - x0 + 1).max(1) as f32;
        let crop_h = (y1 - y0 + 1).max(1) as f32;
        let rect = fit_rect(area, crop_w, crop_h, 2.5);
        let texture = photo_texture(ui.ctx(), photo);
        let full = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        painter.image(texture.id(), rect, full, Color32::WHITE);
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

    // Tasti fisici che l'app non rimappa: quadratini grigi senza numero.
    // I tasti sotto il mouse non hanno un punto nella foto: restano in elenco.
    for button in layout.fixed {
        let Some((x, y)) = button.pos else {
            continue;
        };
        let center = image.lerp_inside(Vec2::new(x, y));
        paint_fixed(&painter, theme, center);
    }

    let current_hot = hovered_pin(ui);
    if let Some(annotation) = annotation {
        let pin = image.lerp_inside(Vec2::new(layout.info.0, layout.info.1));
        draw_annotation(&painter, theme, area, image, pin, annotation, current_hot);
    }

    let mut clicked = None;
    let mut any_hovered = false;
    for (index, button) in layout.buttons.iter().enumerate() {
        let center = image.lerp_inside(Vec2::new(button.x, button.y));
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
        CornerRadius::same(tokens::RADIUS_CONTROL as u8),
        fill,
        Stroke::new(tokens::BORDER_W, border),
        StrokeKind::Inside,
    );
    painter.text(
        center,
        Align2::CENTER_CENTER,
        format!("{:02}", index + 1),
        theme::font_numeric(tokens::font::OVERLINE_SIZE),
        if hot {
            theme.text_on_accent
        } else {
            theme.text_primary
        },
    );
}

/// Tasto fisico non rimappabile: quadratino cavo, senza numero.
fn paint_fixed(painter: &egui::Painter, theme: &Theme, center: egui::Pos2) {
    let rect = Rect::from_center_size(center, Vec2::splat(tokens::FIXED_HOTSPOT_SIZE));
    painter.rect(
        rect,
        CornerRadius::same(tokens::RADIUS_CONTROL as u8),
        theme.canvas,
        Stroke::new(tokens::BORDER_W, theme.text_muted),
        StrokeKind::Inside,
    );
}

/// Etichetta della lettura: segno sul corpo del mouse e testo fuori dalla
/// sagoma, così non copre la foto né gli hotspot.
fn draw_annotation(
    painter: &egui::Painter,
    theme: &Theme,
    area: Rect,
    image: Rect,
    pin: egui::Pos2,
    annotation: Annotation<'_>,
    hovered: Option<usize>,
) {
    let label_font = FontId::new(tokens::font::CAPTION_SIZE, theme::family_medium());
    let value_font = theme::font_numeric(tokens::font::CAPTION_SIZE);
    let label_galley = painter.layout_no_wrap(
        annotation.label.to_owned(),
        label_font.clone(),
        theme.text_secondary,
    );
    let value_galley = painter.layout_no_wrap(
        annotation.value.to_owned(),
        value_font.clone(),
        theme.text_primary,
    );
    let text_w = label_galley.size().x.max(value_galley.size().x);

    // Testo a destra del mouse se c'è spazio, altrimenti a sinistra.
    let right_anchor = image.right() + tokens::SPACE_4;
    let mut left = right_anchor + text_w > area.right() - tokens::SPACE_3;
    let left_anchor = image.left() - tokens::SPACE_4;
    if left && left_anchor - text_w < area.left() + tokens::SPACE_3 {
        left = false;
    }

    let anchor_x = if left { left_anchor } else { right_anchor };
    let line_end = egui::pos2(
        if left {
            image.left() - tokens::SPACE_2
        } else {
            image.right() + tokens::SPACE_2
        },
        pin.y,
    );
    let hot = hovered.is_some();
    painter.line_segment(
        [pin, line_end],
        Stroke::new(
            tokens::BORDER_W,
            if hot {
                theme.text_secondary
            } else {
                theme.border_active
            },
        ),
    );
    let dot = Rect::from_center_size(pin, Vec2::splat(tokens::ANNOTATION_DOT));
    painter.rect_filled(
        dot,
        CornerRadius::ZERO,
        if hot {
            theme.accent
        } else {
            theme.text_secondary
        },
    );

    let align = if left {
        Align2::RIGHT_CENTER
    } else {
        Align2::LEFT_CENTER
    };
    painter.text(
        egui::pos2(anchor_x, pin.y - tokens::SPACE_2),
        align,
        annotation.label,
        label_font,
        theme.text_secondary,
    );
    painter.text(
        egui::pos2(anchor_x, pin.y + tokens::SPACE_2),
        align,
        annotation.value,
        value_font,
        theme.text_primary,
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
    let (width, height, rgba) = enhanced_photo(photo);
    let image = egui::ColorImage::from_rgba_unmultiplied([width, height], &rgba);
    // Mipmap: le foto grandi restano nitide quando il pannello le rimpicciolisce.
    let options = TextureOptions {
        magnification: egui::TextureFilter::Linear,
        minification: egui::TextureFilter::Linear,
        wrap_mode: egui::TextureWrapMode::ClampToEdge,
        mipmap_mode: Some(egui::TextureFilter::Linear),
    };
    let texture = ctx.load_texture(
        format!("device_photo_{}", photo.filename),
        image,
        options,
    );
    ctx.data_mut(|data| {
        data.insert_temp(id, (photo.filename.clone(), texture.clone()));
    });
    texture
}

/// Ritaglia il soggetto, lo porta a una risoluzione nitida (Lanczos3) e lo
/// affina con una leggera maschera di contrasto. I bordi trasparenti restano
/// puliti perché il ridimensionamento lavora su colori premoltiplicati.
pub(crate) fn enhanced_photo(photo: &MousePhoto) -> (usize, usize, Vec<u8>) {
    let (x0, y0, x1, y1) = photo.crop;
    let x0 = x0.min(photo.width.saturating_sub(1));
    let y0 = y0.min(photo.height.saturating_sub(1));
    let x1 = x1.min(photo.width.saturating_sub(1)).max(x0);
    let y1 = y1.min(photo.height.saturating_sub(1)).max(y0);
    let cw = x1 - x0 + 1;
    let ch = y1 - y0 + 1;
    let mut cropped = Vec::with_capacity(cw * ch * 4);
    for y in y0..=y1 {
        let start = (y * photo.width + x0) * 4;
        let end = (y * photo.width + x1 + 1) * 4;
        if end <= photo.rgba.len() {
            cropped.extend_from_slice(&photo.rgba[start..end]);
        } else {
            cropped.resize(cropped.len() + cw * 4, 0);
        }
    }
    let Some(cropped) = image::RgbaImage::from_raw(cw as u32, ch as u32, cropped) else {
        return (photo.width, photo.height, (*photo.rgba).clone());
    };

    let mut premul = image::RgbaImage::new(cw as u32, ch as u32);
    for (x, y, pixel) in cropped.enumerate_pixels() {
        let a = pixel[3] as u32;
        let apply = |c: u8| ((c as u32 * a + 127) / 255) as u8;
        premul.put_pixel(
            x,
            y,
            image::Rgba([
                apply(pixel[0]),
                apply(pixel[1]),
                apply(pixel[2]),
                pixel[3],
            ]),
        );
    }

    let target_h = if ch < 1200 {
        ((ch as f32 * 4.0).min(1200.0)).round() as usize
    } else if ch > 1600 {
        1600
    } else {
        ch
    };
    let resized = if target_h != ch {
        let target_w = ((cw as f32 * target_h as f32 / ch as f32).round() as usize).max(1);
        image::imageops::resize(
            &premul,
            target_w as u32,
            target_h as u32,
            image::imageops::FilterType::Lanczos3,
        )
    } else {
        premul
    };
    let sharp = image::imageops::unsharpen(&resized, 1.1, 2);
    let (w, h) = (sharp.width() as usize, sharp.height() as usize);
    let mut rgba = sharp.into_raw();
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let Some(div) = std::num::NonZeroU32::new(pixel[3] as u32) else {
            pixel[0] = 0;
            pixel[1] = 0;
            pixel[2] = 0;
            continue;
        };
        let a = div.get();
        for c in &mut pixel[..3] {
            *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
        }
    }
    (w, h, rgba)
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
