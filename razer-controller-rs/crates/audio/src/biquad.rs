//! Filtri biquad (formule di Robert Bristow-Johnson) e risposta in frequenza.

use crate::modello::{Banda, Profilo, TipoFiltro};
use std::f64::consts::PI;

/// Coefficienti normalizzati (a0 = 1).
#[derive(Debug, Clone, Copy)]
pub struct Biquad {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl Biquad {
    pub fn da_banda(banda: &Banda, rate: f64) -> Biquad {
        let f = banda.frequenza.min(rate * 0.49);
        let w = 2.0 * PI * f / rate;
        let (sin, cos) = w.sin_cos();
        let alpha = sin / (2.0 * banda.q);
        let a = 10f64.powf(banda.guadagno_db / 40.0);
        let r = 2.0 * a.sqrt() * alpha;
        let (b, den) = match banda.tipo {
            TipoFiltro::Picco => (
                [1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a],
                [1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a],
            ),
            TipoFiltro::ScaffaleBasso => (
                [
                    a * ((a + 1.0) - (a - 1.0) * cos + r),
                    2.0 * a * ((a - 1.0) - (a + 1.0) * cos),
                    a * ((a + 1.0) - (a - 1.0) * cos - r),
                ],
                [
                    (a + 1.0) + (a - 1.0) * cos + r,
                    -2.0 * ((a - 1.0) + (a + 1.0) * cos),
                    (a + 1.0) + (a - 1.0) * cos - r,
                ],
            ),
            TipoFiltro::ScaffaleAlto => (
                [
                    a * ((a + 1.0) + (a - 1.0) * cos + r),
                    -2.0 * a * ((a - 1.0) + (a + 1.0) * cos),
                    a * ((a + 1.0) + (a - 1.0) * cos - r),
                ],
                [
                    (a + 1.0) - (a - 1.0) * cos + r,
                    2.0 * ((a - 1.0) - (a + 1.0) * cos),
                    (a + 1.0) - (a - 1.0) * cos - r,
                ],
            ),
            TipoFiltro::PassaBasso => (
                [(1.0 - cos) / 2.0, 1.0 - cos, (1.0 - cos) / 2.0],
                [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
            ),
            TipoFiltro::PassaAlto => (
                [(1.0 + cos) / 2.0, -(1.0 + cos), (1.0 + cos) / 2.0],
                [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
            ),
            TipoFiltro::Notch => (
                [1.0, -2.0 * cos, 1.0],
                [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
            ),
        };
        Biquad {
            b0: b[0] / den[0],
            b1: b[1] / den[0],
            b2: b[2] / den[0],
            a1: den[1] / den[0],
            a2: den[2] / den[0],
        }
    }

    /// Modulo della risposta in dB alla frequenza `f`.
    pub fn risposta_db(&self, f: f64, rate: f64) -> f64 {
        let w = 2.0 * PI * f / rate;
        let (s1, c1) = w.sin_cos();
        let (s2, c2) = (2.0 * w).sin_cos();
        let num = (self.b0 + self.b1 * c1 + self.b2 * c2).hypot(self.b1 * s1 + self.b2 * s2);
        let den = (1.0 + self.a1 * c1 + self.a2 * c2).hypot(self.a1 * s1 + self.a2 * s2);
        20.0 * (num / den).max(1e-12).log10()
    }
}

/// I filtri passa/notch agiscono sempre, gli altri solo con guadagno diverso da zero.
pub fn agisce(b: &Banda) -> bool {
    matches!(
        b.tipo,
        TipoFiltro::PassaBasso | TipoFiltro::PassaAlto | TipoFiltro::Notch
    ) || b.guadagno_db != 0.0
}

fn somma_db(bande: &[Banda], f: f64, rate: f64) -> f64 {
    bande
        .iter()
        .filter(|b| agisce(b))
        .map(|b| Biquad::da_banda(b, rate).risposta_db(f, rate))
        .sum()
}

/// Guadagno massimo dell'insieme dei filtri (dB), a 44,1 e 48 kHz.
pub fn picco_db(bande: &[Banda]) -> f64 {
    let mut max = f64::NEG_INFINITY;
    for rate in [44100.0, 48000.0] {
        let griglia = (0..=2000).map(|i| 5.0 * (rate * 0.499 / 5.0f64).powf(i as f64 / 2000.0));
        let estremi = [0.0, rate / 2.0];
        for f in griglia
            .chain(bande.iter().map(|b| b.frequenza))
            .chain(estremi)
        {
            max = max.max(somma_db(bande, f, rate));
        }
    }
    max
}

impl Profilo {
    /// Preamplificazione effettivamente applicata (dB).
    pub fn preamp_effettivo(&self) -> f64 {
        if !self.preamp_auto {
            return self.preamp_db;
        }
        let picco = picco_db(&self.bande);
        // Arrotonda per difetto ai centesimi: nei file non si perde la garanzia.
        let limite = if picco > 0.0 {
            -((picco * 100.0).ceil() + 1.0) / 100.0
        } else {
            0.0
        };
        self.preamp_db.min(limite)
    }

    /// Curva da disegnare: risposta in dB (preamp incluso) alle frequenze date, a 48 kHz.
    pub fn risposta_db(&self, frequenze: &[f64]) -> Vec<f64> {
        let preamp = self.preamp_effettivo();
        frequenze
            .iter()
            .map(|&f| preamp + somma_db(&self.bande, f, 48000.0))
            .collect()
    }
}
