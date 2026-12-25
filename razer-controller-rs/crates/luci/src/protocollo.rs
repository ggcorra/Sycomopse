//! Formato binario dell'SDK di OpenRGB: intestazioni, lettura controllata e
//! serializzazione. Nessuna funzione va in panico su dati malformati.

use crate::modello::*;
use std::fmt;
use std::io::{self, Read, Write};

/// Versione più alta che questo client sa parlare.
pub const VERSIONE_MASSIMA: u32 = 6;
pub const PORTA: u16 = 6742;
/// Stesso limite del server di OpenRGB.
pub const DIMENSIONE_MASSIMA: u32 = 8 * 1024 * 1024;

pub mod id {
    pub const NUMERO_CONTROLLER: u32 = 0;
    pub const DATI_CONTROLLER: u32 = 1;
    pub const ACK: u32 = 10;
    pub const VERSIONE_PROTOCOLLO: u32 = 40;
    pub const NOME_CLIENT: u32 = 50;
    pub const NOME_SERVER: u32 = 51;
    pub const FLAG_CLIENT: u32 = 52;
    pub const FLAG_SERVER: u32 = 53;
    pub const ELENCO_AGGIORNATO: u32 = 100;
    pub const RILEVAMENTO_COMPLETATO: u32 = 103;
    pub const ELENCO_PROFILI: u32 = 150;
    pub const SALVA_PROFILO: u32 = 151;
    pub const CARICA_PROFILO: u32 = 152;
    pub const ELIMINA_PROFILO: u32 = 153;
    pub const RIDIMENSIONA_ZONA: u32 = 1000;
    pub const AGGIORNA_LED: u32 = 1050;
    pub const AGGIORNA_ZONA: u32 = 1051;
    pub const AGGIORNA_UN_LED: u32 = 1052;
    pub const MODALITA_PERSONALIZZATA: u32 = 1100;
    pub const AGGIORNA_MODALITA: u32 = 1101;
    pub const SALVA_MODALITA: u32 = 1102;
}

#[derive(Debug)]
pub enum Errore {
    /// Il server non risponde sull'indirizzo indicato.
    Connessione(String),
    Rete(io::Error),
    Scaduto,
    /// Dati non conformi al protocollo.
    Protocollo(String),
    /// Il server ha rifiutato il comando (protocollo 6).
    Rifiutato(u32),
    /// Funzione assente nella versione del protocollo negoziata.
    NonSupportato(&'static str),
    Argomento(String),
}

impl fmt::Display for Errore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Errore::Connessione(m) => write!(f, "Impossibile collegarsi a OpenRGB: {m}"),
            Errore::Rete(e) => write!(f, "Errore di rete con OpenRGB: {e}"),
            Errore::Scaduto => write!(f, "OpenRGB non ha risposto in tempo."),
            Errore::Protocollo(m) => write!(f, "Risposta di OpenRGB non valida: {m}"),
            Errore::Rifiutato(s) => {
                let motivo = match s {
                    2 => "funzione non supportata",
                    3 => "non consentito (serve un client locale)",
                    4 => "dispositivo non valido",
                    5 => "dati non validi",
                    _ => "errore generico",
                };
                write!(f, "OpenRGB ha rifiutato il comando: {motivo}.")
            }
            Errore::NonSupportato(m) => {
                write!(f, "La versione di OpenRGB in uso non supporta: {m}.")
            }
            Errore::Argomento(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for Errore {}

impl From<io::Error> for Errore {
    fn from(e: io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut => Errore::Scaduto,
            io::ErrorKind::UnexpectedEof => {
                Errore::Protocollo("connessione chiusa a metà di un pacchetto".into())
            }
            _ => Errore::Rete(e),
        }
    }
}

fn troncato() -> Errore {
    Errore::Protocollo("dati troncati".into())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pacchetto {
    pub dispositivo: u32,
    pub id: u32,
    pub dati: Vec<u8>,
}

pub fn scrivi_pacchetto(w: &mut impl Write, dispositivo: u32, id: u32, dati: &[u8]) -> io::Result<()> {
    let mut b = Vec::with_capacity(16 + dati.len());
    b.extend_from_slice(b"ORGB");
    for v in [dispositivo, id, dati.len() as u32] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(dati);
    w.write_all(&b)
}

pub fn leggi_pacchetto(r: &mut impl Read) -> Result<Pacchetto, Errore> {
    let mut testa = [0u8; 16];
    r.read_exact(&mut testa)?;
    if &testa[..4] != b"ORGB" {
        return Err(Errore::Protocollo("intestazione senza \"ORGB\"".into()));
    }
    let parola = |i: usize| u32::from_le_bytes([testa[i], testa[i + 1], testa[i + 2], testa[i + 3]]);
    let dimensione = parola(12);
    if dimensione > DIMENSIONE_MASSIMA {
        return Err(Errore::Protocollo(format!("pacchetto troppo grande ({dimensione} byte)")));
    }
    // La memoria cresce con i dati ricevuti davvero, non con quelli dichiarati.
    let mut dati = Vec::new();
    r.take(u64::from(dimensione)).read_to_end(&mut dati)?;
    if dati.len() != dimensione as usize {
        return Err(troncato());
    }
    Ok(Pacchetto { dispositivo: parola(4), id: parola(8), dati })
}

/// Lettore con controllo dei limiti.
pub struct Cursore<'a> {
    resto: &'a [u8],
}

impl<'a> Cursore<'a> {
    pub fn nuovo(dati: &'a [u8]) -> Self {
        Cursore { resto: dati }
    }

    pub fn byte(&mut self, n: usize) -> Result<&'a [u8], Errore> {
        if n > self.resto.len() {
            return Err(troncato());
        }
        let (a, b) = self.resto.split_at(n);
        self.resto = b;
        Ok(a)
    }

    pub fn u16(&mut self) -> Result<u16, Errore> {
        let b = self.byte(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    pub fn u32(&mut self) -> Result<u32, Errore> {
        let b = self.byte(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn i32(&mut self) -> Result<i32, Errore> {
        Ok(self.u32()? as i32)
    }

    fn testo(&mut self, n: usize) -> Result<String, Errore> {
        let b = self.byte(n)?;
        let fine = b.iter().position(|&c| c == 0).unwrap_or(b.len());
        Ok(String::from_utf8_lossy(&b[..fine]).into_owned())
    }

    /// Stringa preceduta dalla lunghezza a 16 bit.
    pub fn stringa(&mut self) -> Result<String, Errore> {
        let n = self.u16()?;
        self.testo(n.into())
    }

    fn colori(&mut self) -> Result<Vec<Colore>, Errore> {
        let n = usize::from(self.u16()?);
        Ok(self
            .byte(n * 4)?
            .chunks_exact(4)
            .map(|c| Colore::nuovo(c[0], c[1], c[2]))
            .collect())
    }

    /// Elenco preceduto dal numero di elementi a 16 bit.
    fn elenco<T>(
        &mut self,
        mut elemento: impl FnMut(&mut Self) -> Result<T, Errore>,
    ) -> Result<Vec<T>, Errore> {
        let n = self.u16()?;
        let mut v = Vec::new();
        for _ in 0..n {
            v.push(elemento(self)?);
        }
        Ok(v)
    }
}

fn leggi_modalita(c: &mut Cursore, versione: u32) -> Result<Modalita, Errore> {
    let mut m = Modalita { nome: c.stringa()?, ..Modalita::default() };
    if versione < 6 {
        m.valore = c.i32()?;
    }
    m.flag = c.u32()?;
    m.velocita_min = c.u32()?;
    m.velocita_max = c.u32()?;
    if versione >= 3 {
        m.luminosita_min = c.u32()?;
        m.luminosita_max = c.u32()?;
    }
    m.colori_min = c.u32()?;
    m.colori_max = c.u32()?;
    m.velocita = c.u32()?;
    if versione >= 3 {
        m.luminosita = c.u32()?;
    }
    m.direzione = c.u32()?;
    m.modo_colore = c.u32()?;
    m.colori = c.colori()?;
    Ok(m)
}

fn leggi_matrice(c: &mut Cursore) -> Result<Option<Matrice>, Errore> {
    let lunghezza = usize::from(c.u16()?);
    if lunghezza == 0 {
        return Ok(None);
    }
    if lunghezza < 8 || (lunghezza - 8) % 4 != 0 {
        return Err(Errore::Protocollo("matrice di dimensione errata".into()));
    }
    let altezza = c.u32()?;
    let larghezza = c.u32()?;
    let mappa = c
        .byte(lunghezza - 8)?
        .chunks_exact(4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect();
    Ok(Some(Matrice { altezza, larghezza, mappa }))
}

fn leggi_segmento(c: &mut Cursore, versione: u32) -> Result<Segmento, Errore> {
    let s = Segmento {
        nome: c.stringa()?,
        tipo: TipoZona::da_codice(c.i32()?),
        inizio: c.u32()?,
        num_led: c.u32()?,
    };
    if versione >= 6 {
        leggi_matrice(c)?;
        c.u32()?; // flag
    }
    Ok(s)
}

fn leggi_zona(c: &mut Cursore, versione: u32) -> Result<Zona, Errore> {
    let mut z = Zona {
        nome: c.stringa()?,
        tipo: TipoZona::da_codice(c.i32()?),
        led_min: c.u32()?,
        led_max: c.u32()?,
        num_led: c.u32()?,
        matrice: leggi_matrice(c)?,
        segmenti: Vec::new(),
        flag: 0,
    };
    if versione >= 4 {
        z.segmenti = c.elenco(|c| leggi_segmento(c, versione))?;
    }
    if versione >= 5 {
        z.flag = c.u32()?;
    }
    if versione >= 6 {
        c.i32()?; // modalità attiva della zona
        c.elenco(|c| leggi_modalita(c, versione))?;
        c.stringa()?; // nome mostrato
    }
    Ok(z)
}

/// Interpreta la risposta a `REQUEST_CONTROLLER_DATA` (con `data_size` iniziale).
pub fn leggi_dispositivo(
    dati: &[u8],
    versione: u32,
    indice: u32,
    id: u32,
) -> Result<Dispositivo, Errore> {
    let mut c = Cursore::nuovo(dati);
    c.u32()?; // data_size
    let tipo = TipoDispositivo::da_codice(c.i32()?);
    let nome = c.stringa()?;
    let produttore = if versione >= 1 { c.stringa()? } else { String::new() };
    let descrizione = c.stringa()?;
    let versione_fw = c.stringa()?;
    let seriale = c.stringa()?;
    let posizione = c.stringa()?;
    let n_modalita = c.u16()?;
    let modalita_attiva = c.i32()?;
    let mut modalita = Vec::new();
    for _ in 0..n_modalita {
        modalita.push(leggi_modalita(&mut c, versione)?);
    }
    let zone = c.elenco(|c| leggi_zona(c, versione))?;
    let led = c.elenco(|c| {
        let nome = c.stringa()?;
        if versione < 6 {
            c.u32()?; // valore interno
        }
        Ok(Led { nome })
    })?;
    let colori = c.colori()?;
    let mut flag = 0;
    if versione >= 5 {
        c.elenco(|c| c.stringa())?; // nomi alternativi dei LED
        flag = c.u32()?;
    }
    if versione >= 6 {
        c.stringa()?; // nome mostrato
        let n = c.u32()?;
        c.byte(n as usize)?; // configurazione JSON
    }
    Ok(Dispositivo {
        indice,
        id,
        nome,
        produttore,
        descrizione,
        versione: versione_fw,
        seriale,
        posizione,
        tipo,
        modalita,
        modalita_attiva,
        zone,
        led,
        colori,
        flag,
    })
}

pub fn leggi_profili(dati: &[u8]) -> Result<Vec<String>, Errore> {
    let mut c = Cursore::nuovo(dati);
    c.u32()?; // data_size
    c.elenco(|c| c.stringa())
}

pub(crate) fn metti_u16(b: &mut Vec<u8>, v: u16) {
    b.extend_from_slice(&v.to_le_bytes());
}

pub(crate) fn metti_u32(b: &mut Vec<u8>, v: u32) {
    b.extend_from_slice(&v.to_le_bytes());
}

pub(crate) fn metti_colori(b: &mut Vec<u8>, colori: &[Colore]) -> Result<(), Errore> {
    let n = u16::try_from(colori.len())
        .map_err(|_| Errore::Argomento("Troppi colori.".into()))?;
    metti_u16(b, n);
    for c in colori {
        b.extend_from_slice(&[c.r, c.g, c.b, 0]);
    }
    Ok(())
}

/// Antepone `data_size`, che comprende i suoi stessi 4 byte.
pub(crate) fn con_dimensione(corpo: Vec<u8>) -> Vec<u8> {
    let mut b = Vec::with_capacity(corpo.len() + 4);
    metti_u32(&mut b, corpo.len() as u32 + 4);
    b.extend(corpo);
    b
}

/// Dati di `UPDATEMODE` / `SAVEMODE`.
pub fn scrivi_modalita(indice: u32, m: &Modalita, versione: u32) -> Result<Vec<u8>, Errore> {
    let mut b = Vec::new();
    metti_u32(&mut b, indice);
    let lunghezza = u16::try_from(m.nome.len() + 1)
        .map_err(|_| Errore::Argomento("Nome della modalità troppo lungo.".into()))?;
    metti_u16(&mut b, lunghezza);
    b.extend_from_slice(m.nome.as_bytes());
    b.push(0);
    if versione < 6 {
        metti_u32(&mut b, m.valore as u32);
    }
    metti_u32(&mut b, m.flag);
    metti_u32(&mut b, m.velocita_min);
    metti_u32(&mut b, m.velocita_max);
    if versione >= 3 {
        metti_u32(&mut b, m.luminosita_min);
        metti_u32(&mut b, m.luminosita_max);
    }
    metti_u32(&mut b, m.colori_min);
    metti_u32(&mut b, m.colori_max);
    metti_u32(&mut b, m.velocita);
    if versione >= 3 {
        metti_u32(&mut b, m.luminosita);
    }
    metti_u32(&mut b, m.direzione);
    metti_u32(&mut b, m.modo_colore);
    metti_colori(&mut b, &m.colori)?;
    Ok(con_dimensione(b))
}
