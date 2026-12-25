//! SteelSeries, HyperX, Corsair, Roccat, Razer e Audeze, portati da
//! HeadsetControl (GPL-3.0).

mod audeze;
mod audeze_eq;
mod corsair;
mod hyperx;
mod razer;
mod roccat;
mod steelseries;
mod steelseries_nova;

use super::{Driver, Interfaccia};
use crate::hid::Hid;
use crate::modello::*;

pub fn driver() -> Vec<Box<dyn Driver>> {
    let mut elenco = steelseries::driver();
    elenco.extend(steelseries_nova::driver());
    elenco.extend(hyperx::driver());
    elenco.extend(corsair::driver());
    elenco.extend(roccat::driver());
    elenco.extend(razer::driver());
    elenco.extend(audeze::driver());
    elenco
}

/// `hsc_device_timeout` di HeadsetControl.
const TIMEOUT: i32 = 5000;

/// Interfaccia da usage page, usage e numero (0 = qualsiasi, come in
/// HeadsetControl).
fn interfaccia(usage_page: u16, usage: u16, numero: i32) -> Interfaccia {
    Interfaccia {
        usage_page: (usage_page != 0).then_some(usage_page),
        usage: (usage != 0).then_some(usage),
        numero: (numero != 0).then_some(numero),
    }
}

/// Copia `dati` in un buffer di `n` byte, riempito di zeri.
fn riempi(dati: &[u8], n: usize) -> Vec<u8> {
    let mut buffer = dati.to_vec();
    buffer.resize(n, 0);
    buffer
}

/// Legge un report in un buffer di `n` byte; restituisce anche i byte letti.
fn ricevi(hid: &mut dyn Hid, n: usize, timeout: i32) -> Esito<(Vec<u8>, usize)> {
    let mut buffer = vec![0; n];
    let letti = hid.leggi(&mut buffer, timeout)?;
    Ok((buffer, letti))
}

/// `map()` di HeadsetControl: limita l'ingresso e poi riscala.
fn mappa(x: i32, da_min: i32, da_max: i32, a_min: i32, a_max: i32) -> i32 {
    super::riscala(x.clamp(da_min, da_max), da_min, da_max, a_min, a_max)
}

/// `mapSidetoneToDiscrete<N>` di HeadsetControl.
fn discreto(livello: u8, n: u8) -> u8 {
    if livello == 0 {
        return 0;
    }
    let passo = 128 / n;
    (1..n).find(|&i| u16::from(livello) < u16::from(passo) * u16::from(i)).map_or(n - 1, |i| i - 1)
}

fn non_valido<T>(testo: impl Into<String>) -> Esito<T> {
    Err(Errore::ValoreNonValido(testo.into()))
}

fn protocollo<T>(testo: impl Into<String>) -> Esito<T> {
    Err(Errore::Protocollo(testo.into()))
}

fn massimo(valore: u8, max: u8) -> Esito<u8> {
    if valore > max {
        return non_valido(format!("{valore} supera il massimo di {max}"));
    }
    Ok(valore)
}

/// Controlla numero e intervallo dei guadagni di un equalizzatore.
fn controlla_bande(valori: &[f32], bande: usize, max: f32) -> Esito<()> {
    if valori.len() != bande {
        return non_valido(format!("servono {bande} bande"));
    }
    if valori.iter().any(|v| !(-max..=max).contains(v)) {
        return non_valido(format!("guadagni ammessi da -{max} a +{max}"));
    }
    Ok(())
}

fn batteria(livello: i32, in_carica: bool) -> Valore {
    Valore::Batteria(Batteria {
        livello: u8::try_from(livello.min(100)).ok(),
        stato: if in_carica { StatoBatteria::InCarica } else { StatoBatteria::InUso },
    })
}

fn non_disponibile() -> Valore {
    Valore::Batteria(Batteria { livello: None, stato: StatoBatteria::NonDisponibile })
}

fn info_eq(bande: usize, passo: f32, max: f32) -> InfoEqualizzatore {
    InfoEqualizzatore { bande, base: 0.0, passo, min: -max, max }
}

fn preset_da(elenco: &[(&str, &[f32])]) -> Vec<Preset> {
    elenco.iter().map(|(nome, valori)| Preset { nome: (*nome).into(), valori: valori.to_vec() }).collect()
}

#[cfg(test)]
mod prove {
    use super::*;

    /// HID simulato che risponde a ogni scrittura. Serve ai protocolli che
    /// svuotano la coda di lettura prima di interrogare il dispositivo.
    pub struct Rispondi<F: FnMut(&[u8]) -> Vec<Vec<u8>>> {
        pub hid: crate::hid::HidFinto,
        pub risposta: F,
    }

    impl<F: FnMut(&[u8]) -> Vec<Vec<u8>>> Rispondi<F> {
        pub fn new(risposta: F) -> Self {
            Self { hid: Default::default(), risposta }
        }
    }

    impl<F: FnMut(&[u8]) -> Vec<Vec<u8>>> Hid for Rispondi<F> {
        fn scrivi(&mut self, dati: &[u8]) -> Esito<()> {
            let nuove = (self.risposta)(dati);
            self.hid.risposte.extend(nuove);
            self.hid.scrivi(dati)
        }
        fn leggi(&mut self, buffer: &mut [u8], timeout_ms: i32) -> Esito<usize> {
            self.hid.leggi(buffer, timeout_ms)
        }
        fn invia_feature(&mut self, dati: &[u8]) -> Esito<()> {
            self.hid.invia_feature(dati)
        }
        fn leggi_feature(&mut self, buffer: &mut [u8]) -> Esito<usize> {
            self.hid.leggi_feature(buffer)
        }
        fn leggi_input(&mut self, buffer: &mut [u8]) -> Esito<usize> {
            self.hid.leggi_input(buffer)
        }
        fn attendi(&mut self, _ms: u64) {}
    }

    /// Byte attesi: `inizio` seguito da zeri fino a `n`.
    pub fn atteso(inizio: &[u8], n: usize) -> Vec<u8> {
        riempi(inizio, n)
    }
}
