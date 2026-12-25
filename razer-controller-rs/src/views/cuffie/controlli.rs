//! Controlli che mancano nel design system: cursore con valore ignoto,
//! bande verticali e curva di risposta.

use crate::ui::theme::{self, Theme};
use crate::ui::tokens;
use crate::ui::widgets::foundation::{focus_ring, hairline};
use eframe::egui::{
    self, Align, Align2, CornerRadius, CursorIcon, Key, Layout, Pos2, Rect, Response, Sense, Shape,
    Stroke, StrokeKind, Ui, Vec2,
};

const ALTEZZA_BANDA: f32 = 180.0;
const ALTEZZA_CURVA: f32 = 220.0;

/// Intestazione di un controllo: nome a sinistra, stato a destra.
pub fn intestazione(ui: &mut Ui, nome: &str, stato: &str) {
    ui.horizontal(|ui| {
        let _ = crate::ui::widgets::text::label(ui, nome);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let _ = crate::ui::widgets::text::hint(ui, stato);
        });
    });
}

/// Spazio fisso per un campo del design system: il testo interno può sporgere
/// dal riquadro e, senza, sposterebbe i campi successivi della riga.
pub fn campo(ui: &mut Ui, larghezza: f32, aggiungi: impl FnOnce(&mut Ui)) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(larghezza, tokens::BUTTON_H), Sense::hover());
    let mut figlio = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    aggiungi(&mut figlio);
}

pub fn separatore(ui: &mut Ui) {
    ui.add_space(tokens::SPACE_2);
    hairline(ui);
    ui.add_space(tokens::SPACE_2);
}

fn passo_su(v: f32, min: f32, max: f32, passo: f32) -> f32 {
    if passo > 0.0 {
        (min + ((v - min) / passo).round() * passo).clamp(min, max)
    } else {
        v.clamp(min, max)
    }
}

/// Trascinamento, clic e frecce su un asse; ritorna il nuovo valore.
fn interazione(
    ui: &Ui,
    risposta: &Response,
    frazione: impl Fn(Pos2) -> f32,
    valore: Option<f32>,
    (min, max, passo): (f32, f32, f32),
) -> Option<f32> {
    let mut nuovo = None;
    if risposta.dragged() || risposta.clicked() {
        if let Some(p) = risposta.interact_pointer_pos() {
            let v = min + (max - min) * frazione(p).clamp(0.0, 1.0);
            nuovo = Some(passo_su(v, min, max, passo));
        }
    }
    if risposta.clicked() {
        risposta.request_focus();
    }
    if let (true, Some(v)) = (risposta.has_focus(), valore) {
        let delta = ui.input(|i| {
            if i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::ArrowUp) {
                passo
            } else if i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::ArrowDown) {
                -passo
            } else {
                0.0
            }
        });
        if delta != 0.0 {
            nuovo = Some(passo_su(v + delta, min, max, passo));
        }
    }
    nuovo.filter(|n| valore != Some(*n))
}

fn pomello(ui: &Ui, theme: &Theme, centro: Pos2, dimensione: Vec2) {
    ui.painter().rect_filled(
        Rect::from_center_size(centro, dimensione),
        CornerRadius::same(tokens::RADIUS_CONTROL as u8),
        theme.accent,
    );
}

/// Cursore orizzontale. Con `valore = None` mostra solo il binario: il valore
/// attuale non è noto e non va inventato.
pub fn cursore(
    ui: &mut Ui,
    nome: &str,
    valore: Option<f32>,
    min: f32,
    max: f32,
    passo: f32,
) -> Option<f32> {
    let theme = Theme::load(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), tokens::SLIDER_H),
        Sense::hover(),
    );
    let y = rect.top() + tokens::SPACE_2 + tokens::SLIDER_TRACK_H * 0.5;
    let margine = tokens::SLIDER_THUMB_W * 0.5;
    let (x0, x1) = (rect.left() + margine, rect.right() - margine);
    let area = Rect::from_min_max(rect.min, Pos2::new(rect.right(), y + tokens::SPACE_3));
    let risposta = ui
        .interact(area, ui.make_persistent_id(nome), Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::PointingHand);
    let nuovo = interazione(
        ui,
        &risposta,
        |p| (p.x - x0) / (x1 - x0),
        valore,
        (min, max, passo),
    );

    let binario = |da: f32, a: f32| {
        Rect::from_min_max(
            Pos2::new(da, y - tokens::SLIDER_TRACK_H * 0.5),
            Pos2::new(a, y + tokens::SLIDER_TRACK_H * 0.5),
        )
    };
    ui.painter()
        .rect_filled(binario(rect.left(), rect.right()), 2, theme.border_subtle);
    if let Some(v) = nuovo.or(valore) {
        let x = x0 + (x1 - x0) * ((v - min) / (max - min)).clamp(0.0, 1.0);
        ui.painter()
            .rect_filled(binario(rect.left(), x), 2, theme.accent);
        pomello(
            ui,
            &theme,
            Pos2::new(x, y),
            Vec2::new(tokens::SLIDER_THUMB_W, tokens::SLIDER_THUMB_H),
        );
    }
    if risposta.has_focus() {
        focus_ring(
            ui.painter(),
            rect,
            tokens::RADIUS_CONTROL as u8,
            theme.accent,
        );
    }
    let font = theme::font_mono(tokens::font::OVERLINE_SIZE);
    for (x, ancora, v) in [
        (rect.left(), Align2::LEFT_BOTTOM, min),
        (rect.right(), Align2::RIGHT_BOTTOM, max),
    ] {
        ui.painter().text(
            Pos2::new(x, rect.bottom()),
            ancora,
            format!("{v}"),
            font.clone(),
            theme.text_muted,
        );
    }
    nuovo
}

/// Barre verticali di un equalizzatore grafico. Ritorna `true` se cambiate.
pub fn bande_verticali(
    ui: &mut Ui,
    nome: &str,
    valori: &mut [f32],
    etichette: &[String],
    min: f32,
    max: f32,
    passo: f32,
) -> bool {
    let theme = Theme::load(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), ALTEZZA_BANDA),
        Sense::hover(),
    );
    let colonna = rect.width() / valori.len().max(1) as f32;
    let font = theme::font_mono(tokens::font::OVERLINE_SIZE);
    let (alto, basso) = (rect.top() + 28.0, rect.bottom() - 24.0);
    let y_di = |v: f32| basso - (basso - alto) * ((v - min) / (max - min)).clamp(0.0, 1.0);
    let zero = y_di(0.0);
    let decimali = if passo < 0.1 { 2 } else { 1 };
    let mut cambiato = false;
    for (i, valore) in valori.iter_mut().enumerate() {
        let x = rect.left() + colonna * (i as f32 + 0.5);
        let area = Rect::from_min_max(
            Pos2::new(x - colonna * 0.5, alto - tokens::SPACE_2),
            Pos2::new(x + colonna * 0.5, basso + tokens::SPACE_2),
        );
        let risposta = ui
            .interact(
                area,
                ui.make_persistent_id((nome, i)),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(CursorIcon::ResizeVertical);
        if let Some(v) = interazione(
            ui,
            &risposta,
            |p| (basso - p.y) / (basso - alto),
            Some(*valore),
            (min, max, passo),
        ) {
            *valore = v;
            cambiato = true;
        }
        if risposta.double_clicked() {
            *valore = 0.0_f32.clamp(min, max);
            cambiato = true;
        }
        let painter = ui.painter();
        painter.line_segment(
            [Pos2::new(x, alto), Pos2::new(x, basso)],
            Stroke::new(tokens::SLIDER_TRACK_H, theme.border_subtle),
        );
        let y = y_di(*valore);
        painter.line_segment(
            [Pos2::new(x, zero), Pos2::new(x, y)],
            Stroke::new(tokens::SLIDER_TRACK_H, theme.accent),
        );
        pomello(
            ui,
            &theme,
            Pos2::new(x, y),
            Vec2::new(tokens::SLIDER_THUMB_H, tokens::SLIDER_THUMB_W),
        );
        if risposta.has_focus() {
            focus_ring(
                ui.painter(),
                area,
                tokens::RADIUS_CONTROL as u8,
                theme.accent,
            );
        }
        ui.painter().text(
            Pos2::new(x, rect.top()),
            Align2::CENTER_TOP,
            format!("{:+.*}", decimali, *valore),
            font.clone(),
            theme.text_primary,
        );
        ui.painter().text(
            Pos2::new(x, rect.bottom()),
            Align2::CENTER_BOTTOM,
            etichette.get(i).map(String::as_str).unwrap_or(""),
            font.clone(),
            theme.text_secondary,
        );
    }
    cambiato
}

/// Frequenza in forma breve: `125`, `2k`.
pub fn hz(f: f64) -> String {
    if f >= 1000.0 {
        format!("{}k", (f / 100.0).round() / 10.0)
    } else {
        format!("{f:.0}")
    }
}

/// Frequenze (scala logaritmica) a cui si campiona la curva.
pub fn frequenze_curva() -> Vec<f64> {
    (0..=240)
        .map(|i| 20.0 * 1000f64.powf(f64::from(i) / 240.0))
        .collect()
}

/// Risposta in frequenza: asse logaritmico 20 Hz - 20 kHz, griglia in dB.
pub fn curva(ui: &mut Ui, frequenze: &[f64], db: &[f64]) {
    let theme = Theme::load(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), ALTEZZA_CURVA),
        Sense::hover(),
    );
    let area = Rect::from_min_max(
        Pos2::new(rect.left() + 44.0, rect.top() + tokens::SPACE_2),
        Pos2::new(rect.right() - tokens::SPACE_4, rect.bottom() - 20.0),
    );
    let picco = db.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
    let limite = ((picco.min(60.0) / 6.0).ceil() * 6.0).max(12.0);
    let x_di = |f: f64| area.left() + area.width() * ((f / 20.0).log10() / 3.0) as f32;
    let y_di = |v: f64| area.center().y - area.height() * 0.5 * (v / limite) as f32;
    let painter = ui.painter();
    let font = theme::font_mono(tokens::font::OVERLINE_SIZE);
    let sottile = Stroke::new(tokens::BORDER_W, theme.border_subtle);
    let passo = if limite > 24.0 { 12 } else { 6 };
    for gradino in (-(limite as i32)..=limite as i32).step_by(passo) {
        let y = y_di(f64::from(gradino));
        let tratto = if gradino == 0 {
            Stroke::new(tokens::BORDER_W, theme.border_active)
        } else {
            sottile
        };
        painter.hline(area.x_range(), y, tratto);
        painter.text(
            Pos2::new(area.left() - tokens::SPACE_2, y),
            Align2::RIGHT_CENTER,
            format!("{gradino:+} dB"),
            font.clone(),
            theme.text_muted,
        );
    }
    for f in [
        20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0, 20000.0,
    ] {
        painter.vline(x_di(f), area.y_range(), sottile);
        painter.text(
            Pos2::new(x_di(f), rect.bottom()),
            Align2::CENTER_BOTTOM,
            hz(f),
            font.clone(),
            theme.text_muted,
        );
    }
    painter.rect_stroke(area, 0, sottile, StrokeKind::Inside);
    let punti: Vec<Pos2> = frequenze
        .iter()
        .zip(db)
        .map(|(&f, &v)| Pos2::new(x_di(f), y_di(v.clamp(-limite, limite))))
        .collect();
    painter.add(Shape::line(
        punti,
        Stroke::new(tokens::FOCUS_W, theme.accent),
    ));
}
