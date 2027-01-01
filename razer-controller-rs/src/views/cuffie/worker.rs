//! Thread unico per le chiamate HID e audio, che possono bloccare per secondi.

use cuffie::dispositivi::Driver;
use cuffie::hidapi::HidApi;
use cuffie::modello::{Capacita, Comando, InfoEqualizzatore, InfoParametrico, Preset, Valore};
use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, Sender};

/// Identifica una cuffia: (vendor id, product id).
pub type Chiave = (u16, u16);

/// Tutto ciò che la UI deve sapere di una cuffia, senza HID.
#[derive(Clone, Debug)]
pub struct InfoCuffia {
    pub chiave: Chiave,
    pub nome: String,
    pub capacita: Vec<Capacita>,
    /// Funzioni di cui si può leggere il valore dal dispositivo.
    pub leggibili: Vec<Capacita>,
    pub eq: Option<InfoEqualizzatore>,
    pub parametrico: Option<InfoParametrico>,
    pub preset: Vec<Preset>,
    pub numero_preset: u8,
    pub livelli_rumore: u8,
    pub minuti: Vec<u8>,
}

/// Funzioni di sola lettura (stato della cuffia).
pub fn sola_lettura(c: Capacita) -> bool {
    use Capacita::*;
    matches!(c, Batteria | Chatmix | MicrofonoCollegato | MicrofonoMuto)
}

impl InfoCuffia {
    pub fn da(driver: &dyn Driver, product_id: u16) -> Self {
        let capacita = driver.capacita().to_vec();
        let leggibili = capacita
            .iter()
            .copied()
            .filter(|c| sola_lettura(*c) || driver.leggibili().contains(c))
            .collect();
        InfoCuffia {
            chiave: (driver.vendor_id(), product_id),
            nome: driver.nome().to_string(),
            capacita,
            leggibili,
            eq: driver.info_equalizzatore(),
            parametrico: driver.info_parametrico(),
            preset: driver.preset(),
            numero_preset: driver.numero_preset(),
            livelli_rumore: driver.livelli_filtro_rumore(),
            minuti: driver.minuti_inattivita().to_vec(),
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Richiesta {
    /// Solo l'elenco delle cuffie collegate, senza aprirle.
    Elenca,
    /// Cerca le cuffie e ne legge tutti i valori leggibili.
    Rileva,
    Leggi(Chiave, Vec<Capacita>),
    Scrivi(Chiave, Comando),
    /// Stato del motore audio ed elenco delle uscite.
    Audio,
    /// Con `attivo = false` disattiva l'elaborazione.
    Applica(audio::Profilo),
    ImpostazioniAudio,
}

pub enum Evento {
    Cuffie(Vec<InfoCuffia>),
    Letto(Chiave, Capacita, Result<Valore, String>),
    Scritto(Chiave, Comando, Result<(), String>),
    Audio(audio::StatoAudio, Result<Vec<audio::Dispositivo>, String>),
    Applicato(audio::Profilo, Result<(), String>),
    Errore(String),
    /// Coda vuota: numero di richieste ricevute fin qui.
    Inattivo(u64),
}

/// Accoda scartando le richieste rese inutili dalla nuova (es. i valori
/// intermedi di un cursore trascinato).
pub fn accoda(coda: &mut VecDeque<Richiesta>, nuova: Richiesta) {
    use Richiesta::*;
    coda.retain(|vecchia| match (vecchia, &nuova) {
        (Scrivi(a, x), Scrivi(b, y)) => a != b || x.capacita() != y.capacita(),
        (Leggi(a, x), Leggi(b, y)) => a != b || x != y,
        (Applica(_), Applica(_)) | (Rileva | Elenca, Rileva) | (Elenca, Elenca) | (Audio, Audio) => {
            false
        }
        _ => true,
    });
    coda.push_back(nuova);
}

/// Canali verso il worker, dal lato della UI.
pub struct Canali {
    pub tx: Sender<Richiesta>,
    pub rx: Receiver<Evento>,
    /// Si disconnette quando il thread termina.
    pub finito: Receiver<()>,
}

pub fn avvia() -> std::io::Result<Canali> {
    let (tx, richieste) = mpsc::channel();
    let (eventi, rx) = mpsc::channel();
    let (vivo, finito) = mpsc::channel::<()>();
    std::thread::Builder::new()
        .name("cuffie".into())
        .spawn(move || {
            let _vivo = vivo;
            ciclo(&richieste, &eventi);
        })?;
    Ok(Canali { tx, rx, finito })
}

#[derive(Default)]
struct Stato {
    api: Option<HidApi>,
    cuffie: Vec<cuffie::Cuffia>,
}

fn ciclo(richieste: &Receiver<Richiesta>, eventi: &Sender<Evento>) {
    let mut stato = Stato::default();
    let mut coda = VecDeque::new();
    let mut ricevute = 0;
    loop {
        if coda.is_empty() {
            let Ok(richiesta) = richieste.recv() else {
                return;
            };
            ricevute += 1;
            accoda(&mut coda, richiesta);
        }
        while let Ok(richiesta) = richieste.try_recv() {
            ricevute += 1;
            accoda(&mut coda, richiesta);
        }
        if let Some(richiesta) = coda.pop_front() {
            esegui(&mut stato, richiesta, eventi);
        }
        if coda.is_empty() {
            let _ = eventi.send(Evento::Inattivo(ricevute));
        }
    }
}

fn leggi(stato: &Stato, chiave: Chiave, capacita: &[Capacita], eventi: &Sender<Evento>) {
    let Some(api) = &stato.api else { return };
    let Some(cuffia) = trova(&stato.cuffie, chiave) else {
        return;
    };
    for &c in capacita {
        let esito = cuffia.leggi(api, c).map_err(|e| e.to_string());
        let _ = eventi.send(Evento::Letto(chiave, c, esito));
    }
}

fn trova(cuffie: &[cuffie::Cuffia], chiave: Chiave) -> Option<&cuffie::Cuffia> {
    cuffie
        .iter()
        .find(|c| (c.driver.vendor_id(), c.product_id) == chiave)
}

fn elenca(stato: &mut Stato, eventi: &Sender<Evento>) -> Vec<InfoCuffia> {
    let esito = match stato.api.as_mut() {
        Some(api) => api.refresh_devices(),
        None => HidApi::new().map(|api| stato.api = Some(api)),
    };
    if let Err(e) = esito {
        let _ = eventi.send(Evento::Errore(format!("Accesso HID non riuscito: {e}")));
    }
    stato.cuffie = stato.api.as_ref().map(cuffie::elenca).unwrap_or_default();
    let info: Vec<_> = stato
        .cuffie
        .iter()
        .map(|c| InfoCuffia::da(c.driver.as_ref(), c.product_id))
        .collect();
    let _ = eventi.send(Evento::Cuffie(info.clone()));
    info
}

fn rileva(stato: &mut Stato, eventi: &Sender<Evento>) {
    for i in elenca(stato, eventi) {
        leggi(stato, i.chiave, &i.leggibili, eventi);
    }
}

fn esegui(stato: &mut Stato, richiesta: Richiesta, eventi: &Sender<Evento>) {
    match richiesta {
        Richiesta::Elenca => {
            elenca(stato, eventi);
        }
        Richiesta::Rileva => rileva(stato, eventi),
        Richiesta::Leggi(chiave, capacita) => leggi(stato, chiave, &capacita, eventi),
        Richiesta::Scrivi(chiave, comando) => {
            let esito = match (&stato.api, trova(&stato.cuffie, chiave)) {
                (Some(api), Some(cuffia)) => {
                    cuffia.scrivi(api, &comando).map_err(|e| e.to_string())
                }
                _ => Err("cuffia non più collegata".into()),
            };
            let capacita = comando.capacita();
            let riuscito = esito.is_ok();
            let _ = eventi.send(Evento::Scritto(chiave, comando, esito));
            let rileggibile = trova(&stato.cuffie, chiave)
                .is_some_and(|c| c.driver.leggibili().contains(&capacita));
            if riuscito && rileggibile {
                leggi(stato, chiave, &[capacita], eventi);
            }
        }
        Richiesta::Audio => {
            let _ = eventi.send(Evento::Audio(audio::stato(), audio::dispositivi()));
        }
        Richiesta::Applica(profilo) => {
            let esito = audio::applica(&profilo);
            let _ = eventi.send(Evento::Applicato(profilo, esito));
        }
        Richiesta::ImpostazioniAudio => {
            if let Err(e) = audio::apri_impostazioni_audio() {
                let _ = eventi.send(Evento::Errore(e));
            }
        }
    }
}
