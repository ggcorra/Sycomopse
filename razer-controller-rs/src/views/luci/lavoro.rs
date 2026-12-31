//! Thread unico che parla con OpenRGB: nessuna chiamata di rete avviene nel
//! thread della UI.

use luci::client::Opzioni;
use luci::{Client, Colore, Dispositivo, Impostazioni, Modalita, Motore, Uscita, UscitaOpenRgb};
use std::collections::BTreeSet;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Ogni quanto si controllano l'elenco dei dispositivi e la connessione.
const BATTITO: Duration = Duration::from_millis(400);
/// Ogni quanto si riprova a collegarsi quando OpenRGB non risponde.
const RIPROVA: Duration = Duration::from_secs(3);

/// Dove cercare OpenRGB; nei test punta a un server finto.
#[derive(Clone, Copy)]
pub struct Ambiente {
    pub indirizzo: SocketAddr,
    pub trova: fn() -> Option<PathBuf>,
    pub avvia: fn(&Path, u16) -> Result<String, String>,
}

impl Default for Ambiente {
    fn default() -> Self {
        Ambiente {
            indirizzo: luci::client::indirizzo_predefinito(),
            trova: || luci::server::trova_openrgb().eseguibile,
            avvia: |eseguibile, porta| {
                luci::server::avvia(eseguibile, porta, Duration::from_secs(30))
            },
        }
    }
}

#[derive(Debug)]
pub enum Azione {
    Modalita {
        numero: u32,
        modalita: Modalita,
        salva: bool,
    },
    Zona {
        zona: u32,
        colore: Colore,
    },
    Led {
        led: u32,
        colore: Colore,
    },
    Ridimensiona {
        zona: u32,
        num_led: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AzioneProfilo {
    Carica,
    Salva,
    Elimina,
}

#[derive(Debug)]
pub enum Comando {
    Cerca,
    AvviaServer,
    Avvia {
        impostazioni: Impostazioni,
        esclusi: BTreeSet<String>,
    },
    /// Cambia l'effetto in corso (nessuna risposta).
    Regola(Impostazioni),
    Ferma,
    Dispositivo(String, Azione),
    Profilo(AzioneProfilo, String),
    Esci,
}

/// Stato pubblicato verso la UI.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Foto {
    /// Il primo tentativo di collegamento è concluso.
    pub cercato: bool,
    pub collegato: bool,
    pub installato: bool,
    pub versione: u32,
    pub dispositivi: Vec<Dispositivo>,
    /// None se la versione di OpenRGB non li supporta.
    pub profili: Option<Vec<String>>,
    /// L'utente ha avviato un effetto e non l'ha fermato.
    pub in_corso: bool,
    pub problema: Option<String>,
}

pub enum Evento {
    Foto(Box<Foto>),
    /// Esito di un comando (uno per ogni comando tranne `Regola` ed `Esci`).
    Fatto(Result<Option<String>, String>),
}

/// Identificativo di ogni dispositivo, stabile tra un collegamento e l'altro
/// (l'indice di OpenRGB non lo è).
pub fn identificativi(dispositivi: &[Dispositivo]) -> Vec<String> {
    let mut elenco: Vec<String> = Vec::new();
    for d in dispositivi {
        let dove = if d.seriale.is_empty() {
            &d.posizione
        } else {
            &d.seriale
        };
        let base = format!("{}|{dove}", d.nome);
        let mut ident = base.clone();
        let mut n = 1;
        while elenco.contains(&ident) {
            n += 1;
            ident = format!("{base}#{n}");
        }
        elenco.push(ident);
    }
    elenco
}

pub struct Lavoro {
    tx: Sender<Comando>,
    pub rx: Receiver<Evento>,
    finito: Receiver<()>,
}

impl Lavoro {
    pub fn avvia(ambiente: Ambiente) -> Lavoro {
        let (tx, comandi) = channel();
        let (eventi, rx) = channel();
        let (fine, finito) = channel();
        std::thread::spawn(move || {
            Stato::new(ambiente, eventi).ciclo(comandi);
            let _ = fine.send(());
        });
        Lavoro { tx, rx, finito }
    }

    pub fn invia(&self, comando: Comando) {
        let _ = self.tx.send(comando);
    }

    /// Ferma effetti e thread; non aspetta oltre un secondo, per non bloccare
    /// la chiusura dell'app mentre la rete è lenta.
    pub fn chiudi(self) {
        self.invia(Comando::Esci);
        let _ = self.finito.recv_timeout(Duration::from_secs(1));
    }
}

fn blocca<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

type Errori = Vec<Arc<Mutex<Option<String>>>>;

struct Stato {
    ambiente: Ambiente,
    eventi: Sender<Evento>,
    client: Option<Arc<Mutex<Client>>>,
    motore: Option<Motore>,
    errori: Errori,
    voluto: Option<(Impostazioni, BTreeSet<String>)>,
    foto: Foto,
    pubblicata: Foto,
    ultimo_tentativo: Instant,
}

impl Stato {
    fn new(ambiente: Ambiente, eventi: Sender<Evento>) -> Self {
        Stato {
            ambiente,
            eventi,
            client: None,
            motore: None,
            errori: Vec::new(),
            voluto: None,
            foto: Foto::default(),
            pubblicata: Foto::default(),
            ultimo_tentativo: Instant::now(),
        }
    }

    fn ciclo(mut self, comandi: Receiver<Comando>) {
        let mut prossimo = Instant::now() + BATTITO;
        loop {
            match comandi.recv_timeout(prossimo.saturating_duration_since(Instant::now())) {
                Ok(Comando::Esci) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(Comando::Regola(impostazioni)) => {
                    if let Some((attuali, _)) = self.voluto.as_mut() {
                        *attuali = impostazioni.clone();
                    }
                    if let Some(motore) = &self.motore {
                        motore.imposta(impostazioni);
                    }
                }
                Ok(comando) => {
                    let esito = self.esegui(comando);
                    self.pubblica();
                    let _ = self.eventi.send(Evento::Fatto(esito));
                }
                Err(RecvTimeoutError::Timeout) => {
                    self.battito();
                    self.pubblica();
                    prossimo = Instant::now() + BATTITO;
                }
            }
        }
        self.ferma_motore();
    }

    fn pubblica(&mut self) {
        self.foto.in_corso = self.voluto.is_some();
        if self.foto != self.pubblicata {
            self.pubblicata = self.foto.clone();
            let _ = self.eventi.send(Evento::Foto(Box::new(self.foto.clone())));
        }
    }

    fn esegui(&mut self, comando: Comando) -> Result<Option<String>, String> {
        match comando {
            Comando::Cerca => {
                if self.client.is_none() {
                    self.collega();
                }
                Ok(None)
            }
            Comando::AvviaServer => {
                let eseguibile = (self.ambiente.trova)().ok_or("OpenRGB non è installato.")?;
                let messaggio = (self.ambiente.avvia)(&eseguibile, self.ambiente.indirizzo.port())?;
                self.collega();
                Ok(Some(messaggio))
            }
            Comando::Avvia {
                impostazioni,
                esclusi,
            } => {
                self.voluto = Some((impostazioni, esclusi));
                if let Err(e) = self.avvia_motore() {
                    self.voluto = None;
                    return Err(e);
                }
                Ok(None)
            }
            Comando::Ferma => {
                self.ferma_motore();
                self.voluto = None;
                self.foto.problema = None;
                Ok(None)
            }
            Comando::Dispositivo(ident, azione) => self.applica(&ident, azione),
            Comando::Profilo(azione, nome) => self.profilo(azione, &nome),
            Comando::Regola(_) | Comando::Esci => Ok(None),
        }
    }

    fn collega(&mut self) {
        self.ultimo_tentativo = Instant::now();
        let opzioni = Opzioni {
            attesa: Duration::from_secs(2),
            ..Opzioni::default()
        };
        self.foto.cercato = true;
        match Client::connetti_con(self.ambiente.indirizzo, "Mouse Control Center", opzioni) {
            Ok(client) => {
                self.foto.versione = client.versione();
                self.client = Some(Arc::new(Mutex::new(client)));
                self.foto.collegato = true;
                self.foto.problema = None;
                self.rileggi();
            }
            Err(_) => self.foto.installato = (self.ambiente.trova)().is_some(),
        }
    }

    fn scollega(&mut self, motivo: String) {
        self.ferma_motore();
        self.client = None;
        self.foto.collegato = false;
        self.foto.dispositivi.clear();
        self.foto.profili = None;
        self.foto.problema = Some(motivo);
        self.foto.installato = (self.ambiente.trova)().is_some();
        self.ultimo_tentativo = Instant::now();
    }

    /// Rilegge elenco e profili, poi riavvia l'eventuale effetto.
    fn rileggi(&mut self) {
        self.ferma_motore();
        let Some(client) = self.client.clone() else {
            return;
        };
        let letti = {
            let mut client = blocca(&client);
            client.dispositivi().map(|d| (d, client.profili().ok()))
        };
        match letti {
            Ok((dispositivi, profili)) => {
                self.foto.dispositivi = dispositivi;
                self.foto.profili = profili;
                // Senza dispositivi inclusi l'effetto aspetta che tornino.
                if let Err(e) = self.avvia_motore() {
                    self.foto.problema = Some(e);
                }
            }
            Err(e) => self.scollega(e.to_string()),
        }
    }

    fn ferma_motore(&mut self) {
        // Mai con il client bloccato: il thread del motore lo aspetterebbe.
        if let Some(motore) = self.motore.take() {
            motore.ferma();
        }
        self.errori.clear();
    }

    fn avvia_motore(&mut self) -> Result<(), String> {
        self.ferma_motore();
        let Some((impostazioni, esclusi)) = self.voluto.clone() else {
            return Ok(());
        };
        let client = self.client.clone().ok_or("OpenRGB non è collegato.")?;
        let mut uscite: Vec<Box<dyn Uscita>> = Vec::new();
        let mut errore = None;
        let ids = identificativi(&self.foto.dispositivi);
        for (d, ident) in self.foto.dispositivi.iter().zip(ids) {
            if esclusi.contains(&ident) || d.led.is_empty() && d.colori.is_empty() {
                continue;
            }
            match UscitaOpenRgb::nuova(client.clone(), d) {
                Ok(uscita) => {
                    self.errori.push(uscita.errore());
                    uscite.push(Box::new(uscita));
                }
                Err(e) => errore = Some(format!("{}: {e}", d.nome)),
            }
        }
        if uscite.is_empty() {
            return Err(errore.unwrap_or_else(|| "Nessun dispositivo OpenRGB incluso.".into()));
        }
        self.foto.problema = errore;
        self.motore = Some(Motore::avvia(uscite, impostazioni));
        Ok(())
    }

    fn battito(&mut self) {
        let Some(client) = self.client.clone() else {
            if self.foto.cercato && self.ultimo_tentativo.elapsed() >= RIPROVA {
                self.collega();
            }
            return;
        };
        let cambiata = {
            let mut client = blocca(&client);
            match client.lista_cambiata() {
                Ok(_) if client.interrotto() => Err("Connessione con OpenRGB persa.".into()),
                altro => altro.map_err(|e| e.to_string()),
            }
        };
        match cambiata {
            Ok(true) => self.rileggi(),
            Ok(false) => {
                if let Some(e) = self.errori.iter().find_map(|e| blocca(e).clone()) {
                    self.foto.problema = Some(e);
                }
            }
            Err(e) => self.scollega(e),
        }
    }

    /// Ferma l'effetto in corso, che sovrascriverebbe la modifica manuale.
    fn cedi_il_controllo(&mut self) -> Option<String> {
        self.voluto.take()?;
        self.ferma_motore();
        Some("Effetto fermato per applicare la modifica.".into())
    }

    fn applica(&mut self, ident: &str, azione: Azione) -> Result<Option<String>, String> {
        let posto = identificativi(&self.foto.dispositivi)
            .iter()
            .position(|i| i == ident)
            .ok_or("Il dispositivo non è più collegato.")?;
        let client = self.client.clone().ok_or("OpenRGB non è collegato.")?;
        let incluso = self
            .voluto
            .as_ref()
            .is_some_and(|(_, esclusi)| !esclusi.contains(ident));
        let avviso = if incluso {
            self.cedi_il_controllo()
        } else {
            None
        };
        let d = &self.foto.dispositivi[posto];
        let indice = d.indice;
        let per_led = usize::try_from(d.modalita_attiva)
            .ok()
            .and_then(|n| d.modalita.get(n))
            .is_some_and(|m| m.modo_colore == 1);
        let (esito, riletto) = {
            let mut client = blocca(&client);
            let esito = match azione {
                Azione::Modalita {
                    numero,
                    modalita,
                    salva,
                } => client
                    .aggiorna_modalita(indice, numero, &modalita)
                    .and_then(|()| match salva {
                        true => client.salva_modalita(indice, numero, &modalita),
                        false => Ok(()),
                    }),
                Azione::Zona { zona, colore } => {
                    let num = d.zone.get(zona as usize).map_or(0, |z| z.num_led);
                    software(&mut client, indice, per_led).and_then(|()| {
                        client.aggiorna_zona(indice, zona, &vec![colore; num as usize])
                    })
                }
                Azione::Led { led, colore } => software(&mut client, indice, per_led)
                    .and_then(|()| client.aggiorna_un_led(indice, led, colore)),
                Azione::Ridimensiona { zona, num_led } => {
                    client.ridimensiona_zona(indice, zona, num_led)
                }
            };
            (esito, client.dispositivo(indice))
        };
        // Si rilegge anche dopo un errore: la UI mostra lo stato vero.
        if let Ok(riletto) = riletto {
            self.foto.dispositivi[posto] = riletto;
        }
        esito.map(|()| avviso).map_err(|e| e.to_string())
    }

    fn profilo(&mut self, azione: AzioneProfilo, nome: &str) -> Result<Option<String>, String> {
        let client = self.client.clone().ok_or("OpenRGB non è collegato.")?;
        let avviso = match azione {
            AzioneProfilo::Carica => self.cedi_il_controllo(),
            _ => None,
        };
        let mut client = blocca(&client);
        let fatto = match azione {
            AzioneProfilo::Carica => {
                self.foto.dispositivi = client.carica_profilo(nome).map_err(|e| e.to_string())?;
                "caricato"
            }
            AzioneProfilo::Salva => {
                client.salva_profilo(nome).map_err(|e| e.to_string())?;
                "salvato"
            }
            AzioneProfilo::Elimina => {
                client.elimina_profilo(nome).map_err(|e| e.to_string())?;
                "eliminato"
            }
        };
        self.foto.profili = client.profili().ok();
        Ok(Some(match avviso {
            Some(avviso) => format!("Profilo «{nome}» {fatto}. {avviso}"),
            None => format!("Profilo «{nome}» {fatto}."),
        }))
    }
}

/// I colori per LED valgono solo nella modalità a controllo software.
fn software(client: &mut Client, indice: u32, per_led: bool) -> Result<(), luci::Errore> {
    match per_led {
        true => Ok(()),
        false => client.modalita_personalizzata(indice),
    }
}
