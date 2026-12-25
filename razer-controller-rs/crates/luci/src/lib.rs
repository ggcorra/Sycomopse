//! Illuminazione RGB di tutte le periferiche.
//!
//! * [`client`]: client dell'SDK di rete di OpenRGB (protocollo 0-6);
//! * [`effetti`]: effetti calcolati in software e inviati a qualsiasi [`effetti::Uscita`];
//! * [`server`]: rileva il server di OpenRGB e, se installato, lo avvia.
//!
//! Non viene scaricato nulla: OpenRGB deve essere installato dall'utente.

pub mod client;
pub mod effetti;
pub mod modello;
pub mod protocollo;
pub mod server;

pub use client::Client;
pub use effetti::{
    Effetto, Impostazioni, Motore, PosizioneLed, Uscita, UscitaOpenRgb,
};
pub use modello::{
    Colore, Dispositivo, Led, Matrice, Modalita, Segmento, TipoDispositivo, TipoZona, Zona,
};
pub use protocollo::Errore;
