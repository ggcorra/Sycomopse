//! Arctis Nova, Arctis 7+ e GameBuds (pacchetti da 64 byte).

use super::*;
use Capacita::*;

#[derive(Clone, Copy, PartialEq)]
enum Modello {
    Arctis7Plus,
    Gamebuds,
    Nova3,
    Nova3P,
    Nova5,
    /// Nova 7 con batteria a 5 livelli.
    Nova7Discreta,
    Nova7Percentuale,
    Nova7Gen2,
    Nova7PDiscreta,
    Nova7PPercentuale,
    ProOmni,
}

struct Nova(Modello);

pub fn driver() -> Vec<Box<dyn Driver>> {
    use Modello::*;
    [
        Arctis7Plus,
        Gamebuds,
        Nova3,
        Nova3P,
        Nova5,
        Nova7Discreta,
        Nova7Percentuale,
        Nova7Gen2,
        Nova7PDiscreta,
        Nova7PPercentuale,
        ProOmni,
    ]
    .into_iter()
    .map(|m| Box::new(Nova(m)) as Box<dyn Driver>)
    .collect()
}

const FREQUENZE: [u16; 10] = [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
/// Frequenza che disattiva una banda parametrica.
const BANDA_SPENTA: u16 = 20001;

/// Preset a 10 bande comuni a Nova 3P, 5 e 7, nell'ordine del dispositivo.
const PRESET_NOVA: [(&str, &[f32]); 4] = [
    ("Flat", &[0.0; 10]),
    ("Bass", &[3.5, 5.5, 4.0, 1.0, -1.5, -1.5, -1.0, -1.0, -1.0, -1.0]),
    ("Focus", &[-5.0, -3.5, -1.0, -3.5, -2.5, 4.0, 6.0, -3.5, 0.0, 0.0]),
    ("Smiley", &[3.0, 3.5, 1.5, -1.5, -4.0, -4.0, -2.5, 1.5, 3.0, 4.0]),
];

const PRESET_7PLUS: [(&str, &[f32]); 4] = [
    ("Flat", &[0.0; 10]),
    ("Bass Boost", &[3.5, 4.0, 1.0, -1.5, -1.5, -1.0, -1.0, -1.0, -1.0, 5.5]),
    ("Smiley", &[3.0, 1.5, -1.5, -4.0, -4.0, -2.5, 1.5, 3.0, 4.0, 3.5]),
    ("Focus", &[-5.0, -1.0, -3.5, -2.5, 4.0, 6.0, 3.5, -3.5, 0.0, -3.5]),
];
/// Byte inviati dal 7+ per ogni preset (non derivati dai valori sopra).
const BYTE_7PLUS: [[u8; 10]; 4] = [
    [0x18; 10],
    [0x1f, 0x20, 0x1a, 0x15, 0x15, 0x16, 0x16, 0x16, 0x16, 0x23],
    [0x1e, 0x1b, 0x15, 0x10, 0x10, 0x13, 0x1b, 0x1e, 0x20, 0x1f],
    [0x0e, 0x16, 0x11, 0x13, 0x20, 0x24, 0x1f, 0x11, 0x18, 0x11],
];

const PRESET_NOVA3: [(&str, &[f32]); 4] = [
    ("Flat", &[0.0; 6]),
    ("Bass", &[4.0, 2.5, -1.5, 0.0, 0.0, 0.0]),
    ("Smiley", &[3.0, 1.5, -2.5, -1.0, 1.5, 3.0]),
    ("Focus", &[-4.0, -3.5, -1.5, 2.0, 4.0, 0.0]),
];
const BYTE_NOVA3: [[u8; 6]; 4] = [
    [0x14; 6],
    [0x1c, 0x19, 0x11, 0x14, 0x14, 0x14],
    [0x1a, 0x17, 0x0f, 0x12, 0x17, 0x1a],
    [0x0c, 0x0d, 0x11, 0x18, 0x1c, 0x14],
];

/// Livelli di sidetone riportati dal Nova 5 (offset 62) e dal Nova 7 Gen 2.
const SIDETONE_NOVA5: [u8; 11] = [0, 16, 27, 38, 49, 60, 71, 82, 93, 104, 128];
const SIDETONE_NOVA7: [u8; 4] = [0, 43, 85, 128];

fn comando64(hid: &mut dyn Hid, dati: &[u8]) -> Esito<()> {
    hid.scrivi(&riempi(dati, 64))
}

fn feature64(hid: &mut dyn Hid, dati: &[u8]) -> Esito<()> {
    hid.invia_feature(&riempi(dati, 64))
}

/// Report di stato richiesto con 00 b0.
fn stato(hid: &mut dyn Hid) -> Esito<Vec<u8>> {
    hid.scrivi(&[0x00, 0xb0])?;
    Ok(ricevi(hid, 128, TIMEOUT)?.0)
}

/// Impostazioni audio (0x20), ignorando i report di stato asincroni.
fn impostazioni(hid: &mut dyn Hid) -> Esito<(Vec<u8>, usize)> {
    comando64(hid, &[0x00, 0x20])?;
    for _ in 0..8 {
        let (r, letti) = ricevi(hid, 64, TIMEOUT)?;
        match r[0] {
            0xb0 => continue,
            0x20 => return Ok((r, letti)),
            _ => return protocollo("risposta inattesa alle impostazioni audio"),
        }
    }
    protocollo("nessuna risposta alle impostazioni audio")
}

/// Guadagno del Nova 3P: complemento a due in decimi di dB.
fn guadagno_3p(g: f32) -> u8 {
    if g < 0.0 {
        (0xff - (-g / 0.1) as i32 + 1) as u8
    } else {
        (g / 0.1) as u8
    }
}

fn banda(dati: &mut Vec<u8>, frequenza: u16, filtro: u8, guadagno: u8, q: u16) {
    dati.extend(frequenza.to_le_bytes());
    dati.extend([filtro, guadagno]);
    dati.extend(q.to_le_bytes());
}

/// Byte del tipo di filtro, nello stesso ordine di `FILTRI`.
fn byte_filtro(tipo: TipoFiltro) -> u8 {
    match tipo {
        TipoFiltro::Peaking => 1,
        TipoFiltro::LowPass => 2,
        TipoFiltro::HighPass => 3,
        TipoFiltro::LowShelf => 4,
        TipoFiltro::HighShelf => 5,
        TipoFiltro::Notch => 6,
    }
}

const FILTRI: [TipoFiltro; 6] = [
    TipoFiltro::LowShelf,
    TipoFiltro::LowPass,
    TipoFiltro::Peaking,
    TipoFiltro::HighPass,
    TipoFiltro::HighShelf,
    TipoFiltro::Notch,
];

impl Nova {
    fn nova7(&self) -> bool {
        use Modello::*;
        matches!(self.0, Nova7Discreta | Nova7Percentuale | Nova7Gen2 | Nova7PDiscreta | Nova7PPercentuale)
    }

    /// Salvataggio dopo un comando.
    fn salva(&self, hid: &mut dyn Hid) -> Esito<()> {
        match self.0 {
            Modello::Arctis7Plus | Modello::Nova3P => comando64(hid, &[0x00, 0x09]),
            Modello::Nova3 => feature64(hid, &[0x06, 0x09]),
            Modello::Nova5 => {
                comando64(hid, &[0x00, 0x09])?;
                comando64(hid, &[0x00, 0x35, 0x01])
            }
            _ => Ok(()),
        }
    }

    fn salvato(&self, hid: &mut dyn Hid, dati: &[u8]) -> Esito<()> {
        if self.0 == Modello::Nova3 {
            feature64(hid, dati)?;
        } else {
            comando64(hid, dati)?;
        }
        self.salva(hid)
    }

    fn batteria(&self, hid: &mut dyn Hid) -> Esito<Valore> {
        use Modello::*;
        if self.0 == ProOmni {
            comando64(hid, &[0x01, 0xb0])?;
            // Salta i report asincroni fino alla risposta richiesta.
            for _ in 0..64 {
                let (r, letti) = ricevi(hid, 128, TIMEOUT)?;
                if letti < 2 || r[0] != 0x01 || r[1] != 0xb0 {
                    continue;
                }
                if letti < 16 {
                    return protocollo("risposta troppo corta");
                }
                if r[15] == 0x01 {
                    return Ok(non_disponibile());
                }
                if r[6] > 100 {
                    return protocollo("livello batteria non valido");
                }
                return Ok(batteria(r[6].into(), r[15] == 0x02));
            }
            return Err(Errore::Timeout);
        }
        let r = stato(hid)?;
        Ok(match self.0 {
            Arctis7Plus if r[1] == 0x01 => non_disponibile(),
            Arctis7Plus => batteria(mappa(r[2].into(), 0, 4, 0, 100), r[3] == 0x01),
            Gamebuds => {
                // Il minore tra gli auricolari fuori dalla custodia.
                [(3, 5), (4, 6)]
                    .iter()
                    .filter(|(s, _)| r[*s] == 0x03)
                    .map(|(_, b)| r[*b])
                    .min()
                    .map_or_else(non_disponibile, |l| batteria(l.into(), false))
            }
            Nova3P | Nova5 if r[1] == 0x02 => non_disponibile(),
            Nova3P | Nova5 => batteria(r[3].into(), r[4] == 0x01),
            _ if r[3] == 0x00 => non_disponibile(),
            _ => {
                let livello = match self.0 {
                    Nova7Discreta | Nova7PDiscreta => mappa(r[2].into(), 0, 4, 0, 100),
                    _ => r[2].into(),
                };
                batteria(livello, r[3] == 0x01 || r[3] == 0x02)
            }
        })
    }

    fn chatmix(&self, hid: &mut dyn Hid) -> Esito<Valore> {
        let r = stato(hid)?;
        let i = if self.0 == Modello::Nova5 { 5 } else { 4 };
        let gioco = mappa(r[i].into(), 0, 100, 0, 64);
        let chat = mappa(r[i + 1].into(), 0, 100, 0, -64);
        Ok(Valore::Numero(64 - (chat + gioco)))
    }

    fn leggi_sidetone(&self, hid: &mut dyn Hid) -> Esito<Valore> {
        let (tabella, indice, minimo): (&[u8], usize, usize) =
            if self.0 == Modello::Nova5 { (&SIDETONE_NOVA5, 62, 63) } else { (&SIDETONE_NOVA7, 2, 4) };
        let (r, letti) = impostazioni(hid)?;
        if letti < minimo {
            return protocollo("impostazioni audio troppo corte");
        }
        match tabella.get(usize::from(r[indice])) {
            Some(&v) => Ok(Valore::Numero(v.into())),
            None => protocollo("livello sidetone non valido"),
        }
    }

    fn sidetone(&self, hid: &mut dyn Hid, livello: u8) -> Esito<()> {
        let l = i32::from(massimo(livello, 128)?);
        // Soglie di 7+ e Nova 3.
        let quattro = match livello {
            0..=25 => 0,
            26..=50 => 1,
            51..=75 => 2,
            _ => 3,
        };
        match self.0 {
            Modello::Arctis7Plus => self.salvato(hid, &[0x00, 0x39, quattro]),
            Modello::Nova3 => self.salvato(hid, &[0x06, 0x39, quattro]),
            Modello::Nova3P => self.salvato(hid, &[0x00, 0x39, mappa(l, 0, 128, 0, 0x0a) as u8]),
            Modello::Nova5 => self.salvato(hid, &[0x00, 0x39, discreto(livello, 11)]),
            Modello::ProOmni => {
                let m = mappa(l, 0, 128, 0, 10) as u8;
                comando64(hid, &[0x01, 0x38, u8::from(m > 0), m])
            }
            _ => {
                comando64(hid, &[0x00, 0x39, discreto(livello, 4)])?;
                if self.0 == Modello::Nova7Gen2 {
                    comando64(hid, &[0x00, 0x09])?;
                }
                Ok(())
            }
        }
    }

    fn inattivita(&self, hid: &mut dyn Hid, minuti: u8) -> Esito<()> {
        match self.0 {
            Modello::Arctis7Plus => self.salvato(hid, &[0x00, 0xa3, minuti.min(90)]),
            Modello::Nova3P => {
                // Arrotonda per difetto ai passi accettati.
                let m = self.minuti_inattivita().iter().rev().find(|&&p| p <= minuti);
                self.salvato(hid, &[0x00, 0xa3, m.copied().unwrap_or(0)])
            }
            _ => comando64(hid, &[0x00, 0xa3, minuti]),
        }
    }

    fn equalizzatore(&self, hid: &mut dyn Hid, valori: &[f32]) -> Esito<()> {
        let info = self.info_equalizzatore().ok_or(Errore::NonSupportato)?;
        controlla_bande(valori, info.bande, info.max)?;
        match self.0 {
            Modello::Arctis7Plus => {
                let mut d = vec![0x00, 0x33];
                d.extend(valori.iter().map(|v| (24.0 + 2.0 * v) as u8));
                self.salvato(hid, &d)
            }
            Modello::Nova3 => {
                let mut d = vec![0x06, 0x33];
                d.extend(valori.iter().map(|v| (20.0 + 2.0 * v) as u8));
                // Senza salvataggio, come nell'originale.
                feature64(hid, &d)
            }
            Modello::Nova3P => {
                let mut d = vec![0x00, 0x33];
                for (f, &g) in FREQUENZE.iter().zip(valori) {
                    banda(&mut d, *f, 1, guadagno_3p(g), 0x0586);
                }
                self.salvato(hid, &d)
            }
            Modello::Nova5 => {
                let mut d = vec![0x00, 0x33];
                for (i, (f, &g)) in FREQUENZE.iter().zip(valori).enumerate() {
                    let grezzo = (20.0 + g * 2.0) as u8;
                    let flag = match i {
                        0 if grezzo != 20 => 0x04,
                        9 if grezzo != 20 => 0x05,
                        _ => 0x01,
                    };
                    banda(&mut d, *f, flag, grezzo, 0x0586);
                }
                self.salvato(hid, &d)
            }
            _ => {
                // Nova 7: un byte per banda, in passi di 1 dB.
                let mut d = vec![0x00, 0x33];
                d.extend(valori.iter().map(|v| (20.0 + v) as u8));
                comando64(hid, &d)
            }
        }
    }

    fn parametrico(&self, hid: &mut dyn Hid, bande: &[BandaParametrica]) -> Esito<()> {
        let info = self.info_parametrico().ok_or(Errore::NonSupportato)?;
        if bande.len() > info.bande {
            return non_valido("troppe bande");
        }
        let nova5 = self.0 == Modello::Nova5;
        let mut d = vec![0x00, 0x33];
        for b in bande {
            let spenta = b.frequenza == f32::from(BANDA_SPENTA);
            if !spenta && !(info.freq_min..=info.freq_max).contains(&b.frequenza) {
                return non_valido("frequenza fuori intervallo (20-20000 Hz)");
            }
            if !(info.q_min..=info.q_max).contains(&b.q) {
                return non_valido("fattore Q fuori intervallo (0.2-10)");
            }
            if !(info.guadagno_min..=info.guadagno_max).contains(&b.guadagno) {
                return non_valido("guadagno fuori intervallo");
            }
            if !info.filtri.contains(&b.tipo) {
                return non_valido("tipo di filtro non supportato");
            }
            let guadagno = if nova5 { ((b.guadagno + 10.0) * 2.0) as u8 } else { guadagno_3p(b.guadagno) };
            banda(&mut d, b.frequenza as u16, byte_filtro(b.tipo), guadagno, (b.q * 1000.0) as u16);
        }
        for _ in bande.len()..info.bande {
            banda(&mut d, BANDA_SPENTA, 1, if nova5 { 20 } else { 0 }, 0x0586);
        }
        self.salvato(hid, &d)
    }

    fn preset_eq(&self, hid: &mut dyn Hid, preset: u8) -> Esito<()> {
        let p = usize::from(massimo(preset, 3)?);
        match self.0 {
            Modello::Arctis7Plus => {
                let mut d = vec![0x00, 0x33];
                d.extend(BYTE_7PLUS[p]);
                self.salvato(hid, &d)
            }
            Modello::Nova3 => {
                let mut d = vec![0x06, 0x33];
                d.extend(BYTE_NOVA3[p]);
                self.salvato(hid, &d)
            }
            _ => self.equalizzatore(hid, PRESET_NOVA[p].1),
        }
    }
}

impl Driver for Nova {
    fn nome(&self) -> &'static str {
        use Modello::*;
        match self.0 {
            Arctis7Plus => "SteelSeries Arctis 7+",
            Gamebuds => "SteelSeries Arctis GameBuds",
            Nova3 => "SteelSeries Arctis Nova 3",
            Nova3P => "SteelSeries Arctis Nova 3P Wireless",
            Nova5 => "SteelSeries Arctis Nova (5/5X)",
            Nova7Discreta | Nova7Percentuale | Nova7Gen2 => "SteelSeries Arctis Nova 7",
            Nova7PDiscreta | Nova7PPercentuale => "SteelSeries Arctis Nova 7P",
            ProOmni => "SteelSeries Arctis Nova Pro Omni",
        }
    }
    fn vendor_id(&self) -> u16 {
        0x1038
    }
    fn product_ids(&self) -> &'static [u16] {
        use Modello::*;
        match self.0 {
            Arctis7Plus => &[0x220e, 0x2212, 0x2216, 0x2236],
            Gamebuds => &[0x230a],
            Nova3 => &[0x12ec],
            Nova3P => &[0x2269, 0x226d],
            Nova5 => &[0x2232, 0x2253],
            Nova7Discreta => &[0x2202, 0x2206, 0x223a, 0x227a, 0x22a4],
            Nova7Percentuale => &[0x22a1, 0x2258, 0x229e, 0x22ad, 0x22a9, 0x22a5],
            Nova7Gen2 => &[0x227e],
            Nova7PDiscreta => &[0x220a],
            Nova7PPercentuale => &[0x22a7, 0x2298],
            ProOmni => &[0x2290],
        }
    }
    fn capacita(&self) -> &'static [Capacita] {
        use Modello::*;
        match self.0 {
            Arctis7Plus => &[Sidetone, Batteria, Chatmix, TempoInattivita, Equalizzatore, PresetEqualizzatore],
            Gamebuds => &[Batteria],
            Nova3 => &[Sidetone, PresetEqualizzatore, Equalizzatore, LuminositaLedMuto, VolumeMicrofono],
            Nova3P => &[
                Sidetone,
                TempoInattivita,
                VolumeMicrofono,
                Batteria,
                Equalizzatore,
                PresetEqualizzatore,
                EqualizzatoreParametrico,
            ],
            Nova5 => &[
                Sidetone,
                Batteria,
                Chatmix,
                LuminositaLedMuto,
                VolumeMicrofono,
                TempoInattivita,
                LimitatoreVolume,
                PresetEqualizzatore,
                Equalizzatore,
                EqualizzatoreParametrico,
            ],
            Nova7Discreta | Nova7Percentuale | Nova7Gen2 => &[
                Sidetone,
                Batteria,
                Chatmix,
                TempoInattivita,
                Equalizzatore,
                PresetEqualizzatore,
                LuminositaLedMuto,
                VolumeMicrofono,
                LimitatoreVolume,
                BluetoothAllAccensione,
                VolumeChiamataBluetooth,
            ],
            Nova7PDiscreta | Nova7PPercentuale => &[
                Batteria,
                TempoInattivita,
                Equalizzatore,
                PresetEqualizzatore,
                LuminositaLedMuto,
                VolumeMicrofono,
                LimitatoreVolume,
                BluetoothAllAccensione,
                VolumeChiamataBluetooth,
            ],
            ProOmni => &[Sidetone, Batteria],
        }
    }
    fn leggibili(&self) -> &'static [Capacita] {
        match self.0 {
            Modello::Nova5 | Modello::Nova7Gen2 => &[Sidetone],
            _ => &[],
        }
    }
    fn interfaccia(&self, _capacita: Capacita) -> Interfaccia {
        let numero = if self.0 == Modello::Nova3 { 4 } else { 3 };
        interfaccia(0xffc0, 0x0001, numero)
    }
    fn info_equalizzatore(&self) -> Option<InfoEqualizzatore> {
        use Modello::*;
        match self.0 {
            Arctis7Plus => Some(info_eq(10, 0.5, 12.0)),
            Nova3 => Some(info_eq(6, 0.5, 6.0)),
            Nova3P => Some(info_eq(10, 0.1, 12.0)),
            Nova5 => Some(info_eq(10, 0.5, 10.0)),
            _ if self.nova7() => Some(info_eq(10, 0.5, 10.0)),
            _ => None,
        }
    }
    fn info_parametrico(&self) -> Option<InfoParametrico> {
        let (passo, max, filtri) = match self.0 {
            Modello::Nova3P => (0.1, 12.0, FILTRI.to_vec()),
            Modello::Nova5 => (0.5, 10.0, FILTRI[..5].to_vec()),
            _ => return None,
        };
        Some(InfoParametrico {
            bande: 10,
            guadagno_base: 0.0,
            guadagno_passo: passo,
            guadagno_min: -max,
            guadagno_max: max,
            q_min: 0.2,
            q_max: 10.0,
            freq_min: 20.0,
            freq_max: 20000.0,
            filtri,
        })
    }
    fn preset(&self) -> Vec<Preset> {
        use Modello::*;
        match self.0 {
            Arctis7Plus => preset_da(&PRESET_7PLUS),
            Nova3 => preset_da(&PRESET_NOVA3),
            Nova3P | Nova5 => preset_da(&PRESET_NOVA),
            _ if self.nova7() => preset_da(&PRESET_NOVA),
            _ => Vec::new(),
        }
    }
    fn numero_preset(&self) -> u8 {
        if self.info_equalizzatore().is_some() {
            4
        } else {
            0
        }
    }
    fn leggi(&self, hid: &mut dyn Hid, capacita: Capacita) -> Esito<Valore> {
        if !self.capacita().contains(&capacita) {
            return Err(Errore::NonSupportato);
        }
        match capacita {
            Batteria => self.batteria(hid),
            Chatmix => self.chatmix(hid),
            Sidetone if self.leggibili().contains(&Sidetone) => self.leggi_sidetone(hid),
            _ => Err(Errore::NonSupportato),
        }
    }
    fn scrivi(&self, hid: &mut dyn Hid, comando: &Comando) -> Esito<()> {
        if !self.capacita().contains(&comando.capacita()) {
            return Err(Errore::NonSupportato);
        }
        let nova5 = self.0 == Modello::Nova5;
        match comando {
            Comando::Sidetone(l) => self.sidetone(hid, *l),
            Comando::TempoInattivita(m) => self.inattivita(hid, *m),
            Comando::Equalizzatore(v) => self.equalizzatore(hid, v),
            Comando::EqualizzatoreParametrico(b) => self.parametrico(hid, b),
            Comando::PresetEqualizzatore(p) => self.preset_eq(hid, *p),
            Comando::VolumeMicrofono(v) => {
                let v = massimo(*v, 128)?;
                match self.0 {
                    Modello::Nova3 => self.salvato(hid, &[0x06, 0x37, discreto(v, 11)]),
                    Modello::Nova3P => self.salvato(hid, &[0x00, 0x37, mappa(v.into(), 0, 128, 0, 0x0f) as u8]),
                    Modello::Nova5 => self.salvato(hid, &[0x00, 0x37, (v / 8).min(15)]),
                    _ => comando64(hid, &[0x00, 0x37, (v / 16).min(7)]),
                }
            }
            Comando::LuminositaLedMuto(b) => {
                if self.nova7() {
                    // L'originale limita a 3.
                    comando64(hid, &[0x00, 0xae, (*b).min(3)])
                } else {
                    let b = massimo(*b, 3)?;
                    if nova5 {
                        self.salvato(hid, &[0x00, 0xae, [0, 1, 0x04, 0x0a][usize::from(b)]])
                    } else {
                        self.salvato(hid, &[0x06, 0xae, b])
                    }
                }
            }
            Comando::LimitatoreVolume(on) => {
                let codice = if nova5 { 0x27 } else { 0x3a };
                self.salvato(hid, &[0x00, codice, u8::from(*on)])
            }
            Comando::BluetoothAllAccensione(on) => {
                comando64(hid, &[0x00, 0xb2, u8::from(*on)])?;
                comando64(hid, &[0x06, 0x09])
            }
            Comando::VolumeChiamataBluetooth(v) => comando64(hid, &[0x00, 0xb3, massimo(*v, 2)?]),
            _ => Err(Errore::NonSupportato),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::prove::atteso;
    use super::*;
    use crate::hid::HidFinto;

    fn invia(m: Modello, comando: Comando) -> Vec<Vec<u8>> {
        let mut hid = HidFinto::default();
        Nova(m).scrivi(&mut hid, &comando).unwrap();
        hid.scritti
    }

    fn leggi(m: Modello, c: Capacita, risposte: &[&[u8]]) -> Esito<Valore> {
        Nova(m).leggi(&mut HidFinto::con_risposte(risposte), c)
    }

    #[test]
    fn sidetone() {
        use Modello::*;
        let s = invia(Arctis7Plus, Comando::Sidetone(64));
        assert_eq!(s, [atteso(&[0, 0x39, 2], 64), atteso(&[0, 9], 64)]);
        let s = invia(Nova5, Comando::Sidetone(128));
        assert_eq!(s, [atteso(&[0, 0x39, 10], 64), atteso(&[0, 9], 64), atteso(&[0, 0x35, 1], 64)]);
        assert_eq!(invia(Nova7Discreta, Comando::Sidetone(64)), [atteso(&[0, 0x39, 2], 64)]);
        assert_eq!(invia(Nova7Gen2, Comando::Sidetone(128))[1], atteso(&[0, 9], 64));
        assert_eq!(invia(ProOmni, Comando::Sidetone(128)), [atteso(&[1, 0x38, 1, 10], 64)]);
        let mut hid = HidFinto::default();
        Nova(Nova3).scrivi(&mut hid, &Comando::Sidetone(128)).unwrap();
        assert_eq!(hid.feature, [atteso(&[6, 0x39, 3], 64), atteso(&[6, 9], 64)]);
    }

    #[test]
    fn lettura_sidetone() {
        let v = leggi(Modello::Nova7Gen2, Sidetone, &[&[0xb0, 0, 0x64, 1], &[0x20, 7, 1, 1]]);
        assert_eq!(v, Ok(Valore::Numero(43)));
        let mut r = [0u8; 64];
        (r[0], r[62]) = (0x20, 10);
        assert_eq!(leggi(Modello::Nova5, Sidetone, &[&r]), Ok(Valore::Numero(128)));
        assert!(leggi(Modello::Nova5, Sidetone, &[&[0x20, 0]]).is_err());
    }

    #[test]
    fn equalizzatori() {
        let s = invia(Modello::Nova5, Comando::PresetEqualizzatore(1));
        assert_eq!(s[0][..14], [0, 0x33, 32, 0, 4, 27, 0x86, 5, 64, 0, 1, 31, 0x86, 5]);
        let s = invia(Modello::Nova3P, Comando::Equalizzatore(vec![-1.0; 10]));
        assert_eq!(s[0][..8], [0, 0x33, 32, 0, 1, 246, 0x86, 5]);
        let s = invia(Modello::Nova7Percentuale, Comando::Equalizzatore(vec![10.0; 10]));
        assert_eq!(s, [atteso(&[0, 0x33, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30], 64)]);
        let s = invia(Modello::Arctis7Plus, Comando::PresetEqualizzatore(1));
        assert_eq!(s[0][..5], [0, 0x33, 0x1f, 0x20, 0x1a]);
    }

    #[test]
    fn parametrico_completa_le_bande() {
        let banda = BandaParametrica { frequenza: 1000.0, guadagno: 2.0, q: 1.414, tipo: TipoFiltro::LowShelf };
        let s = invia(Modello::Nova3P, Comando::EqualizzatoreParametrico(vec![banda]));
        assert_eq!(s[0][..14], [0, 0x33, 0xe8, 3, 4, 20, 0x86, 5, 0x21, 0x4e, 1, 0, 0x86, 5]);
        let notch = BandaParametrica { tipo: TipoFiltro::Notch, ..banda };
        let esito =
            Nova(Modello::Nova5).scrivi(&mut HidFinto::default(), &Comando::EqualizzatoreParametrico(vec![notch]));
        assert!(matches!(esito, Err(Errore::ValoreNonValido(_))));
    }

    #[test]
    fn batterie() {
        use Modello::*;
        let b = |m, r: &[u8]| leggi(m, Batteria, &[r]).unwrap();
        assert_eq!(b(Arctis7Plus, &[0, 0, 2, 0]), batteria(50, false));
        assert_eq!(b(Arctis7Plus, &[0, 1]), non_disponibile());
        assert_eq!(b(Nova5, &[0, 3, 0, 77, 1]), batteria(77, true));
        assert_eq!(b(Nova3P, &[0, 2]), non_disponibile());
        assert_eq!(b(Nova7Discreta, &[0, 0, 4, 3]), batteria(100, false));
        assert_eq!(b(Nova7Percentuale, &[0, 0, 42, 1]), batteria(42, true));
        assert_eq!(b(Nova7Gen2, &[0, 0, 42, 0]), non_disponibile());
        assert_eq!(b(Gamebuds, &[0, 0, 0, 3, 3, 80, 60]), batteria(60, false));
        assert_eq!(b(Gamebuds, &[0, 0, 0, 2, 2, 80, 60]), non_disponibile());
        let mut r = [0u8; 16];
        (r[0], r[1], r[6], r[15]) = (1, 0xb0, 90, 8);
        assert_eq!(leggi(ProOmni, Batteria, &[&[7, 0x25], &r]), Ok(batteria(90, false)));
    }
}
