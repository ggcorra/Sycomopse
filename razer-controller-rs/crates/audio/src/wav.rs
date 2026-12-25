//! Scrittore WAV minimale.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Formato {
    Pcm16,
    Float32,
}

/// Codifica i canali (tutti della stessa lunghezza) in un file WAV.
pub fn codifica(canali: &[Vec<f32>], rate: u32, formato: Formato) -> Vec<u8> {
    let n = canali.len() as u16;
    let frame = canali.first().map_or(0, Vec::len);
    let (codice, byte): (u16, u16) = match formato {
        Formato::Pcm16 => (1, 2),
        Formato::Float32 => (3, 4),
    };
    let dati = (frame * (n * byte) as usize) as u32;
    let mut w = Vec::with_capacity(44 + dati as usize);
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&(36 + dati).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16u32.to_le_bytes());
    w.extend_from_slice(&codice.to_le_bytes());
    w.extend_from_slice(&n.to_le_bytes());
    w.extend_from_slice(&rate.to_le_bytes());
    w.extend_from_slice(&(rate * (n * byte) as u32).to_le_bytes());
    w.extend_from_slice(&(n * byte).to_le_bytes());
    w.extend_from_slice(&(byte * 8).to_le_bytes());
    w.extend_from_slice(b"data");
    w.extend_from_slice(&dati.to_le_bytes());
    for i in 0..frame {
        for c in canali {
            match formato {
                Formato::Pcm16 => {
                    let v = (c[i].clamp(-1.0, 1.0) * 32767.0).round() as i16;
                    w.extend_from_slice(&v.to_le_bytes());
                }
                Formato::Float32 => w.extend_from_slice(&c[i].to_le_bytes()),
            }
        }
    }
    w
}
