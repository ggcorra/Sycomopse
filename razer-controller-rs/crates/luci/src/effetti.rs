//! Effetti calcolati in software, sincronizzati su tutte le uscite.

use crate::client::Client;
use crate::modello::{Colore, Dispositivo};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Posizione di un LED nel suo dispositivo, da 0.0 a 1.0.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PosizioneLed {
    pub x: f32,
    pub y: f32,
}

/// Qualsiasi cosa abbia dei LED pilotabili uno per uno.
pub trait Uscita: Send {
    fn led(&self) -> Vec<PosizioneLed>;
    /// Un colore per ogni posizione restituita da [`Uscita::led`].
    fn applica(&mut self, colori: &[Colore]);
    /// Falso se l'ultimo fotogramma non è arrivato: il motore lo rimanda.
    fn riuscita(&self) -> bool {
        true
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Effetto {
    Fisso(Colore),
    Respiro(Colore),
    Arcobaleno,
    /// Una banda luminosa di quel colore che scorre da sinistra a destra.
    Onda(Colore),
    /// Passa da un colore al successivo; se vuoto usa l'arcobaleno.
    CicloColori(Vec<Colore>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Impostazioni {
    pub effetto: Effetto,
    /// 0.0 - 1.0
    pub luminosita: f32,
    /// Cicli al secondo (un colore al secondo per il ciclo colori).
    pub velocita: f32,
    /// Limite di fotogrammi al secondo (1 - 120).
    pub fps: u32,
}

impl Default for Impostazioni {
    fn default() -> Self {
        Impostazioni { effetto: Effetto::Arcobaleno, luminosita: 1.0, velocita: 0.25, fps: 30 }
    }
}

fn tinta(h: f64) -> Colore {
    let h = h.rem_euclid(1.0) * 6.0;
    let su = ((h.fract()) * 255.0).round() as u8;
    let giu = 255 - su;
    match h as u8 {
        0 => Colore::nuovo(255, su, 0),
        1 => Colore::nuovo(giu, 255, 0),
        2 => Colore::nuovo(0, 255, su),
        3 => Colore::nuovo(0, giu, 255),
        4 => Colore::nuovo(su, 0, 255),
        _ => Colore::nuovo(255, 0, giu),
    }
}

fn miscela(a: Colore, b: Colore, f: f64) -> Colore {
    let c = |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * f).round() as u8;
    Colore::nuovo(c(a.r, b.r), c(a.g, b.g), c(a.b, b.b))
}

/// Colori di un fotogramma al tempo `t` (secondi). Funzione pura.
pub fn calcola(imp: &Impostazioni, t: f64, led: &[PosizioneLed]) -> Vec<Colore> {
    let fase = t * f64::from(imp.velocita);
    let fase = if fase.is_finite() { fase } else { 0.0 };
    let giro = std::f64::consts::TAU;
    led.iter()
        .map(|p| {
            let x = f64::from(p.x);
            let c = match &imp.effetto {
                Effetto::Fisso(c) => *c,
                Effetto::Respiro(c) => c.scala((0.5 - 0.5 * (fase * giro).cos()) as f32),
                Effetto::Arcobaleno => tinta(fase - x),
                Effetto::Onda(c) => c.scala((0.5 + 0.5 * ((x - fase) * giro).cos()) as f32),
                Effetto::CicloColori(v) if v.is_empty() => tinta(fase / 6.0),
                Effetto::CicloColori(v) => {
                    let pos = fase.rem_euclid(v.len() as f64);
                    let i = (pos as usize).min(v.len() - 1);
                    miscela(v[i], v[(i + 1) % v.len()], pos - i as f64)
                }
            };
            c.scala(imp.luminosita)
        })
        .collect()
}

struct Stato {
    impostazioni: Impostazioni,
    ferma: bool,
}

type Condiviso = Arc<(Mutex<Stato>, Condvar)>;

fn blocca<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Esegue un effetto in un thread; si ferma con [`Motore::ferma`] o con il drop.
pub struct Motore {
    condiviso: Condiviso,
    thread: Option<JoinHandle<Vec<Box<dyn Uscita>>>>,
}

impl Motore {
    pub fn avvia(uscite: Vec<Box<dyn Uscita>>, impostazioni: Impostazioni) -> Motore {
        let condiviso: Condiviso =
            Arc::new((Mutex::new(Stato { impostazioni, ferma: false }), Condvar::new()));
        let c = condiviso.clone();
        let thread = std::thread::spawn(move || ciclo(c, uscite));
        Motore { condiviso, thread: Some(thread) }
    }

    /// Cambia effetto, luminosità, velocità o fps senza fermare il motore.
    pub fn imposta(&self, impostazioni: Impostazioni) {
        blocca(&self.condiviso.0).impostazioni = impostazioni;
        self.condiviso.1.notify_all();
    }

    fn arresta(&mut self) -> Vec<Box<dyn Uscita>> {
        blocca(&self.condiviso.0).ferma = true;
        self.condiviso.1.notify_all();
        self.thread.take().and_then(|t| t.join().ok()).unwrap_or_default()
    }

    /// Ferma il thread e restituisce le uscite.
    pub fn ferma(mut self) -> Vec<Box<dyn Uscita>> {
        self.arresta()
    }
}

impl Drop for Motore {
    fn drop(&mut self) {
        self.arresta();
    }
}

fn ciclo(c: Condiviso, mut uscite: Vec<Box<dyn Uscita>>) -> Vec<Box<dyn Uscita>> {
    let inizio = Instant::now();
    let posizioni: Vec<_> = uscite.iter().map(|u| u.led()).collect();
    let mut ultimi: Vec<Vec<Colore>> = vec![Vec::new(); uscite.len()];
    loop {
        let partenza = Instant::now();
        let imp = {
            let s = blocca(&c.0);
            if s.ferma {
                break;
            }
            s.impostazioni.clone()
        };
        // Lo stesso istante per tutte le uscite: restano sincronizzate.
        let t = inizio.elapsed().as_secs_f64();
        for ((u, p), u_prima) in uscite.iter_mut().zip(&posizioni).zip(&mut ultimi) {
            let colori = calcola(&imp, t, p);
            // Un effetto fermo non viene rimandato in continuazione.
            if *u_prima != colori || !u.riuscita() {
                u.applica(&colori);
                *u_prima = colori;
            }
        }
        let periodo = Duration::from_secs(1) / imp.fps.clamp(1, 120);
        let s = blocca(&c.0);
        let resta = periodo.saturating_sub(partenza.elapsed());
        let _ = c.1.wait_timeout_while(s, resta, |s| !s.ferma && s.impostazioni == imp);
        // Anche con impostazioni appena cambiate si rispetta il limite di fps.
        let resta = periodo.saturating_sub(partenza.elapsed());
        let s = blocca(&c.0);
        let _ = c.1.wait_timeout_while(s, resta, |s| !s.ferma);
    }
    uscite
}

/// Posizioni dei LED di un dispositivo: matrici in 2D, il resto in fila.
pub fn posizioni_dispositivo(d: &Dispositivo) -> Vec<PosizioneLed> {
    let totale = d.led.len().max(d.colori.len());
    let lungo = |i: usize, n: usize| if n > 1 { i as f32 / (n - 1) as f32 } else { 0.5 };
    let mut p: Vec<_> = (0..totale)
        .map(|i| PosizioneLed { x: lungo(i, totale), y: 0.5 })
        .collect();
    let mut inizio = 0usize;
    for z in &d.zone {
        let n = z.num_led as usize;
        for (i, led) in p.iter_mut().skip(inizio).take(n).enumerate() {
            *led = PosizioneLed { x: lungo(i, n), y: 0.5 };
        }
        if let Some(m) = z.matrice.as_ref().filter(|m| m.larghezza > 0) {
            let w = m.larghezza as usize;
            for (cella, &led) in m.mappa.iter().enumerate() {
                let led = led as usize;
                if led < n {
                    if let Some(dest) = p.get_mut(inizio + led) {
                        *dest = PosizioneLed {
                            x: lungo(cella % w, w),
                            y: lungo(cella / w, m.altezza as usize),
                        };
                    }
                }
            }
        }
        inizio = inizio.saturating_add(n);
    }
    p
}

/// Un dispositivo di OpenRGB come uscita del motore. Il client è condiviso tra
/// tutte le uscite.
pub struct UscitaOpenRgb {
    client: Arc<Mutex<Client>>,
    indice: u32,
    posizioni: Vec<PosizioneLed>,
    errore: Arc<Mutex<Option<String>>>,
}

impl UscitaOpenRgb {
    /// Mette il dispositivo in modalità software.
    pub fn nuova(client: Arc<Mutex<Client>>, d: &Dispositivo) -> Result<Self, crate::Errore> {
        blocca(&client).modalita_personalizzata(d.indice)?;
        Ok(UscitaOpenRgb {
            client,
            indice: d.indice,
            posizioni: posizioni_dispositivo(d),
            errore: Arc::default(),
        })
    }

    /// Ultimo errore di invio (vuoto se l'ultimo fotogramma è arrivato).
    pub fn errore(&self) -> Arc<Mutex<Option<String>>> {
        self.errore.clone()
    }
}

impl Uscita for UscitaOpenRgb {
    fn led(&self) -> Vec<PosizioneLed> {
        self.posizioni.clone()
    }

    fn riuscita(&self) -> bool {
        blocca(&self.errore).is_none()
    }

    fn applica(&mut self, colori: &[Colore]) {
        let mut client = blocca(&self.client);
        // Dopo un errore di rete si riprova con una connessione nuova.
        let esito = if client.interrotto() {
            client
                .ricollega()
                .and_then(|()| client.modalita_personalizzata(self.indice))
        } else {
            Ok(())
        }
        .and_then(|()| client.aggiorna_led(self.indice, colori));
        drop(client);
        *blocca(&self.errore) = esito.err().map(|e| e.to_string());
    }
}
