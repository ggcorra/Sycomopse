//! Pagina "Illuminazione": stato, worker e disegno.
//!
//! * [`lavoro`]: il thread che parla con OpenRGB ed esegue gli effetti;
//! * [`disegno`]: la pagina;
//! * le periferiche gestite dall'app (mouse) arrivano come [`LuceEsterna`].

mod disegno;
mod lavoro;
#[cfg(test)]
mod tests;

use crate::impostazioni::{self, Bozze, Impostazione};
use crate::settings::{read_json, write_atomic};
use eframe::egui;
use lavoro::{Ambiente, Comando, Evento, Foto, Lavoro};
use luci::{Colore, Effetto, Impostazioni, Modalita};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

/// Un dispositivo le cui luci sono pilotate dall'app, non da OpenRGB.
#[derive(Clone, Debug)]
pub struct LuceEsterna {
    pub chiave: String,
    pub nome: String,
    pub impostazioni: Vec<Impostazione>,
}

#[derive(Debug, Default)]
pub struct RispostaLuci {
    pub indietro: bool,
    /// (chiave del dispositivo, id dell'impostazione, valore).
    pub modifiche: Vec<(String, String, Value)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum Tipo {
    Fisso,
    Respiro,
    #[default]
    Arcobaleno,
    Onda,
    Ciclo,
}

/// Scelte dell'effetto globale, salvate in `luci.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Scelte {
    tipo: Tipo,
    colore: Colore,
    ciclo: Vec<Colore>,
    /// 0.0 - 1.0
    luminosita: f32,
    /// Cicli al secondo.
    velocita: f32,
    /// Dispositivi lasciati fuori: quelli nuovi sono inclusi.
    esclusi: BTreeSet<String>,
}

impl Default for Scelte {
    fn default() -> Self {
        Scelte {
            tipo: Tipo::default(),
            colore: Colore::nuovo(0, 128, 255),
            ciclo: vec![
                Colore::nuovo(255, 0, 0),
                Colore::nuovo(0, 255, 0),
                Colore::nuovo(0, 0, 255),
            ],
            luminosita: 1.0,
            velocita: 0.24,
            esclusi: BTreeSet::new(),
        }
    }
}

impl Scelte {
    fn impostazioni(&self) -> Impostazioni {
        let effetto = match self.tipo {
            Tipo::Fisso => Effetto::Fisso(self.colore),
            Tipo::Respiro => Effetto::Respiro(self.colore),
            Tipo::Arcobaleno => Effetto::Arcobaleno,
            Tipo::Onda => Effetto::Onda(self.colore),
            Tipo::Ciclo => Effetto::CicloColori(self.ciclo.clone()),
        };
        Impostazioni {
            effetto,
            luminosita: self.luminosita,
            velocita: self.velocita,
            fps: 30,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
enum Sezione {
    #[default]
    Tutte,
    OpenRgb(String),
    Esterna(String),
}

/// Modifiche non ancora inviate sulla pagina di un dispositivo OpenRGB.
#[derive(Default)]
struct Bozza {
    dispositivo: String,
    modalita: Option<(usize, Modalita)>,
    colore_zona: HashMap<u32, [u8; 3]>,
    num_led: HashMap<u32, i64>,
}

pub struct LuciUi {
    percorso: PathBuf,
    ambiente: Ambiente,
    lavoro: Option<Lavoro>,
    foto: Foto,
    /// Comandi inviati al worker e non ancora conclusi.
    in_attesa: u32,
    /// Ultimo esito: testo e se è andato bene.
    messaggio: Option<(String, bool)>,
    scelte: Scelte,
    salvate: Scelte,
    sezione: Sezione,
    bozza: Bozza,
    bozze_esterne: HashMap<String, Bozze>,
    pennello: [u8; 3],
    nome_profilo: String,
    conferma: Option<(lavoro::AzioneProfilo, String)>,
}

impl LuciUi {
    /// `percorso` è il file `luci.json`, accanto alle impostazioni dell'app.
    pub fn new(percorso: PathBuf) -> Self {
        let scelte: Scelte = read_json(&percorso)
            .ok()
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default();
        Self {
            percorso,
            ambiente: Ambiente::default(),
            lavoro: None,
            foto: Foto::default(),
            in_attesa: 0,
            messaggio: None,
            salvate: scelte.clone(),
            scelte,
            sezione: Sezione::Tutte,
            bozza: Bozza::default(),
            bozze_esterne: HashMap::new(),
            pennello: [255, 0, 0],
            nome_profilo: String::new(),
            conferma: None,
        }
    }

    /// Dettaglio mostrato nella scheda del selettore.
    pub fn dettaglio(&self) -> String {
        match (self.foto.in_corso, self.foto.collegato) {
            (true, _) => "Effetto attivo".into(),
            (false, true) => format!("OpenRGB: {} dispositivi", self.foto.dispositivi.len()),
            (false, false) => String::new(),
        }
    }

    /// Chiamata quando si apre la pagina dal selettore.
    pub fn apri(&mut self) {
        if self.lavoro.is_none() {
            self.lavoro = Some(Lavoro::avvia(self.ambiente));
        }
        self.invia(Comando::Cerca);
    }

    /// Riceve gli eventi del worker; chiamata a ogni frame, anche a pagina
    /// chiusa. Ritorna `true` se serve ridisegnare spesso.
    pub fn aggiorna(&mut self) -> bool {
        while let Some(evento) = self.lavoro.as_ref().and_then(|l| l.rx.try_recv().ok()) {
            match evento {
                Evento::Foto(foto) => self.foto = *foto,
                Evento::Fatto(esito) => {
                    self.in_attesa = self.in_attesa.saturating_sub(1);
                    // I controlli tornano ai valori riletti dal dispositivo.
                    self.bozza.modalita = None;
                    self.bozza.num_led.clear();
                    match esito {
                        Ok(Some(testo)) => self.messaggio = Some((testo, true)),
                        Ok(None) => {}
                        Err(testo) => self.messaggio = Some((testo, false)),
                    }
                }
            }
        }
        self.in_attesa > 0
    }

    /// Disegna la pagina.
    pub fn disegna(&mut self, ctx: &egui::Context, esterne: &[LuceEsterna]) -> RispostaLuci {
        let risposta = disegno::pagina(self, ctx, esterne);
        // Si salva a trascinamento finito, non a ogni fotogramma.
        if self.scelte != self.salvate && !ctx.input(|i| i.pointer.any_down()) {
            self.salva();
        }
        risposta
    }

    /// Ferma i thread prima della chiusura dell'app.
    pub fn chiudi(&mut self) {
        if self.scelte != self.salvate {
            self.salva();
        }
        if let Some(lavoro) = self.lavoro.take() {
            lavoro.chiudi();
        }
    }

    fn salva(&mut self) {
        self.salvate = self.scelte.clone();
        if let Some(cartella) = self.percorso.parent() {
            let _ = std::fs::create_dir_all(cartella);
        }
        let salvato = serde_json::to_value(&self.scelte)
            .map_err(std::io::Error::from)
            .and_then(|v| write_atomic(&self.percorso, &v));
        if let Err(e) = salvato {
            self.messaggio = Some((format!("Salvataggio non riuscito: {e}"), false));
        }
    }

    fn invia(&mut self, comando: Comando) {
        let Some(lavoro) = &self.lavoro else {
            return;
        };
        if !matches!(comando, Comando::Regola(_)) {
            self.in_attesa += 1;
            self.messaggio = None;
        }
        lavoro.invia(comando);
    }
}

/// Impostazioni da scrivere per dare un colore fisso a una periferica esterna:
/// la prima voce colore scrivibile, preceduta dalla modalità fissa se esiste.
fn modifiche_fisso(esterna: &LuceEsterna, colore: Colore) -> Vec<(String, String, Value)> {
    let voci = &esterna.impostazioni;
    let Some(voce) = voci.iter().find(|v| v.kind == "color" && v.writable) else {
        return Vec::new();
    };
    let mut modifiche = Vec::new();
    let id_modalita = match voce.id.rsplit_once('.') {
        Some((prefisso, _)) => format!("{prefisso}.mode"),
        None => "mode".into(),
    };
    let fissa = |testo: &str| {
        ["static", "statico", "fisso"]
            .iter()
            .any(|nome| testo.eq_ignore_ascii_case(nome))
    };
    if let Some(modalita) = voci
        .iter()
        .find(|v| v.id == id_modalita && v.kind == "select" && v.writable)
    {
        let opzione = modalita
            .options
            .iter()
            .find(|o| fissa(&o.label) || o.value.as_str().is_some_and(fissa));
        if let Some(opzione) = opzione.filter(|o| o.value != modalita.value) {
            modifiche.push((
                esterna.chiave.clone(),
                modalita.id.clone(),
                opzione.value.clone(),
            ));
        }
    }
    let valore = impostazioni::valore_colore(&voce.value, [colore.r, colore.g, colore.b]);
    modifiche.push((esterna.chiave.clone(), voce.id.clone(), valore));
    modifiche
}
