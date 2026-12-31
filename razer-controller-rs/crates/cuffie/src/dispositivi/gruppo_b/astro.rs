//! Basi ASTRO A50 (Gen 4 e Gen 5).

use super::*;
use crate::dispositivi::{Driver, Interfaccia};
use crate::hid::Hid;

const ATTESA_MS: i32 = 5000;

fn chatmix(livello: i32) -> Valore {
    Valore::Numero(livello)
}

// --- Gen 5: report 0x02, `02 0c LEN 00 CMD HANDLE payload` ---

const G5_VOLUME: u8 = 0x08;
const G5_BATTERIA: u8 = 0x06;
const G5_SIDETONE: u8 = 0x09;
const G5_CHATMIX: u8 = 0x0a;
const G5_EQ: u8 = 0x0d;
const G5_LUCI: u8 = 0x0f;
const G5_RUMORE: u8 = 0x14;

fn g5_trama(cmd: u8, handle: u8, dati: &[u8]) -> Vec<u8> {
    let mut t = riempi(64, &[0x02, 0x0c, 3 + dati.len() as u8, 0x00, cmd, handle]);
    t[6..6 + dati.len()].copy_from_slice(dati);
    t
}

/// Legge un valore, ignorando notifiche e conferme senza dati.
fn g5_leggi(hid: &mut dyn Hid, cmd: u8, handle: u8) -> Esito<[u8; 64]> {
    hid.scrivi(&g5_trama(cmd, handle, &[]))?;
    for _ in 0..8 {
        let mut r = [0u8; 64];
        hid.leggi(&mut r, ATTESA_MS)?;
        if r[0] == 0x02 && r[1] == 0x0c && r[4] == cmd && r[2] > 3 {
            return Ok(r);
        }
    }
    Err(Errore::Timeout)
}

struct Gen5;

impl Driver for Gen5 {
    fn nome(&self) -> &'static str {
        "Logitech ASTRO A50 Gen 5"
    }
    fn vendor_id(&self) -> u16 {
        0x046d
    }
    fn product_ids(&self) -> &'static [u16] {
        &[0x0b1c]
    }
    fn capacita(&self) -> &'static [Capacita] {
        use Capacita::*;
        &[
            Batteria,
            Chatmix,
            Sidetone,
            Luci,
            EqualizzatoreParametrico,
            FiltroRumore,
            VolumeCuffia,
        ]
    }
    fn leggibili(&self) -> &'static [Capacita] {
        &[Capacita::VolumeCuffia]
    }
    fn interfaccia(&self, _capacita: Capacita) -> Interfaccia {
        itf(0xff32, 0x74, 8)
    }
    fn info_parametrico(&self) -> Option<InfoParametrico> {
        Some(InfoParametrico {
            bande: 10,
            guadagno_base: 0.0,
            guadagno_passo: 0.05,
            guadagno_min: -6.0,
            guadagno_max: 6.0,
            q_min: 0.031,
            q_max: 7.969,
            freq_min: 20.0,
            freq_max: 20000.0,
            filtri: vec![TipoFiltro::Peaking],
        })
    }
    fn livelli_filtro_rumore(&self) -> u8 {
        3
    }
    fn leggi(&self, hid: &mut dyn Hid, capacita: Capacita) -> Esito<Valore> {
        match capacita {
            Capacita::Batteria => {
                let r = g5_leggi(hid, G5_BATTERIA, 0x0c)?;
                Ok(batteria(r[6], r[8] != 0))
            }
            Capacita::Chatmix => {
                // 0 = solo chat, 12 = solo gioco.
                let r = g5_leggi(hid, G5_CHATMIX, 0x0c)?;
                Ok(chatmix(mappa(r[6].into(), 0, 12, 128, 0)))
            }
            Capacita::VolumeCuffia => {
                let r = g5_leggi(hid, G5_VOLUME, 0x0c)?;
                if r[2] < 6 || r[8] >= 22 {
                    return Err(protocollo("risposta del volume non valida"));
                }
                Ok(Valore::Numero(da_discreto(r[8], 22).into()))
            }
            _ => Err(Errore::NonSupportato),
        }
    }
    fn scrivi(&self, hid: &mut dyn Hid, comando: &Comando) -> Esito<()> {
        let trama = match comando {
            &Comando::Sidetone(l) => {
                let v = mappa(entro_128(l)?.into(), 0, 128, 0, 6) as u8;
                g5_trama(G5_SIDETONE, 0x1c, &[0x01, 0xff, v])
            }
            &Comando::Luci(accese) => g5_trama(G5_LUCI, 0x1c, &[if accese { 100 } else { 0 }]),
            &Comando::FiltroRumore(l) => {
                // Spento, Night, Tournament.
                let v = [0x00, 0x01, 0x04][usize::from(massimo(l, 2)?)];
                g5_trama(G5_RUMORE, 0x2d, &[v])
            }
            &Comando::VolumeCuffia(v) => {
                g5_trama(G5_VOLUME, 0x1b, &[0xff, discreto(entro_128(v)?, 22)])
            }
            Comando::EqualizzatoreParametrico(bande) => {
                if bande.len() != 10 {
                    return Err(non_valido("servono 10 bande"));
                }
                // Destinazione: cuffia; poi [freq BE][Q LE][guadagno].
                let mut dati = vec![0x01, 0x03, 0x00];
                for b in bande {
                    if b.tipo != TipoFiltro::Peaking
                        || !(20.0..=20000.0).contains(&b.frequenza)
                        || !(-6.0..=6.0).contains(&b.guadagno)
                        || !(0.031..=7.969).contains(&b.q)
                    {
                        return Err(non_valido("banda parametrica fuori intervallo"));
                    }
                    dati.extend((b.frequenza.round() as u16).to_be_bytes());
                    dati.extend(((b.q * 32.0).round().max(1.0) as u16).to_le_bytes());
                    dati.push((120.0 + b.guadagno * 20.0).round().clamp(0.0, 240.0) as u8);
                }
                g5_trama(G5_EQ, 0x2c, &dati)
            }
            _ => return Err(Errore::NonSupportato),
        };
        hid.scrivi(&trama)
    }
}

// --- Gen 4: `02 CMD [LEN payload]`, una risposta per richiesta ---

const STATO_CUFFIA: u8 = 0x54;
const IMPOSTA_CURSORE: u8 = 0x62;
const IMPOSTA_GUADAGNI: u8 = 0x63;
const IMPOSTA_GATE: u8 = 0x64;
const IMPOSTA_PRESET: u8 = 0x67;
const LEGGI_CURSORE: u8 = 0x68;
const LEGGI_PRESET: u8 = 0x6c;
const IMPOSTA_BANDA: u8 = 0x6f;
const LEGGI_BILANCIAMENTO: u8 = 0x72;
const LEGGI_BATTERIA: u8 = 0x7c;

const CURSORE_MIC: u8 = 0x04;
const CURSORE_SIDETONE: u8 = 0x05;

/// Esito 0x02 (con dati) o 0x00 (accettato senza dati).
struct Risposta {
    con_dati: bool,
    r: [u8; 64],
}

impl Risposta {
    /// Byte `i` del contenuto.
    fn dato(&self, i: usize) -> u8 {
        self.r[3 + i]
    }
    /// Le scritture confermate con dati devono ripetere quanto inviato.
    fn verifica_eco(&self, attesi: &[(usize, u8)]) -> Esito<()> {
        if self.con_dati && attesi.iter().any(|&(i, v)| self.dato(i) != v) {
            return Err(protocollo("la base non ha confermato la scrittura"));
        }
        Ok(())
    }
}

fn g4_trama(cmd: u8, dati: &[u8]) -> Vec<u8> {
    let mut t = riempi(64, &[0x02, cmd]);
    if !dati.is_empty() {
        t[2] = dati.len() as u8;
        t[3..3 + dati.len()].copy_from_slice(dati);
    }
    t
}

fn g4(hid: &mut dyn Hid, cmd: u8, dati: &[u8], servono_dati: bool) -> Esito<Risposta> {
    hid.scrivi(&g4_trama(cmd, dati))?;
    let mut r = [0u8; 64];
    if hid.leggi(&mut r, ATTESA_MS)? != 64 {
        return Err(protocollo("risposta incompleta dalla base"));
    }
    if r[0] != 0x02 {
        return Err(protocollo("report inatteso dalla base"));
    }
    match r[1] {
        0x02 => Ok(Risposta { con_dati: true, r }),
        0x00 if !servono_dati => Ok(Risposta { con_dati: false, r }),
        0x00 => Err(protocollo("la base non ha restituito dati")),
        0x01 => {
            let nome: String = r[7..]
                .iter()
                .take_while(|&&b| b != 0)
                .map(|&b| {
                    if b.is_ascii_graphic() || b == b' ' {
                        b as char
                    } else {
                        '?'
                    }
                })
                .collect();
            Err(Errore::Protocollo(format!(
                "{nome} (codice 0x{:02x})",
                r[3]
            )))
        }
        _ => Err(protocollo("esito sconosciuto dalla base")),
    }
}

/// La base ha un collegamento radio attivo con la cuffia.
fn collegata(hid: &mut dyn Hid) -> Esito<bool> {
    Ok(g4(hid, STATO_CUFFIA, &[], true)?.dato(0) & 0x02 != 0)
}

/// Preset attivo come numerato dalla base (1..=3).
fn preset_attivo(hid: &mut dyn Hid) -> Esito<u8> {
    let p = g4(hid, LEGGI_PRESET, &[], true)?.dato(0);
    if !(1..=3).contains(&p) {
        return Err(protocollo("preset attivo fuori intervallo"));
    }
    Ok(p)
}

fn guadagno_valido(g: f32) -> bool {
    (-7.0..=7.0).contains(&g)
}

fn scrivi_guadagni(hid: &mut dyn Hid, preset: u8, guadagni: &[f32]) -> Esito<()> {
    let mut dati = vec![preset];
    dati.extend(guadagni.iter().map(|g| (g.round() as i32 + 12) as u8));
    g4(hid, IMPOSTA_GUADAGNI, &dati, false)?.verifica_eco(&[(0, IMPOSTA_GUADAGNI), (1, preset)])
}

fn cursore(hid: &mut dyn Hid, quale: u8, livello: u8) -> Esito<()> {
    let v = mappa(entro_128(livello)?.into(), 0, 128, 0, 100) as u8;
    g4(hid, IMPOSTA_CURSORE, &[quale, v], false)?.verifica_eco(&[(1, quale)])
}

struct Gen4;

impl Driver for Gen4 {
    fn nome(&self) -> &'static str {
        "Logitech ASTRO A50 Gen 4"
    }
    fn vendor_id(&self) -> u16 {
        0x9886
    }
    fn product_ids(&self) -> &'static [u16] {
        &[0x002c]
    }
    fn capacita(&self) -> &'static [Capacita] {
        use Capacita::*;
        &[
            Batteria,
            Chatmix,
            Sidetone,
            VolumeMicrofono,
            FiltroRumore,
            PresetEqualizzatore,
            Equalizzatore,
            EqualizzatoreParametrico,
        ]
    }
    fn leggibili(&self) -> &'static [Capacita] {
        &[Capacita::Sidetone]
    }
    fn interfaccia(&self, _capacita: Capacita) -> Interfaccia {
        itf(0xff32, 0x74, 6)
    }
    fn info_equalizzatore(&self) -> Option<InfoEqualizzatore> {
        Some(InfoEqualizzatore {
            bande: 5,
            base: 0.0,
            passo: 1.0,
            min: -7.0,
            max: 7.0,
        })
    }
    fn info_parametrico(&self) -> Option<InfoParametrico> {
        Some(InfoParametrico {
            bande: 5,
            guadagno_base: 0.0,
            guadagno_passo: 1.0,
            guadagno_min: -7.0,
            guadagno_max: 7.0,
            q_min: 4096.0 / 12288.0,
            q_max: 4096.0 / 409.0,
            freq_min: 80.0,
            freq_max: 15000.0,
            filtri: vec![
                TipoFiltro::LowShelf,
                TipoFiltro::Peaking,
                TipoFiltro::HighShelf,
            ],
        })
    }
    fn numero_preset(&self) -> u8 {
        3
    }
    fn livelli_filtro_rumore(&self) -> u8 {
        3
    }
    fn leggi(&self, hid: &mut dyn Hid, capacita: Capacita) -> Esito<Valore> {
        match capacita {
            Capacita::Batteria => {
                // Spenta, la base continuerebbe a dare l'ultimo livello.
                if !collegata(hid)? {
                    return Ok(non_disponibile());
                }
                let v = g4(hid, LEGGI_BATTERIA, &[], true)?.dato(0);
                Ok(batteria(v & 0x7f, v & 0x80 != 0))
            }
            Capacita::Chatmix => {
                if !collegata(hid)? {
                    return Err(Errore::Timeout);
                }
                // 0 = solo voce, 255 = solo gioco; il centro fisico vale 130.
                let v = g4(hid, LEGGI_BILANCIAMENTO, &[], true)?.dato(0);
                Ok(chatmix(match v {
                    125..=130 => 64,
                    _ => mappa(v.into(), 0, 255, 128, 0),
                }))
            }
            Capacita::Sidetone => {
                let r = g4(hid, LEGGI_CURSORE, &[CURSORE_SIDETONE], true)?;
                if r.dato(0) != LEGGI_CURSORE || r.dato(1) != CURSORE_SIDETONE {
                    return Err(protocollo("risposta del cursore inattesa"));
                }
                Ok(Valore::Numero(mappa(r.dato(2).into(), 0, 100, 0, 128)))
            }
            _ => Err(Errore::NonSupportato),
        }
    }
    fn scrivi(&self, hid: &mut dyn Hid, comando: &Comando) -> Esito<()> {
        match comando {
            &Comando::Sidetone(l) => cursore(hid, CURSORE_SIDETONE, l),
            &Comando::VolumeMicrofono(v) => cursore(hid, CURSORE_MIC, v),
            &Comando::FiltroRumore(l) => {
                // Streaming, Night, Tournament.
                let modo = [0x00, 0x01, 0x03][usize::from(massimo(l, 2)?)];
                g4(hid, IMPOSTA_GATE, &[modo], false)?.verifica_eco(&[(0, modo)])
            }
            &Comando::PresetEqualizzatore(p) => {
                let preset = massimo(p, 2)? + 1;
                g4(hid, IMPOSTA_PRESET, &[preset], false)?.verifica_eco(&[(1, preset)])?;
                // La lettura si aggiorna dopo qualche centinaio di ms.
                for _ in 0..8 {
                    hid.attendi(200);
                    if preset_attivo(hid)? == preset {
                        return Ok(());
                    }
                }
                Err(protocollo("cambio di preset non confermato"))
            }
            Comando::Equalizzatore(guadagni) => {
                if guadagni.len() != 5 || !guadagni.iter().all(|&g| guadagno_valido(g)) {
                    return Err(non_valido("servono 5 guadagni tra -7 e +7 dB"));
                }
                let preset = preset_attivo(hid)?;
                scrivi_guadagni(hid, preset, guadagni)
            }
            Comando::EqualizzatoreParametrico(bande) => {
                if bande.len() != 5 {
                    return Err(non_valido("servono 5 bande"));
                }
                for (i, b) in bande.iter().enumerate() {
                    let tipo = match i {
                        0 => TipoFiltro::LowShelf,
                        4 => TipoFiltro::HighShelf,
                        _ => TipoFiltro::Peaking,
                    };
                    let q_valido = tipo != TipoFiltro::Peaking
                        || (4096.0 / 12288.0..=4096.0 / 409.0).contains(&b.q);
                    if b.tipo != tipo
                        || !(80.0..=15000.0).contains(&b.frequenza)
                        || !guadagno_valido(b.guadagno)
                        || !q_valido
                    {
                        return Err(non_valido(
                            "bande: lowshelf, 3 peaking, highshelf, 80-15000 Hz, ±7 dB",
                        ));
                    }
                }
                let preset = preset_attivo(hid)?;
                for (i, b) in bande.iter().enumerate() {
                    // Larghezza di banda = 4096/Q; zero per gli shelf.
                    let bw = match b.tipo {
                        TipoFiltro::Peaking => (4096.0 / b.q).round().clamp(409.0, 12288.0) as u16,
                        _ => 0,
                    };
                    let [bl, bh] = bw.to_le_bytes();
                    let [fl, fh] = (b.frequenza.round() as u16).to_le_bytes();
                    let dati = [preset, i as u8 + 1, bl, bh, fl, fh];
                    g4(hid, IMPOSTA_BANDA, &dati, false)?.verifica_eco(&[(0, IMPOSTA_BANDA)])?;
                }
                let guadagni: Vec<f32> = bande.iter().map(|b| b.guadagno).collect();
                scrivi_guadagni(hid, preset, &guadagni)
            }
            _ => Err(Errore::NonSupportato),
        }
    }
}

pub fn driver() -> Vec<Box<dyn Driver>> {
    vec![Box::new(Gen5), Box::new(Gen4)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hid::HidFinto;

    #[test]
    fn gen5_scritture_e_letture() {
        let mut hid = HidFinto::default();
        Gen5.scrivi(&mut hid, &Comando::Sidetone(128)).unwrap();
        Gen5.scrivi(&mut hid, &Comando::VolumeCuffia(36)).unwrap();
        assert_eq!(
            hid.scritti[0],
            riempi(64, &[2, 0x0c, 6, 0, 9, 0x1c, 1, 0xff, 6])
        );
        assert_eq!(
            hid.scritti[1],
            riempi(64, &[2, 0x0c, 5, 0, 8, 0x1b, 0xff, 7])
        );

        let leggi = |r: &[u8], c| Gen5.leggi(&mut HidFinto::con_risposte(&[r]), c).unwrap();
        assert_eq!(
            leggi(&[2, 0x0c, 6, 0, 6, 0, 80, 80, 0], Capacita::Batteria),
            batteria(80, false)
        );
        assert_eq!(
            leggi(&[2, 0x0c, 6, 0, 6, 0, 80, 80, 1], Capacita::Batteria),
            batteria(80, true)
        );
        assert_eq!(
            leggi(&[2, 0x0c, 4, 0, 0x0a, 0x0c, 5], Capacita::Chatmix),
            Valore::Numero(75)
        );
        assert_eq!(
            leggi(
                &[2, 0x0c, 6, 0, 8, 0x0c, 0x0b, 0, 7],
                Capacita::VolumeCuffia
            ),
            Valore::Numero(37)
        );
    }

    fn risposta(esito: u8, dati: &[u8]) -> Vec<u8> {
        let mut r = riempi(64, &[2, esito, dati.len() as u8]);
        r[3..3 + dati.len()].copy_from_slice(dati);
        r
    }

    #[test]
    fn gen4_batteria() {
        let leggi = |risposte: &[&[u8]]| {
            Gen4.leggi(&mut HidFinto::con_risposte(risposte), Capacita::Batteria)
        };
        let su = risposta(2, &[0x02]);
        assert_eq!(leggi(&[&su, &risposta(2, &[50])]), Ok(batteria(50, false)));
        assert_eq!(
            leggi(&[&su, &risposta(2, &[0x80 | 70])]),
            Ok(batteria(70, true))
        );
        assert_eq!(leggi(&[&risposta(2, &[0x01])]), Ok(non_disponibile()));
    }

    #[test]
    fn gen4_cursore_e_preset() {
        let ok = risposta(2, &[0x62, 0x05]);
        let mut hid = HidFinto::con_risposte(&[&ok]);
        Gen4.scrivi(&mut hid, &Comando::Sidetone(64)).unwrap();
        assert_eq!(hid.scritti[0], riempi(64, &[2, 0x62, 2, 5, 50]));

        let mut hid = HidFinto::con_risposte(&[
            &risposta(2, &[0x67, 2]),
            &risposta(2, &[1]),
            &risposta(2, &[2]),
        ]);
        Gen4.scrivi(&mut hid, &Comando::PresetEqualizzatore(1))
            .unwrap();
        assert_eq!(hid.scritti.len(), 3);
        assert_eq!(hid.scritti[1], riempi(64, &[2, 0x6c]));
    }
}
