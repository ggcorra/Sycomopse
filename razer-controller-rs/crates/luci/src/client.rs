//! Client dell'SDK di rete di OpenRGB.
//!
//! Dal protocollo 6 il server conferma ogni pacchetto con un ACK: ogni comando
//! lo aspetta, così gli errori arrivano al chiamante e il buffer non si riempie.

use crate::modello::{Colore, Dispositivo, Modalita};
use crate::protocollo::*;
use std::io;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

const FLAG_SUPPORTA_CONTROLLER: u32 = 1;
const FLAG_CLIENT_LOCALE: u32 = 1 << 16;

#[derive(Debug, Clone)]
pub struct Opzioni {
    /// Limite per il collegamento e per ogni risposta.
    pub attesa: Duration,
    /// Quanto aspettare la versione prima di considerare il server di protocollo 0.
    pub attesa_versione: Duration,
    pub versione_massima: u32,
}

impl Default for Opzioni {
    fn default() -> Self {
        Opzioni {
            attesa: Duration::from_secs(5),
            attesa_versione: Duration::from_secs(1),
            versione_massima: VERSIONE_MASSIMA,
        }
    }
}

pub struct Client {
    flusso: TcpStream,
    attesa: Duration,
    versione: u32,
    nome_server: String,
    flag_server: u32,
    /// Identificativi dei controller (solo protocollo 6).
    ids: Vec<u32>,
    lista_cambiata: bool,
    /// Dopo un errore di lettura il flusso non è più allineato.
    rotto: bool,
    /// Per `ricollega`.
    indirizzo: SocketAddr,
    nome: String,
    opzioni: Opzioni,
}

pub fn indirizzo_predefinito() -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], PORTA))
}

impl Client {
    pub fn connetti(indirizzo: impl ToSocketAddrs, nome: &str) -> Result<Client, Errore> {
        Self::connetti_con(indirizzo, nome, Opzioni::default())
    }

    pub fn connetti_con(
        indirizzo: impl ToSocketAddrs,
        nome: &str,
        opzioni: Opzioni,
    ) -> Result<Client, Errore> {
        let indirizzi = indirizzo
            .to_socket_addrs()
            .map_err(|e| Errore::Connessione(e.to_string()))?;
        let mut ultimo = "nessun indirizzo".to_string();
        let mut flusso = None;
        for a in indirizzi {
            match TcpStream::connect_timeout(&a, opzioni.attesa) {
                Ok(s) => {
                    flusso = Some((s, a));
                    break;
                }
                Err(e) => ultimo = format!("{a}: {e}"),
            }
        }
        let (flusso, indirizzo) = flusso.ok_or(Errore::Connessione(ultimo))?;
        flusso.set_nodelay(true).ok();
        flusso.set_write_timeout(Some(opzioni.attesa))?;
        let mut c = Client {
            flusso,
            attesa: opzioni.attesa,
            versione: 0,
            nome_server: String::new(),
            flag_server: 0,
            ids: Vec::new(),
            lista_cambiata: false,
            rotto: false,
            indirizzo,
            nome: nome.to_string(),
            opzioni: opzioni.clone(),
        };
        c.negozia(&opzioni)?;
        let mut n = nome.replace('\0', "").into_bytes();
        n.push(0);
        c.comando(0, id::NOME_CLIENT, &n)?;
        if c.versione >= 6 {
            let flag = FLAG_SUPPORTA_CONTROLLER | FLAG_CLIENT_LOCALE;
            c.comando(0, id::FLAG_CLIENT, &flag.to_le_bytes())?;
        }
        Ok(c)
    }

    fn negozia(&mut self, o: &Opzioni) -> Result<(), Errore> {
        if o.versione_massima == 0 {
            return Ok(());
        }
        let massima = o.versione_massima.min(VERSIONE_MASSIMA);
        self.invia(0, id::VERSIONE_PROTOCOLLO, &massima.to_le_bytes())?;
        // Un server di protocollo 0 non risponde: si distingue con `peek`,
        // che non consuma dati e quindi non disallinea il flusso.
        self.flusso.set_read_timeout(Some(o.attesa_versione))?;
        match self.flusso.peek(&mut [0u8]) {
            Ok(0) => return Err(Errore::Connessione("il server ha chiuso la connessione".into())),
            Ok(_) => {}
            Err(e)
                if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) =>
            {
                return Ok(())
            }
            Err(e) => return Err(e.into()),
        }
        let fine = Instant::now() + self.attesa;
        let risposta = loop {
            let p = self.ricevi(fine)?;
            if p.id == id::VERSIONE_PROTOCOLLO {
                break Cursore::nuovo(&p.dati).u32()?;
            }
            self.notifica(&p)?;
        };
        self.versione = risposta.min(massima);
        if self.versione >= 6 {
            self.attendi_ack(id::VERSIONE_PROTOCOLLO, fine)?;
        }
        Ok(())
    }

    /// Vero dopo un errore di rete: serve [`Client::ricollega`].
    pub fn interrotto(&self) -> bool {
        self.rotto
    }

    pub fn ricollega(&mut self) -> Result<(), Errore> {
        *self = Client::connetti_con(self.indirizzo, &self.nome, self.opzioni.clone())?;
        // Chi usa il client deve rileggere l'elenco dei dispositivi.
        self.lista_cambiata = true;
        Ok(())
    }

    pub fn versione(&self) -> u32 {
        self.versione
    }

    pub fn nome_server(&self) -> &str {
        &self.nome_server
    }

    /// Vero se il server ci riconosce come client locale (protocollo 6).
    pub fn locale(&self) -> bool {
        self.versione < 6 || self.flag_server & FLAG_CLIENT_LOCALE != 0
    }

    fn invia(&mut self, dispositivo: u32, pkt: u32, dati: &[u8]) -> Result<(), Errore> {
        if self.rotto {
            return Err(Errore::Connessione("connessione interrotta, ricollegati".into()));
        }
        scrivi_pacchetto(&mut self.flusso, dispositivo, pkt, dati).map_err(|e| {
            self.rotto = true;
            e.into()
        })
    }

    fn ricevi(&mut self, fine: Instant) -> Result<Pacchetto, Errore> {
        if self.rotto {
            return Err(Errore::Connessione("connessione interrotta, ricollegati".into()));
        }
        let resta = fine.saturating_duration_since(Instant::now());
        if resta.is_zero() {
            self.rotto = true;
            return Err(Errore::Scaduto);
        }
        self.flusso.set_read_timeout(Some(resta))?;
        let mut lettore = ConScadenza { flusso: &self.flusso, fine };
        leggi_pacchetto(&mut lettore).inspect_err(|_| self.rotto = true)
    }

    /// Pacchetti che il server manda di sua iniziativa.
    fn notifica(&mut self, p: &Pacchetto) -> Result<(), Errore> {
        match p.id {
            id::ELENCO_AGGIORNATO | id::RILEVAMENTO_COMPLETATO => self.lista_cambiata = true,
            id::NOME_SERVER => {
                let fine = p.dati.iter().position(|&c| c == 0).unwrap_or(p.dati.len());
                self.nome_server = String::from_utf8_lossy(&p.dati[..fine]).into_owned();
            }
            id::FLAG_SERVER => self.flag_server = Cursore::nuovo(&p.dati).u32()?,
            _ => {}
        }
        Ok(())
    }

    fn esito(p: &Pacchetto, atteso: u32) -> Result<Option<u32>, Errore> {
        if p.id != id::ACK {
            return Ok(None);
        }
        let mut c = Cursore::nuovo(&p.dati);
        Ok((c.u32()? == atteso).then_some(c.u32()?))
    }

    fn attendi_ack(&mut self, pkt: u32, fine: Instant) -> Result<(), Errore> {
        loop {
            let p = self.ricevi(fine)?;
            match Self::esito(&p, pkt)? {
                Some(0) => return Ok(()),
                Some(s) => return Err(Errore::Rifiutato(s)),
                None => self.notifica(&p)?,
            }
        }
    }

    /// Comando senza risposta (con ACK dal protocollo 6).
    fn comando(&mut self, dispositivo: u32, pkt: u32, dati: &[u8]) -> Result<(), Errore> {
        self.invia(dispositivo, pkt, dati)?;
        if self.versione >= 6 {
            self.attendi_ack(pkt, Instant::now() + self.attesa)?;
        }
        Ok(())
    }

    /// Richiesta con una risposta dello stesso tipo.
    fn richiesta(&mut self, dispositivo: u32, pkt: u32, dati: &[u8]) -> Result<Vec<u8>, Errore> {
        self.invia(dispositivo, pkt, dati)?;
        let fine = Instant::now() + self.attesa;
        let risposta = loop {
            let p = self.ricevi(fine)?;
            if p.id == pkt {
                break p.dati;
            }
            match Self::esito(&p, pkt)? {
                Some(0) => return Err(Errore::Protocollo("conferma senza risposta".into())),
                Some(s) => return Err(Errore::Rifiutato(s)),
                None => self.notifica(&p)?,
            }
        };
        if self.versione >= 6 {
            self.attendi_ack(pkt, fine)?;
        }
        Ok(risposta)
    }

    /// Legge le notifiche arrivate, senza bloccare, e dice se l'elenco dei
    /// dispositivi è cambiato dall'ultima chiamata.
    pub fn lista_cambiata(&mut self) -> Result<bool, Errore> {
        loop {
            self.flusso.set_nonblocking(true)?;
            let visto = self.flusso.peek(&mut [0u8]);
            self.flusso.set_nonblocking(false)?;
            match visto {
                Ok(0) => {
                    self.rotto = true;
                    return Err(Errore::Connessione("OpenRGB si è chiuso".into()));
                }
                Ok(_) => {
                    let p = self.ricevi(Instant::now() + self.attesa)?;
                    self.notifica(&p)?;
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) => return Err(e.into()),
            }
        }
        Ok(std::mem::take(&mut self.lista_cambiata))
    }

    /// Numero dei controller; aggiorna anche gli identificativi.
    pub fn numero_controller(&mut self) -> Result<u32, Errore> {
        let dati = self.richiesta(0, id::NUMERO_CONTROLLER, &[])?;
        let mut c = Cursore::nuovo(&dati);
        let n = c.u32()?;
        // Un limite generoso: nessun PC ha migliaia di controller.
        if n > 4096 {
            return Err(Errore::Protocollo(format!("troppi controller ({n})")));
        }
        self.ids.clear();
        if self.versione >= 6 {
            for _ in 0..n {
                self.ids.push(c.u32()?);
            }
        }
        Ok(n)
    }

    fn id_di(&mut self, indice: u32) -> Result<u32, Errore> {
        if self.versione < 6 {
            return Ok(indice);
        }
        if self.ids.is_empty() {
            self.numero_controller()?;
        }
        self.ids
            .get(indice as usize)
            .copied()
            .ok_or_else(|| Errore::Argomento(format!("Dispositivo {indice} inesistente.")))
    }

    pub fn dispositivo(&mut self, indice: u32) -> Result<Dispositivo, Errore> {
        let ident = self.id_di(indice)?;
        let v = self.versione;
        let richiesta = if v >= 1 { v.to_le_bytes().to_vec() } else { Vec::new() };
        let dati = self.richiesta(ident, id::DATI_CONTROLLER, &richiesta)?;
        leggi_dispositivo(&dati, v, indice, ident)
    }

    pub fn dispositivi(&mut self) -> Result<Vec<Dispositivo>, Errore> {
        let n = self.numero_controller()?;
        (0..n).map(|i| self.dispositivo(i)).collect()
    }

    /// Un colore per ogni LED del dispositivo.
    pub fn aggiorna_led(&mut self, indice: u32, colori: &[Colore]) -> Result<(), Errore> {
        let ident = self.id_di(indice)?;
        let mut b = Vec::with_capacity(2 + colori.len() * 4);
        metti_colori(&mut b, colori)?;
        self.comando(ident, id::AGGIORNA_LED, &con_dimensione(b))
    }

    pub fn aggiorna_zona(&mut self, indice: u32, zona: u32, colori: &[Colore]) -> Result<(), Errore> {
        let ident = self.id_di(indice)?;
        let mut b = Vec::with_capacity(6 + colori.len() * 4);
        metti_u32(&mut b, zona);
        metti_colori(&mut b, colori)?;
        self.comando(ident, id::AGGIORNA_ZONA, &con_dimensione(b))
    }

    pub fn aggiorna_un_led(&mut self, indice: u32, led: u32, colore: Colore) -> Result<(), Errore> {
        let ident = self.id_di(indice)?;
        let mut b = Vec::with_capacity(8);
        metti_u32(&mut b, led);
        metti_u32(&mut b, colore.in_rgbcolor());
        self.comando(ident, id::AGGIORNA_UN_LED, &b)
    }

    /// Mette il dispositivo in modalità a controllo software (LED per LED).
    pub fn modalita_personalizzata(&mut self, indice: u32) -> Result<(), Errore> {
        let ident = self.id_di(indice)?;
        self.comando(ident, id::MODALITA_PERSONALIZZATA, &[])
    }

    fn invia_modalita(
        &mut self,
        pkt: u32,
        indice: u32,
        numero: u32,
        modalita: &Modalita,
    ) -> Result<(), Errore> {
        let ident = self.id_di(indice)?;
        let dati = scrivi_modalita(numero, modalita, self.versione)?;
        self.comando(ident, pkt, &dati)
    }

    /// Seleziona la modalità `numero` con i parametri dati.
    pub fn aggiorna_modalita(&mut self, indice: u32, numero: u32, m: &Modalita) -> Result<(), Errore> {
        self.invia_modalita(id::AGGIORNA_MODALITA, indice, numero, m)
    }

    /// Salva la modalità nella memoria del dispositivo (protocollo 3).
    pub fn salva_modalita(&mut self, indice: u32, numero: u32, m: &Modalita) -> Result<(), Errore> {
        self.richiede(3, "salvataggio nella memoria del dispositivo")?;
        self.invia_modalita(id::SALVA_MODALITA, indice, numero, m)
    }

    pub fn ridimensiona_zona(&mut self, indice: u32, zona: u32, num_led: u32) -> Result<(), Errore> {
        let ident = self.id_di(indice)?;
        let mut b = Vec::with_capacity(8);
        metti_u32(&mut b, zona);
        metti_u32(&mut b, num_led);
        self.comando(ident, id::RIDIMENSIONA_ZONA, &b)
    }

    fn richiede(&self, versione: u32, cosa: &'static str) -> Result<(), Errore> {
        if self.versione < versione {
            return Err(Errore::NonSupportato(cosa));
        }
        Ok(())
    }

    pub fn profili(&mut self) -> Result<Vec<String>, Errore> {
        self.richiede(2, "profili")?;
        leggi_profili(&self.richiesta(0, id::ELENCO_PROFILI, &[])?)
    }

    fn comando_profilo(&mut self, pkt: u32, nome: &str) -> Result<(), Errore> {
        self.richiede(2, "profili")?;
        if nome.is_empty() || nome.contains(['\0', '/', '\\']) {
            return Err(Errore::Argomento("Nome del profilo non valido.".into()));
        }
        let mut b = nome.as_bytes().to_vec();
        b.push(0);
        self.comando(0, pkt, &b)
    }

    pub fn salva_profilo(&mut self, nome: &str) -> Result<(), Errore> {
        self.comando_profilo(id::SALVA_PROFILO, nome)
    }

    pub fn elimina_profilo(&mut self, nome: &str) -> Result<(), Errore> {
        self.comando_profilo(id::ELIMINA_PROFILO, nome)
    }

    /// Carica il profilo e, come richiede il protocollo, rilegge i dispositivi
    /// e riapplica la modalità attiva di ciascuno.
    pub fn carica_profilo(&mut self, nome: &str) -> Result<Vec<Dispositivo>, Errore> {
        self.comando_profilo(id::CARICA_PROFILO, nome)?;
        let dispositivi = self.dispositivi()?;
        for d in &dispositivi {
            let attiva = u32::try_from(d.modalita_attiva)
                .ok()
                .and_then(|n| d.modalita.get(n as usize).map(|m| (n, m)));
            if let Some((n, m)) = attiva {
                self.aggiorna_modalita(d.indice, n, m)?;
            }
        }
        Ok(dispositivi)
    }
}

/// Fa valere la scadenza anche se il server manda un byte alla volta.
struct ConScadenza<'a> {
    flusso: &'a TcpStream,
    fine: Instant,
}

impl io::Read for ConScadenza<'_> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        if Instant::now() >= self.fine {
            return Err(io::ErrorKind::TimedOut.into());
        }
        io::Read::read(&mut self.flusso, b)
    }
}
