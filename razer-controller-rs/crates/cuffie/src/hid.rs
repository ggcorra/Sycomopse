//! Accesso HID: implementazione reale e finta per i test.

use crate::modello::{Errore, Esito};

/// Operazioni HID su un'interfaccia aperta. Come in hidapi, il primo byte dei
/// buffer è il report ID (0 se il dispositivo non li usa).
pub trait Hid {
    fn scrivi(&mut self, dati: &[u8]) -> Esito<()>;
    /// Legge un report di input; `Errore::Timeout` se non arriva nulla.
    fn leggi(&mut self, buffer: &mut [u8], timeout_ms: i32) -> Esito<usize>;
    fn invia_feature(&mut self, dati: &[u8]) -> Esito<()>;
    /// `buffer[0]` è il report ID richiesto.
    fn leggi_feature(&mut self, buffer: &mut [u8]) -> Esito<usize>;
    fn leggi_input(&mut self, buffer: &mut [u8]) -> Esito<usize>;
    /// Pausa richiesta da alcuni protocolli; nei test non attende.
    fn attendi(&mut self, ms: u64);
}

pub struct HidReale(pub hidapi::HidDevice);

fn errore(e: hidapi::HidError) -> Errore {
    Errore::Hid(e.to_string())
}

impl Hid for HidReale {
    fn scrivi(&mut self, dati: &[u8]) -> Esito<()> {
        self.0.write(dati).map(|_| ()).map_err(errore)
    }
    fn leggi(&mut self, buffer: &mut [u8], timeout_ms: i32) -> Esito<usize> {
        match self.0.read_timeout(buffer, timeout_ms).map_err(errore)? {
            0 => Err(Errore::Timeout),
            letti => Ok(letti),
        }
    }
    fn invia_feature(&mut self, dati: &[u8]) -> Esito<()> {
        self.0.send_feature_report(dati).map_err(errore)
    }
    fn leggi_feature(&mut self, buffer: &mut [u8]) -> Esito<usize> {
        self.0.get_feature_report(buffer).map_err(errore)
    }
    fn leggi_input(&mut self, buffer: &mut [u8]) -> Esito<usize> {
        self.0.get_input_report(buffer).map_err(errore)
    }
    fn attendi(&mut self, ms: u64) {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
}

/// HID simulato: registra ciò che viene scritto e restituisce risposte in coda.
#[derive(Default)]
pub struct HidFinto {
    pub scritti: Vec<Vec<u8>>,
    pub feature: Vec<Vec<u8>>,
    pub risposte: std::collections::VecDeque<Vec<u8>>,
    pub risposte_feature: std::collections::VecDeque<Vec<u8>>,
}

impl HidFinto {
    pub fn con_risposte(risposte: &[&[u8]]) -> Self {
        Self {
            risposte: risposte.iter().map(|r| r.to_vec()).collect(),
            ..Self::default()
        }
    }
}

fn copia(coda: &mut std::collections::VecDeque<Vec<u8>>, buffer: &mut [u8]) -> Esito<usize> {
    let dati = coda.pop_front().ok_or(Errore::Timeout)?;
    let n = dati.len().min(buffer.len());
    buffer[..n].copy_from_slice(&dati[..n]);
    Ok(n)
}

impl Hid for HidFinto {
    fn scrivi(&mut self, dati: &[u8]) -> Esito<()> {
        self.scritti.push(dati.to_vec());
        Ok(())
    }
    fn leggi(&mut self, buffer: &mut [u8], _timeout_ms: i32) -> Esito<usize> {
        copia(&mut self.risposte, buffer)
    }
    fn invia_feature(&mut self, dati: &[u8]) -> Esito<()> {
        self.feature.push(dati.to_vec());
        Ok(())
    }
    fn leggi_feature(&mut self, buffer: &mut [u8]) -> Esito<usize> {
        copia(&mut self.risposte_feature, buffer)
    }
    fn leggi_input(&mut self, buffer: &mut [u8]) -> Esito<usize> {
        copia(&mut self.risposte, buffer)
    }
    fn attendi(&mut self, _ms: u64) {}
}
