//! Calcolo dei coefficienti dell'equalizzatore del Maxwell (biquad in virgola
//! fissa per il DSP), portato da `audeze_maxwell.hpp`.

use super::{non_valido, protocollo};
use crate::modello::*;
use std::f64::consts::PI;

const FREQUENZE: [i32; 10] = [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
const INTESTAZIONE: usize = 5;
const RECORD: usize = 18;
pub const LUNGHEZZA_IMPOSTAZIONI: usize = INTESTAZIONE + RECORD * 10;

/// (frequenza di campionamento, identificativo)
const CAMPIONAMENTI: [(i32, u8); 4] = [(44100, 1), (48000, 2), (88200, 5), (96000, 6)];

const Q18: f64 = 262144.0;
const Q22: f64 = 4194304.0;
const Q23: f64 = 8388608.0;
const Q30: f64 = 1073741824.0;
const Q31: f64 = 2147483648.0;

#[derive(Clone, Copy)]
pub struct Banda {
    pub frequenza: f64,
    pub guadagno: f64,
    pub ampiezza: f64,
}

pub fn guadagno_valido(g: f64) -> bool {
    g.is_finite() && (-12.0..=12.0).contains(&g) && g.round() == g
}

fn valore(dati: &[u8], i: usize) -> f64 {
    f64::from(i32::from_le_bytes([dati[i], dati[i + 1], dati[i + 2], dati[i + 3]])) * 0.01
}

pub fn leggi_bande(impostazioni: &[u8]) -> Esito<Vec<Banda>> {
    if impostazioni.len() != LUNGHEZZA_IMPOSTAZIONI {
        return protocollo("dimensione dell'EQ del Maxwell inattesa (servono dieci bande)");
    }
    FREQUENZE
        .iter()
        .enumerate()
        .map(|(i, &f)| {
            let r = INTESTAZIONE + RECORD * i;
            let banda = Banda {
                frequenza: valore(impostazioni, r + 2),
                guadagno: valore(impostazioni, r + 6),
                ampiezza: valore(impostazioni, r + 10),
            };
            if banda.frequenza != f64::from(f) || banda.ampiezza <= 0.0 || banda.ampiezza > 48000.0 {
                return protocollo("disposizione delle bande del Maxwell non supportata");
            }
            Ok(banda)
        })
        .collect()
}

pub fn scrivi_guadagno(impostazioni: &mut [u8], banda: usize, guadagno: f64) {
    let i = INTESTAZIONE + RECORD * banda + 6;
    impostazioni[i..i + 4].copy_from_slice(&((guadagno * 100.0) as i32).to_le_bytes());
}

/// Coefficienti b0, b1, b2, a1, a2.
type Filtro = [f64; 5];

fn picco(banda: &Banda, fs: f64) -> Filtro {
    let omega = banda.frequenza * (2.0 * PI) / fs;
    let ampiezza = 10f64.powf(banda.guadagno / 20.0).sqrt();
    let alfa = omega.sin() / (2.0 * (banda.frequenza / banda.ampiezza));
    let a0 = 1.0 + alfa / ampiezza;
    let b1 = -2.0 * omega.cos() / a0;
    [(1.0 + alfa * ampiezza) / a0, b1, (1.0 - alfa * ampiezza) / a0, b1, (1.0 - alfa / ampiezza) / a0]
}

/// Modulo massimo della cascata dopo ogni stadio, a passi di 1 Hz.
fn picchi(filtri: &[Filtro], fs: i32) -> Vec<f64> {
    let mut massimi = vec![0.0f64; filtri.len()];
    for f in 0..fs / 2 {
        let angolo = -2.0 * PI * f64::from(f) / f64::from(fs);
        let z = (angolo.cos(), angolo.sin());
        let z2 = (z.0 * z.0 - z.1 * z.1, 2.0 * z.0 * z.1);
        let mut modulo = 1.0;
        for (c, max) in filtri.iter().zip(massimi.iter_mut()) {
            let num = (c[0] + c[1] * z.0 + c[2] * z2.0, c[1] * z.1 + c[2] * z2.1);
            let den = (1.0 + c[3] * z.0 + c[4] * z2.0, c[3] * z.1 + c[4] * z2.1);
            modulo *= num.0.hypot(num.1) / den.0.hypot(den.1);
            *max = max.max(modulo);
        }
    }
    massimi
}

fn dsp32(out: &mut Vec<u8>, v: i32) {
    let bit = v as u32;
    out.extend(((bit >> 16) as u16).to_le_bytes());
    out.extend((bit as u16).to_le_bytes());
}

fn blocco(bande: &[Banda], fs: i32) -> Esito<Vec<u8>> {
    let mut ordinate = bande.to_vec();
    ordinate.sort_by(|a, b| b.guadagno.total_cmp(&a.guadagno));
    let filtri: Vec<Filtro> = ordinate.iter().map(|b| picco(b, f64::from(fs))).collect();
    let massimi = picchi(&filtri, fs);
    let finale = massimi.last().copied().unwrap_or(1.0);
    let prescala = (finale / 4.0).max(1.0);
    let mut prodotto = 1.0;

    let mut out = (bande.len() as u16).to_le_bytes().to_vec();
    for (i, mut c) in filtri.into_iter().enumerate() {
        let mut scala = c[0].abs().max((c[1] * 0.5).abs()).max(c[2].abs());
        let prima = if i == 0 { prescala * 1.19 } else { 1.0 };
        if massimi[i] / (prodotto * scala * prima) > 4.0 {
            scala = scala.max(1.0);
        }
        scala *= prima;
        prodotto *= scala;

        for (j, v) in c.iter_mut().enumerate() {
            if j < 3 {
                *v /= scala;
            }
            // b1 e a1 hanno metà risoluzione.
            let quanto = if j == 1 || j == 3 { Q22 } else { Q23 };
            *v = (*v * quanto + 0.5).clamp(-Q23, Q23 - 1.0).floor() / quanto;
        }
        if !(c[4].abs() < 1.0 && 1.0 + c[3] + c[4] > 0.0 && 1.0 - c[3] + c[4] > 0.0) {
            return non_valido("un filtro del Maxwell diventa instabile");
        }
        for (j, v) in c.iter().enumerate() {
            dsp32(&mut out, (v * if j == 1 || j == 3 { Q30 } else { Q31 }) as i32);
        }
    }

    let guadagno = prodotto * (8.0 / finale).min(1.0);
    if !guadagno.is_finite() || guadagno <= 0.0 || guadagno >= 32.0 {
        return non_valido("il guadagno dell'EQ supera l'intervallo del DSP");
    }
    let fisso = (guadagno * Q18 + 0.5).floor() as i32;
    if f64::from(fisso) > Q23 - 1.0 {
        return non_valido("il guadagno arrotondato supera l'intervallo del DSP");
    }
    dsp32(&mut out, fisso * 256);
    Ok(out)
}

/// Tabella completa per le quattro frequenze di campionamento.
pub fn coefficienti(bande: &[Banda]) -> Esito<Vec<u8>> {
    let mut out = vec![CAMPIONAMENTI.len() as u8, 0, 0, 0];
    for (fs, id) in CAMPIONAMENTI {
        let dati = blocco(bande, fs)?;
        out.extend(u16::from(id).to_le_bytes());
        out.extend(((dati.len() / 2) as u16).to_le_bytes());
        out.extend(dati);
    }
    Ok(out)
}

/// Slot personalizzato piatto, per le prove.
#[cfg(test)]
pub fn impostazioni_di_prova() -> Vec<u8> {
    let mut dati = vec![0u8; LUNGHEZZA_IMPOSTAZIONI];
    for (i, f) in FREQUENZE.iter().enumerate() {
        let r = INTESTAZIONE + RECORD * i;
        dati[r + 2..r + 6].copy_from_slice(&(f * 100).to_le_bytes());
        dati[r + 10..r + 14].copy_from_slice(&(f * 100).to_le_bytes());
    }
    dati
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn struttura_della_tabella() {
        let bande = leggi_bande(&impostazioni_di_prova()).unwrap();
        let t = coefficienti(&bande).unwrap();
        // Per ogni frequenza: id, lunghezza, numero di bande, 50 coefficienti e guadagno.
        let blocco = 2 + 10 * 5 * 4 + 4;
        assert_eq!(t.len(), 4 + 4 * (4 + blocco));
        assert_eq!(t[..10], [4, 0, 0, 0, 1, 0, (blocco / 2) as u8, 0, 10, 0]);
    }
}
