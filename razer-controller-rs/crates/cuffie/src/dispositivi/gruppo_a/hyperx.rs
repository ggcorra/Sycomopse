//! HyperX (Kingston e HP).

use super::*;
use std::time::{Duration, Instant};
use Capacita::*;

const KINGSTON: u16 = 0x0951;
const HP: u16 = 0x03f0;

#[derive(Clone, Copy, PartialEq)]
enum Modello {
    Cloud2,
    Cloud2Kingston,
    Cloud3,
    Cloud3S,
    Flight,
    Alpha,
    AlphaS,
    Alpha2,
}

struct HyperX(Modello);

pub fn driver() -> Vec<Box<dyn Driver>> {
    use Modello::*;
    [Cloud2, Cloud2Kingston, Cloud3, Cloud3S, Flight, Alpha, AlphaS, Alpha2]
        .into_iter()
        .map(|m| Box::new(HyperX(m)) as Box<dyn Driver>)
        .collect()
}

/// Cloud II Wireless (HP): richiesta da 52 byte, risposta da 20.
fn cloud2(hid: &mut dyn Hid, comando: u8, valore: Option<u8>) -> Esito<Vec<u8>> {
    hid.scrivi(&riempi(&[0x06, 0xff, 0xbb, comando, valore.unwrap_or(0)], 52))?;
    hid.attendi(100);
    let (r, letti) = ricevi(hid, 20, 1000)?;
    if letti != 20 || r[..4] != [0x06, 0xff, 0xbb, comando] {
        return protocollo("risposta non valida");
    }
    if valore.is_some_and(|v| r[4] != v) {
        return protocollo("il valore nella risposta non corrisponde");
    }
    Ok(r)
}

/// Cloud II Wireless (Kingston): scrive il comando da 62 byte.
fn kingston_invia(hid: &mut dyn Hid, comando: u8, valore: u8) -> Esito<()> {
    // Lettura preliminare, di cui si ignora l'esito.
    let mut preliminare = [0u8; 64];
    preliminare[0] = 0x06;
    let _ = hid.leggi_input(&mut preliminare);
    hid.scrivi(&riempi(
        &[0x06, 0x00, 0x02, 0x00, 0x9a, 0x00, 0x00, 0x68, 0x4a, 0x8e, 0x0a, 0x00, 0x00, 0x00, 0xbb, comando, valore],
        62,
    ))
}

fn kingston(hid: &mut dyn Hid, comando: u8, valore: u8) -> Esito<Vec<u8>> {
    kingston_invia(hid, comando, valore)?;
    hid.attendi(100);
    let (r, _) = ricevi(hid, 64, 1000)?;
    if r[0] != 0x0b || r[2] != 0xbb || r[3] != comando {
        return protocollo("risposta non valida");
    }
    Ok(r)
}

fn richiesta_3s(opcode: u8, parametri: &[u8]) -> Vec<u8> {
    let mut r = vec![0x0c, 0x02, 0x03, 0x00, 0x00, opcode];
    r.extend_from_slice(parametri);
    riempi(&r, 64)
}

/// Interrogazione del Cloud III S: salta i report che non la riguardano.
fn interroga_3s(hid: &mut dyn Hid, opcode: u8, dimensione: usize) -> Esito<Vec<u8>> {
    let mut richiesta = richiesta_3s(opcode, &[]);
    richiesta[3] = 0x01;
    hid.scrivi(&richiesta)?;
    let scadenza = Instant::now() + Duration::from_millis(1000);
    loop {
        let resta = scadenza.saturating_duration_since(Instant::now()).as_millis() as i32;
        if resta == 0 {
            return Err(Errore::Timeout);
        }
        let (r, letti) = ricevi(hid, 64, resta)?;
        if letti >= 6 + dimensione && r[0] == 0x0c && r[3] == 0x01 && r[5] == opcode {
            return Ok(r);
        }
    }
}

/// Interrogazione della base del Cloud Alpha 2. `risposta` 0 = solo conferma.
fn interroga_alpha2(hid: &mut dyn Hid, richiesta: &[u8], risposta: u8) -> Esito<Vec<u8>> {
    let richiesta = riempi(richiesta, 64);
    let (cmd, sub) = (richiesta[0], richiesta[1]);
    hid.scrivi(&richiesta)?;
    let scadenza = Instant::now() + Duration::from_millis(1000);
    loop {
        let resta = scadenza.saturating_duration_since(Instant::now()).as_millis() as i32;
        if resta == 0 {
            return Err(Errore::Timeout);
        }
        let (r, _) = ricevi(hid, 64, resta)?;
        let nostra = r[0] == 0xff && r[14] == cmd && r[15] == sub;
        if nostra && r[1] == 0x02 {
            return protocollo("la base ha rifiutato la richiesta");
        }
        let arrivata = if risposta == 0 { nostra && r[1] == 0x01 } else { r[0] == risposta && r[1] == sub };
        if arrivata {
            return Ok(r);
        }
    }
}

/// Blocco di 12 byte delle impostazioni audio del Cloud Alpha 2.
fn blocco_alpha2(hid: &mut dyn Hid) -> Esito<[u8; 12]> {
    let r = interroga_alpha2(hid, &[0x60, 0x02], 0x61)?;
    let mut blocco = [0u8; 12];
    blocco.copy_from_slice(&r[4..16]);
    if blocco[4] > 1 || blocco[5] > 20 || !(1..=3).contains(&blocco[11]) {
        return protocollo("impostazioni audio inattese");
    }
    Ok(blocco)
}

fn scrivi_alpha2(hid: &mut dyn Hid, blocco: &[u8; 12]) -> Esito<()> {
    let mut richiesta = vec![0x60, 0x01];
    richiesta.extend_from_slice(blocco);
    interroga_alpha2(hid, &richiesta, 0).map(|_| ())
}

/// Comando/stato del Cloud Alpha S, con risposta letta come input report.
fn alpha_s(hid: &mut dyn Hid, parametro: u8) -> Esito<Vec<u8>> {
    hid.scrivi(&riempi(&[0x06, 0, 0x01, 0, 0x9b, 0, 0, 0x68, 0x4a, 0x8e, parametro], 62))?;
    hid.attendi(100);
    let mut r = vec![0u8; 62];
    r[0] = 0x06;
    let letti = hid.leggi_input(&mut r)?;
    if letti < 22 || r[0] != 0x06 || r[4] != 0x9b || r[5] & 0x80 == 0 {
        return protocollo("risposta inattesa dal Cloud Alpha S");
    }
    Ok(r)
}

/// Attenuazione in dB (Q8.8) convertita in passi del bilanciamento.
fn passo_alpha_s(r: &[u8], i: usize) -> i32 {
    let db = f32::from(i16::from_be_bytes([r[i], r[i + 1]])) / 256.0;
    [-40.0, -30.0, -20.0, -14.0, -10.0, -6.0, -3.0, -1.0]
        .iter()
        .position(|&soglia| db < soglia)
        .map_or(0, |p| p as i32 - 8)
}

/// Curva tensione/percentuale del Cloud Flight.
fn stima_flight(tensione: u16) -> i32 {
    let v = f64::from(tensione);
    let livello = if tensione <= 3648 {
        0.00125 * f64::from(tensione)
    } else if tensione > 3975 {
        100.0
    } else {
        0.00000002547505 * v.powi(4) - 0.0003900299 * v.powi(3) + 2.238321 * v.powi(2) - 5706.256 * v + 5452299.0
    };
    (livello as f32).round() as i32
}

/// Comando del Cloud Alpha Wireless (31 byte).
fn alpha(hid: &mut dyn Hid, codice: u8, valore: u8) -> Esito<()> {
    hid.scrivi(&riempi(&[0x21, 0xbb, codice, valore], 31))
}

impl HyperX {
    fn batteria(&self, hid: &mut dyn Hid) -> Esito<Valore> {
        match self.0 {
            Modello::Cloud2 => {
                let livello = cloud2(hid, 0x02, None)?;
                let carica = cloud2(hid, 0x03, None)?;
                Ok(batteria(livello[7].into(), carica[4] == 1))
            }
            Modello::Cloud2Kingston => {
                let livello = kingston(hid, 0x02, 0)?;
                let carica = kingston(hid, 0x03, 0)?;
                Ok(batteria(livello[7].into(), carica[4] == 1))
            }
            Modello::Cloud3S => {
                if interroga_3s(hid, 0x02, 1)?[6] != 0x02 {
                    return Ok(non_disponibile());
                }
                let livello = interroga_3s(hid, 0x06, 3)?[6];
                if livello > 100 {
                    return Ok(non_disponibile());
                }
                let carica = interroga_3s(hid, 0x48, 1)?[6] == 0x01;
                Ok(batteria(livello.into(), carica))
            }
            Modello::Flight => {
                hid.scrivi(&riempi(&[0x21, 0xff, 0x05], 20))?;
                let (r, letti) = ricevi(hid, 20, 2000)?;
                if letti != 15 && letti != 20 {
                    return protocollo("lunghezza della risposta inattesa");
                }
                let tensione = u16::from_be_bytes([r[3], r[4]]);
                if tensione > 0x100b {
                    Ok(Valore::Batteria(crate::modello::Batteria { livello: None, stato: StatoBatteria::InCarica }))
                } else {
                    Ok(batteria(stima_flight(tensione), false))
                }
            }
            Modello::Alpha => {
                let chiedi = |hid: &mut dyn Hid, codice| -> Esito<u8> {
                    alpha(hid, codice, 0)?;
                    Ok(ricevi(hid, 31, 2000)?.0[3])
                };
                if chiedi(hid, 0x03)? == 0x01 {
                    return Ok(non_disponibile());
                }
                if chiedi(hid, 0x0c)? == 0x01 {
                    return Ok(Valore::Batteria(crate::modello::Batteria {
                        livello: None,
                        stato: StatoBatteria::InCarica,
                    }));
                }
                Ok(batteria(chiedi(hid, 0x0b)?.into(), false))
            }
            Modello::Alpha2 => {
                if interroga_alpha2(hid, &[0x52, 0x01], 0x53)?[2] == 0 {
                    return Ok(non_disponibile());
                }
                let r = interroga_alpha2(hid, &[0x50, 0x02], 0x51)?;
                if r[2] > 100 {
                    return protocollo("livello batteria fuori intervallo");
                }
                Ok(batteria(r[2].into(), r[3] == 0x01))
            }
            _ => Err(Errore::NonSupportato),
        }
    }

    fn sidetone(&self, hid: &mut dyn Hid, livello: u8) -> Esito<()> {
        let on = u8::from(massimo(livello, 128)? > 0);
        match self.0 {
            Modello::Cloud2Kingston => kingston_invia(hid, 0x19, on),
            Modello::Cloud3 => hid.invia_feature(&riempi(&[0x20, 0x86, on], 62)),
            Modello::Cloud3S => hid.scrivi(&richiesta_3s(0x0d, &[on])),
            Modello::Alpha => {
                alpha(hid, 0x10, on)?;
                if on == 1 {
                    alpha(hid, 0x11, livello)?;
                }
                Ok(())
            }
            Modello::AlphaS => {
                // Il comando inverte lo stato: si invia solo se serve.
                let acceso = alpha_s(hid, 0x09)?[14] & 0x01 != 0;
                if acceso != (on == 1) {
                    alpha_s(hid, 0x07)?;
                }
                Ok(())
            }
            Modello::Alpha2 => {
                let mut blocco = blocco_alpha2(hid)?;
                blocco[4] = on;
                if on == 1 {
                    blocco[5] = mappa(livello.into(), 0, 128, 0, 20).max(1) as u8;
                }
                scrivi_alpha2(hid, &blocco)
            }
            _ => Err(Errore::NonSupportato),
        }
    }

    fn inattivita(&self, hid: &mut dyn Hid, minuti: u8) -> Esito<()> {
        match self.0 {
            Modello::Cloud2 => cloud2(hid, 0x22, Some(minuti)).map(|_| ()),
            Modello::Cloud2Kingston => kingston(hid, 0x18, minuti.min(30)).map(|_| ()),
            Modello::Cloud3S => {
                let secondi = match massimo(minuti, 90)? {
                    0 => 0x7ac0, // mai
                    m => u16::from(m) * 60,
                };
                hid.scrivi(&richiesta_3s(0x4a, &secondi.to_be_bytes()))
            }
            Modello::Alpha => alpha(hid, 0x12, minuti),
            _ => Err(Errore::NonSupportato),
        }
    }
}

impl Driver for HyperX {
    fn nome(&self) -> &'static str {
        use Modello::*;
        match self.0 {
            Cloud2 => "HyperX Cloud II Wireless",
            Cloud2Kingston => "HyperX Cloud II Wireless (Kingston)",
            Cloud3 => "HyperX Cloud 3",
            Cloud3S => "HyperX Cloud III S Wireless",
            Flight => "HyperX Cloud Flight Wireless",
            Alpha => "HyperX Cloud Alpha Wireless",
            AlphaS => "HyperX Cloud Alpha S",
            Alpha2 => "HyperX Cloud Alpha 2 Wireless",
        }
    }
    fn vendor_id(&self) -> u16 {
        use Modello::*;
        match self.0 {
            Cloud2Kingston | Flight | AlphaS => KINGSTON,
            _ => HP,
        }
    }
    fn product_ids(&self) -> &'static [u16] {
        use Modello::*;
        match self.0 {
            Cloud2 => &[0x0696, 0x018b],
            Cloud2Kingston => &[0x1718],
            Cloud3 => &[0x089d, 0x03cc],
            Cloud3S => &[0x02cc],
            Flight => &[0x16c4, 0x1723],
            Alpha => &[0x098d],
            AlphaS => &[0x16ed],
            Alpha2 => &[0x08be],
        }
    }
    fn capacita(&self) -> &'static [Capacita] {
        use Modello::*;
        match self.0 {
            Cloud2 => &[Batteria, TempoInattivita],
            Cloud2Kingston => &[Batteria, Sidetone, TempoInattivita],
            Cloud3 => &[Sidetone],
            Cloud3S => &[Batteria, Sidetone, TempoInattivita, Equalizzatore],
            Flight => &[Batteria],
            Alpha => &[Batteria, TempoInattivita, Sidetone, MessaggiVocali],
            AlphaS => &[Sidetone, Chatmix, MicrofonoMuto],
            Alpha2 => &[Batteria, Sidetone, Chatmix, PresetEqualizzatore],
        }
    }
    fn leggibili(&self) -> &'static [Capacita] {
        match self.0 {
            Modello::AlphaS | Modello::Alpha2 => &[Sidetone],
            _ => &[],
        }
    }
    fn interfaccia(&self, _capacita: Capacita) -> Interfaccia {
        match self.0 {
            Modello::Cloud2 => interfaccia(0xff90, 0x0303, 0),
            Modello::Cloud3S => interfaccia(0x01c0, 0x0001, 3),
            Modello::AlphaS => interfaccia(0xff13, 0x0001, 5),
            Modello::Alpha2 => interfaccia(0xff13, 0xff00, 2),
            _ => Interfaccia::default(),
        }
    }
    fn info_equalizzatore(&self) -> Option<InfoEqualizzatore> {
        (self.0 == Modello::Cloud3S).then(|| info_eq(10, 0.01, 12.0))
    }
    fn numero_preset(&self) -> u8 {
        if self.0 == Modello::Alpha2 {
            3
        } else {
            0
        }
    }
    fn minuti_inattivita(&self) -> &'static [u8] {
        if self.0 == Modello::Cloud2Kingston {
            &[0, 1, 5, 10, 15, 30]
        } else {
            &[0, 1, 5, 10, 15, 30, 45, 60, 75, 90]
        }
    }
    fn leggi(&self, hid: &mut dyn Hid, capacita: Capacita) -> Esito<Valore> {
        match (self.0, capacita) {
            (_, Batteria) => self.batteria(hid),
            (Modello::AlphaS, Sidetone) => {
                let on = alpha_s(hid, 0x09)?[14] & 0x01 != 0;
                Ok(Valore::Numero(if on { 128 } else { 0 }))
            }
            (Modello::AlphaS, MicrofonoMuto) => Ok(Valore::Attivo(alpha_s(hid, 0x09)?[14] & 0x02 != 0)),
            (Modello::AlphaS, Chatmix) => {
                let r = alpha_s(hid, 0x09)?;
                let (gioco, chat) = (passo_alpha_s(&r, 16), passo_alpha_s(&r, 20));
                Ok(Valore::Numero(64 - (gioco - chat) * 64 / 8))
            }
            (Modello::Alpha2, Sidetone) => {
                let b = blocco_alpha2(hid)?;
                let v = if b[4] != 0 { mappa(b[5].into(), 0, 20, 0, 128) } else { 0 };
                Ok(Valore::Numero(v))
            }
            (Modello::Alpha2, Chatmix) => {
                let passo = i32::from(blocco_alpha2(hid)?[8]) - 0x80;
                if !(-5..=5).contains(&passo) {
                    return protocollo("chatmix fuori intervallo");
                }
                Ok(Valore::Numero(64 + passo * 64 / 5))
            }
            _ => Err(Errore::NonSupportato),
        }
    }
    fn scrivi(&self, hid: &mut dyn Hid, comando: &Comando) -> Esito<()> {
        if !self.capacita().contains(&comando.capacita()) {
            return Err(Errore::NonSupportato);
        }
        match comando {
            Comando::Sidetone(l) => self.sidetone(hid, *l),
            Comando::TempoInattivita(m) => self.inattivita(hid, *m),
            Comando::MessaggiVocali(on) => alpha(hid, 0x13, u8::from(*on)),
            Comando::PresetEqualizzatore(p) => {
                let p = massimo(*p, 2)?;
                let mut blocco = blocco_alpha2(hid)?;
                blocco[11] = p + 1; // il dispositivo conta da 1
                scrivi_alpha2(hid, &blocco)
            }
            Comando::Equalizzatore(valori) => {
                controlla_bande(valori, 10, 12.0)?;
                for (i, g) in valori.iter().enumerate() {
                    let [alto, basso] = ((g * 100.0).round() as i16).to_be_bytes();
                    let mut richiesta = richiesta_3s(0x5f, &[i as u8, alto, basso]);
                    if i == 9 {
                        richiesta[9] = 0x01; // applica
                    }
                    hid.scrivi(&richiesta)?;
                }
                Ok(())
            }
            _ => Err(Errore::NonSupportato),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::prove::{atteso, Rispondi};
    use super::*;
    use crate::hid::HidFinto;

    fn invia(m: Modello, comando: Comando) -> Vec<Vec<u8>> {
        let mut hid = HidFinto::default();
        HyperX(m).scrivi(&mut hid, &comando).unwrap();
        hid.scritti
    }

    fn r20(inizio: &[u8]) -> Vec<u8> {
        atteso(inizio, 20)
    }

    #[test]
    fn cloud2_batteria() {
        let a = r20(&[6, 0xff, 0xbb, 2, 0, 0x0f, 0xa0, 80]);
        let b = r20(&[6, 0xff, 0xbb, 3, 1]);
        let mut hid = HidFinto::con_risposte(&[&a, &b]);
        assert_eq!(HyperX(Modello::Cloud2).leggi(&mut hid, Batteria), Ok(batteria(80, true)));
        assert_eq!(hid.scritti[0], atteso(&[6, 0xff, 0xbb, 2], 52));
    }

    #[test]
    fn kingston_sidetone_e_batteria() {
        let s = invia(Modello::Cloud2Kingston, Comando::Sidetone(1));
        assert_eq!(s[0].len(), 62);
        assert_eq!(s[0][14..17], [0xbb, 0x19, 1]);
        let a = atteso(&[0x0b, 0, 0xbb, 2, 0, 0, 0, 65], 64);
        let b = atteso(&[0x0b, 0, 0xbb, 3, 0], 64);
        let mut risposte = std::collections::VecDeque::from([a, b]);
        let mut hid = Rispondi::new(move |_| risposte.pop_front().into_iter().collect());
        // La lettura preliminare non trova nulla e viene ignorata.
        assert_eq!(HyperX(Modello::Cloud2Kingston).leggi(&mut hid, Batteria), Ok(batteria(65, false)));
    }

    #[test]
    fn cloud3_e_alpha() {
        let mut hid = HidFinto::default();
        HyperX(Modello::Cloud3).scrivi(&mut hid, &Comando::Sidetone(5)).unwrap();
        assert_eq!(hid.feature, [atteso(&[0x20, 0x86, 1], 62)]);
        let s = invia(Modello::Alpha, Comando::Sidetone(100));
        assert_eq!(s, [atteso(&[0x21, 0xbb, 0x10, 1], 31), atteso(&[0x21, 0xbb, 0x11, 100], 31)]);
        assert_eq!(invia(Modello::Alpha, Comando::MessaggiVocali(true)), [atteso(&[0x21, 0xbb, 0x13, 1], 31)]);
    }

    #[test]
    fn alpha_batteria() {
        let leggi = |r: &[&[u8]]| HyperX(Modello::Alpha).leggi(&mut HidFinto::con_risposte(r), Batteria).unwrap();
        assert_eq!(leggi(&[&[0x21, 0xbb, 3, 1]]), non_disponibile());
        assert_eq!(leggi(&[&[0, 0, 0, 2], &[0, 0, 0, 0], &[0, 0, 0, 73]]), batteria(73, false));
    }

    #[test]
    fn flight() {
        let leggi = |v: u16| {
            let [h, l] = v.to_be_bytes();
            let r = r20(&[0x21, 0xff, 5, h, l]);
            HyperX(Modello::Flight).leggi(&mut HidFinto::con_risposte(&[&r]), Batteria).unwrap()
        };
        assert_eq!(leggi(4000), batteria(100, false));
        assert_eq!(
            leggi(0x100c),
            Valore::Batteria(crate::modello::Batteria { livello: None, stato: StatoBatteria::InCarica })
        );
    }

    #[test]
    fn cloud3s_comandi() {
        let s = invia(Modello::Cloud3S, Comando::TempoInattivita(0));
        assert_eq!(s, [atteso(&[0x0c, 2, 3, 0, 0, 0x4a, 0x7a, 0xc0], 64)]);
        let s = invia(Modello::Cloud3S, Comando::Equalizzatore(vec![-1.5; 10]));
        assert_eq!(s.len(), 10);
        assert_eq!(s[0], atteso(&[0x0c, 2, 3, 0, 0, 0x5f, 0, 0xff, 0x6a], 64));
        assert_eq!(s[9], atteso(&[0x0c, 2, 3, 0, 0, 0x5f, 9, 0xff, 0x6a, 1], 64));
    }

    #[test]
    fn cloud3s_batteria() {
        let r = |op: u8, v: &[u8]| {
            let mut r = vec![0x0c, 2, 3, 1, 0, op];
            r.extend_from_slice(v);
            atteso(&r, 64)
        };
        let code = [r(2, &[2]), r(6, &[55, 0x0f, 0]), r(0x48, &[1])];
        let mut hid = HidFinto::con_risposte(&[&code[0], &code[1], &code[2]]);
        assert_eq!(HyperX(Modello::Cloud3S).leggi(&mut hid, Batteria), Ok(batteria(55, true)));
        assert_eq!(hid.scritti[1], atteso(&[0x0c, 2, 3, 1, 0, 6], 64));
        let mut hid = HidFinto::con_risposte(&[&r(2, &[0])]);
        assert_eq!(HyperX(Modello::Cloud3S).leggi(&mut hid, Batteria), Ok(non_disponibile()));
    }

    #[test]
    fn alpha2_sidetone_riscrive_il_blocco() {
        let mut blocco = atteso(&[0x61, 0x02], 64);
        blocco[4..16].copy_from_slice(&[9, 8, 7, 6, 0, 3, 0, 0, 0x80, 0, 0, 2]);
        let mut ack = atteso(&[0xff, 0x01], 64);
        (ack[14], ack[15]) = (0x60, 0x01);
        let mut hid = HidFinto::con_risposte(&[&blocco, &ack]);
        HyperX(Modello::Alpha2).scrivi(&mut hid, &Comando::Sidetone(128)).unwrap();
        assert_eq!(hid.scritti[0], atteso(&[0x60, 0x02], 64));
        assert_eq!(hid.scritti[1], atteso(&[0x60, 0x01, 9, 8, 7, 6, 1, 20, 0, 0, 0x80, 0, 0, 2], 64));
        let mut hid = HidFinto::con_risposte(&[&atteso(&[0x53, 0x01, 0], 64)]);
        assert_eq!(HyperX(Modello::Alpha2).leggi(&mut hid, Batteria), Ok(non_disponibile()));
    }

    #[test]
    fn alpha_s_stato() {
        let mut stato = atteso(&[6, 0, 0, 0, 0x9b, 0x80], 62);
        stato[14] = 0x02;
        stato[20] = 0xd0; // chat a -48 dB
        let leggi = |c| HyperX(Modello::AlphaS).leggi(&mut HidFinto::con_risposte(&[&stato]), c).unwrap();
        assert_eq!(leggi(MicrofonoMuto), Valore::Attivo(true));
        assert_eq!(leggi(Sidetone), Valore::Numero(0));
        assert_eq!(leggi(Chatmix), Valore::Numero(0));
    }
}
