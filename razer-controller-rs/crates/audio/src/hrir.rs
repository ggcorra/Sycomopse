//! HRIR sintetiche per il 7.1, calcolate da un modello a testa sferica
//! (ritardo di Woodworth, ombra della testa di Brown-Duda, eco del padiglione,
//! prime riflessioni di una stanza). Nessun dato di terzi.

use crate::modello::Surround;
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, PI};

/// Canali del 7.1, nell'ordine della scheda virtuale.
pub const CANALI: [&str; 8] = ["FL", "FR", "FC", "LFE", "RL", "RR", "SL", "SR"];
/// Frequenze di campionamento per cui si generano i file.
pub const FREQUENZE_CAMPIONAMENTO: [u32; 2] = [44100, 48000];
/// Lunghezza di ogni risposta, in campioni (circa 43 ms).
pub const LUNGHEZZA: usize = 2048;

const RAGGIO_TESTA: f64 = 0.0875;
const SUONO: f64 = 343.0;
/// Distanza degli altoparlanti virtuali (m).
const DISTANZA: f64 = 1.4;

/// Azimut in gradi (negativo = sinistra); `None` per il subwoofer.
fn azimut(canale: usize, s: &Surround) -> Option<f64> {
    let (lato, dietro) = (s.angolo_laterali, s.angolo_posteriori);
    [
        Some(-30.0),
        Some(30.0),
        Some(0.0),
        None,
        Some(-dietro),
        Some(dietro),
        Some(-lato),
        Some(lato),
    ][canale]
}

/// Ritardo (s) rispetto al centro della testa, dato l'angolo sorgente-orecchio.
fn woodworth(angolo: f64) -> f64 {
    let a = RAGGIO_TESTA / SUONO;
    if angolo <= FRAC_PI_2 {
        -a * angolo.cos()
    } else {
        a * (angolo - FRAC_PI_2)
    }
}

/// Ombra della testa: polo-zero di Brown-Duda, applicato sul posto.
fn ombra_testa(x: &mut [f64], angolo: f64, rate: f64) {
    const ALFA_MIN: f64 = 0.1;
    const TETA_MIN: f64 = 150.0;
    let alfa = (1.0 + ALFA_MIN / 2.0)
        + (1.0 - ALFA_MIN / 2.0) * (angolo.to_degrees() / TETA_MIN * PI).cos();
    let beta = 2.0 * SUONO / RAGGIO_TESTA;
    let k = 2.0 * rate;
    let b0 = (beta + alfa * k) / (beta + k);
    let b1 = (beta - alfa * k) / (beta + k);
    let a1 = (beta - k) / (beta + k);
    let (mut x1, mut y1) = (0.0, 0.0);
    for v in x {
        let y = b0 * *v + b1 * x1 - a1 * y1;
        x1 = *v;
        y1 = y;
        *v = y;
    }
}

/// Aggiunge un impulso a una posizione frazionaria (sinc con finestra di Hann).
fn impulso(out: &mut [f64], posizione: f64, guadagno: f64) {
    const MEZZA: f64 = 8.0;
    let da = (posizione - MEZZA).ceil().max(0.0) as usize;
    let a = ((posizione + MEZZA).floor().max(0.0) as usize).min(out.len() - 1);
    for (n, v) in out.iter_mut().enumerate().take(a + 1).skip(da) {
        let t = n as f64 - posizione;
        let sinc = if t.abs() < 1e-9 {
            1.0
        } else {
            (PI * t).sin() / (PI * t)
        };
        *v += guadagno * sinc * (0.5 + 0.5 * (PI * t / MEZZA).cos());
    }
}

/// Un'onda che arriva da `az` (radianti) a un orecchio, sommata in `out`.
fn onda(out: &mut [f64], az: f64, orecchio: f64, ritardo: f64, guadagno: f64, rate: f64) {
    // Angolo tra la sorgente e l'asse dell'orecchio (±90°).
    let angolo = (az - orecchio * FRAC_PI_2).cos().clamp(-1.0, 1.0).acos();
    let base = RAGGIO_TESTA / SUONO * rate + 10.0;
    let arrivo = base + (ritardo + woodworth(angolo)) * rate;
    let mut h = vec![0.0; out.len()];
    impulso(&mut h, arrivo, guadagno);
    // Echi del padiglione (Brown-Duda, elevazione zero), attenuati.
    const ECHI: [(f64, f64, f64, f64); 5] = [
        (0.5, 1.0, 2.0, 1.0),
        (-1.0, 5.0, 4.0, 0.5),
        (0.5, 5.0, 7.0, 0.5),
        (-0.25, 5.0, 11.0, 0.5),
        (0.25, 5.0, 13.0, 0.5),
    ];
    // Azimut visto dall'orecchio: 0 davanti, π dietro.
    let davanti = az.cos().clamp(-1.0, 1.0).acos();
    for (rho, a, b, d) in ECHI {
        let campioni = a * (davanti / 2.0).cos() * (d * FRAC_PI_2).sin() + b;
        impulso(
            &mut h,
            arrivo + campioni * rate / 44100.0,
            guadagno * rho * 0.25,
        );
    }
    ombra_testa(&mut h, angolo, rate);
    // Da dietro il padiglione scherma gli acuti.
    let dietro = (-az.cos()).max(0.0);
    if dietro > 0.0 {
        let polo = (-2.0 * PI * 4500.0 / rate).exp();
        let mut basso = 0.0;
        for v in &mut h {
            basso = (1.0 - polo) * *v + polo * basso;
            *v += dietro * 0.6 * (basso - *v);
        }
    }
    for (o, v) in out.iter_mut().zip(h) {
        *o += v;
    }
}

/// Risposta completa di una sorgente verso un orecchio (-1 sinistro, 1 destro).
fn risposta(az_gradi: f64, orecchio: f64, stanza: u8, rate: f64) -> Vec<f64> {
    let mut out = vec![0.0; LUNGHEZZA];
    let az = az_gradi.to_radians();
    onda(&mut out, az, orecchio, 0.0, 1.0, rate);
    if stanza == 0 {
        return out;
    }
    // Sorgenti immagine del primo ordine in una stanza rettangolare.
    let s = f64::from(stanza) / 100.0;
    let (mezza_larghezza, mezza_profondita) = (1.8 + 2.2 * s, 2.0 + 2.5 * s);
    let (x, y) = (DISTANZA * az.sin(), DISTANZA * az.cos());
    let immagini = [
        (-2.0 * mezza_larghezza - x, y),
        (2.0 * mezza_larghezza - x, y),
        (x, 2.0 * mezza_profondita - y),
        (x, -2.0 * mezza_profondita - y),
    ];
    let mut riflesso = vec![0.0; LUNGHEZZA];
    for (ix, iy) in immagini {
        let d = ix.hypot(iy);
        let ritardo = (d - DISTANZA) / SUONO;
        onda(
            &mut riflesso,
            ix.atan2(iy),
            orecchio,
            ritardo,
            0.45 * DISTANZA / d,
            rate,
        );
    }
    // Le pareti assorbono gli acuti.
    let polo = (-2.0 * PI * 6000.0 / rate).exp();
    let mut basso = 0.0;
    for (o, v) in out.iter_mut().zip(riflesso) {
        basso = (1.0 - polo) * v + polo * basso;
        *o += basso;
    }
    out
}

fn modulo(h: &[f64], f: f64, rate: f64) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (n, v) in h.iter().enumerate() {
        let (s, c) = (2.0 * PI * f * n as f64 / rate).sin_cos();
        re += v * c;
        im -= v * s;
    }
    re.hypot(im)
}

/// 16 risposte: per ogni canale di [`CANALI`], orecchio sinistro e destro
/// (indice `canale * 2 + orecchio`). L'intensità miscela il downmix diretto.
///
/// Il livello è scelto così che un segnale identico su FL, FR e FC (musica più
/// dialoghi, il caso peggiore comune) non superi 0 dB.
pub fn genera(s: &Surround, rate: u32) -> Vec<Vec<f32>> {
    let fs = f64::from(rate);
    let wet = f64::from(s.intensita.min(100)) / 100.0;
    let base = RAGGIO_TESTA / SUONO * fs + 10.0;
    let mut ir: Vec<Vec<f64>> = Vec::with_capacity(16);
    for canale in 0..CANALI.len() {
        for orecchio in [-1.0, 1.0] {
            let az = azimut(canale, s);
            // Downmix diretto.
            let secco = match az {
                Some(0.0) => FRAC_1_SQRT_2,
                Some(a) if a * orecchio < 0.0 => 0.0,
                Some(a) if a.abs() == 30.0 => 1.0,
                _ => FRAC_1_SQRT_2,
            };
            let mut h = vec![0.0; LUNGHEZZA];
            match az {
                Some(a) => {
                    h = risposta(a, orecchio, s.ampiezza_stanza, fs);
                    h.iter_mut().for_each(|v| *v *= wet);
                    impulso(&mut h, base, (1.0 - wet) * secco);
                }
                // I bassi non si localizzano: uguale alle due orecchie.
                None => impulso(&mut h, base, secco),
            }
            ir.push(h);
        }
    }
    // FL, FR e FC verso l'orecchio sinistro (indici 0, 2 e 4).
    let frontali: Vec<f64> = (0..LUNGHEZZA).map(|i| ir[0][i] + ir[2][i] + ir[4][i]).collect();
    let picco = (0..400)
        .map(|i| 20.0 * 1000f64.powf(i as f64 / 399.0))
        .map(|f| modulo(&frontali, f, fs))
        .fold(modulo(&frontali, 0.0, fs), f64::max);
    ir.into_iter()
        .map(|h| {
            let n = h.len();
            h.into_iter()
                .enumerate()
                // Sfumatura finale per non troncare di netto.
                .map(|(i, v)| (v * ((n - i) as f64 / 128.0).min(1.0) / picco) as f32)
                .collect()
        })
        .collect()
}
