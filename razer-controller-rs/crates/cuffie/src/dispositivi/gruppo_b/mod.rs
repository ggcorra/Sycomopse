//! Cuffie del gruppo B: Logitech/Astro, Sony, Jabra, Poly, EPOS, Lenovo,
//! MCHOSE, Moondrop, ATK e FIFINE. Protocolli portati da HeadsetControl.
//!
//! Regola comune: quando la cuffia risulta spenta, la lettura della batteria
//! restituisce `StatoBatteria::NonDisponibile`; le altre operazioni
//! restituiscono `Errore::Timeout`.

use super::{riscala, Driver, Interfaccia};
use crate::modello::*;

mod astro;
mod atk;
mod centurion;
mod epos;
mod fifine;
mod jabra;
mod lenovo;
mod logitech;
mod mchose;
mod moondrop;
mod poly;
mod sony;

pub fn driver() -> Vec<Box<dyn Driver>> {
    let mut elenco = logitech::driver();
    elenco.extend(centurion::driver());
    elenco.extend(astro::driver());
    elenco.extend(jabra::driver());
    elenco.extend(poly::driver());
    elenco.extend(sony::driver());
    elenco.extend(epos::driver());
    elenco.extend(lenovo::driver());
    elenco.extend(mchose::driver());
    elenco.extend(moondrop::driver());
    elenco.extend(atk::driver());
    elenco.extend(fifine::driver());
    elenco
}

/// Interfaccia come `capability_detail`: lo zero vuol dire "qualsiasi".
fn itf(pagina: u16, usage: u16, numero: i32) -> Interfaccia {
    Interfaccia {
        usage_page: (pagina != 0).then_some(pagina),
        usage: (usage != 0).then_some(usage),
        numero: (numero != 0).then_some(numero),
    }
}

/// `map()` di device_utils.hpp: come `riscala`, ma limita l'ingresso.
fn mappa(x: i32, da_min: i32, da_max: i32, a_min: i32, a_max: i32) -> i32 {
    riscala(x.clamp(da_min, da_max), da_min, da_max, a_min, a_max)
}

/// Controlla che un livello normalizzato stia in 0-128.
fn entro_128(livello: u8) -> Esito<u8> {
    massimo(livello, 128)
}

fn massimo(valore: u8, max: u8) -> Esito<u8> {
    if valore > max {
        return Err(Errore::ValoreNonValido(format!("{valore} (massimo {max})")));
    }
    Ok(valore)
}

/// `mapSidetoneToDiscrete<N>`: livello 0-128 su `n` gradini.
fn discreto(livello: u8, n: u8) -> u8 {
    let passo = u16::from(128 / n);
    (1..n)
        .find(|&i| u16::from(livello) < passo * u16::from(i))
        .map_or(n - 1, |i| i - 1)
}

/// `mapDiscreteToSidetone<N>`: centro del gradino `indice`.
fn da_discreto(indice: u8, n: u8) -> u8 {
    let passo = 128 / n;
    passo * indice.min(n - 1) + passo / 2
}

/// Buffer di `lunghezza` byte che inizia con `inizio`, completato da zeri.
fn riempi(lunghezza: usize, inizio: &[u8]) -> Vec<u8> {
    let mut dati = vec![0; lunghezza.max(inizio.len())];
    dati[..inizio.len()].copy_from_slice(inizio);
    dati
}

fn batteria(livello: u8, in_carica: bool) -> Valore {
    Valore::Batteria(Batteria {
        livello: Some(livello),
        stato: if in_carica {
            StatoBatteria::InCarica
        } else {
            StatoBatteria::InUso
        },
    })
}

fn non_disponibile() -> Valore {
    Valore::Batteria(Batteria {
        livello: None,
        stato: StatoBatteria::NonDisponibile,
    })
}

fn protocollo(testo: &str) -> Errore {
    Errore::Protocollo(testo.into())
}

fn non_valido(testo: &str) -> Errore {
    Errore::ValoreNonValido(testo.into())
}

/// Preset di equalizzatore a partire da coppie nome/guadagni.
fn lista_preset(voci: &[(&str, &[f32])]) -> Vec<Preset> {
    voci.iter()
        .map(|(nome, valori)| Preset {
            nome: (*nome).into(),
            valori: valori.to_vec(),
        })
        .collect()
}
