//! Test con un server OpenRGB finto (protocollo 4, senza ACK).

use super::lavoro::{identificativi, Ambiente, Azione, AzioneProfilo, Comando};
use super::*;
use crate::ui::theme;
use luci::protocollo::{id, leggi_pacchetto, scrivi_pacchetto};
use serde_json::json;
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// ---------------------------------------------------------------------------
// Server finto
// ---------------------------------------------------------------------------

#[derive(Default)]
struct B(Vec<u8>);

impl B {
    fn u16(&mut self, v: u16) {
        self.0.extend(v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes());
    }
    fn s(&mut self, s: &str) {
        self.u16(s.len() as u16 + 1);
        self.0.extend(s.as_bytes());
        self.0.push(0);
    }
    fn con_dimensione(self) -> Vec<u8> {
        let mut b = B::default();
        b.u32(self.0.len() as u32 + 4);
        b.0.extend(self.0);
        b.0
    }
}

#[derive(Clone)]
struct Finto {
    nome: String,
    tipo: u32,
    /// (nome, flag, modo colore)
    modi: Vec<(&'static str, u32, u32)>,
    /// (nome, led min, led max, led, larghezza della matrice o 0)
    zone: Vec<(&'static str, u32, u32, u32, u32)>,
}

fn tastiera(nome: &str) -> Finto {
    Finto {
        nome: nome.into(),
        tipo: 5,
        modi: vec![
            ("Direct", 1 << 5, 1),
            ("Static", 1 << 6 | 1 << 8, 2),
            (
                "Spectrum Wave",
                1 | 1 << 1 | 1 << 2 | 1 << 4 | 1 << 6 | 1 << 7 | 1 << 8,
                2,
            ),
        ],
        zone: vec![("Tasti", 126, 126, 126, 21), ("Logo", 1, 1, 1, 0)],
    }
}

fn scheda_madre(nome: &str) -> Finto {
    Finto {
        nome: nome.into(),
        tipo: 0,
        modi: vec![("Direct", 1 << 5, 1)],
        zone: vec![("ARGB 1", 0, 120, 60, 0), ("Scheda", 8, 8, 8, 0)],
    }
}

fn dati(f: &Finto) -> Vec<u8> {
    let mut b = B::default();
    b.u32(f.tipo);
    for s in [f.nome.as_str(), "Marca", "desc", "1.0", "", &f.nome] {
        b.s(s);
    }
    b.u16(f.modi.len() as u16);
    // La modalità attiva è l'ultima, per mostrare tutti i parametri.
    b.u32(f.modi.len() as u32 - 1);
    for (nome, flag, colore) in &f.modi {
        b.s(nome);
        // valore, flag, velocità min/max, luminosità min/max, colori min/max
        for v in [0, *flag, 200, 10, 0, 100, 1, 4, 105, 80, 1, *colore] {
            b.u32(v);
        }
        b.u16(1);
        b.u32(0x00ff_8000);
    }
    b.u16(f.zone.len() as u16);
    for (nome, min, max, num, larghezza) in &f.zone {
        b.s(nome);
        for v in [if *larghezza > 0 { 2 } else { 1 }, *min, *max, *num] {
            b.u32(v);
        }
        if *larghezza > 0 {
            let altezza = num.div_ceil(*larghezza);
            b.u16((8 + altezza * larghezza * 4) as u16);
            b.u32(altezza);
            b.u32(*larghezza);
            for cella in 0..altezza * larghezza {
                b.u32(if cella < *num { cella } else { u32::MAX });
            }
        } else {
            b.u16(0);
        }
        b.u16(0); // segmenti
    }
    let totale: u32 = f.zone.iter().map(|z| z.3).sum();
    b.u16(totale as u16);
    for i in 0..totale {
        b.s(&format!("LED {i}"));
        b.u32(0);
    }
    b.u16(totale as u16);
    for i in 0..totale {
        b.u32(0x0000_00ff + (i % 200) * 0x100);
    }
    b.con_dimensione()
}

#[derive(Default)]
struct Dati {
    dispositivi: Vec<Finto>,
    profili: Vec<String>,
    /// (dispositivo, id del pacchetto, dati)
    ricevuti: Vec<(u32, u32, Vec<u8>)>,
    flussi: Vec<TcpStream>,
}

struct Server {
    indirizzo: SocketAddr,
    dati: Arc<Mutex<Dati>>,
    spento: Arc<AtomicBool>,
}

impl Server {
    fn avvia(dispositivi: Vec<Finto>) -> Server {
        Server::su("127.0.0.1:0".parse().unwrap(), dispositivi)
    }

    fn su(indirizzo: SocketAddr, dispositivi: Vec<Finto>) -> Server {
        let ascolto = TcpListener::bind(indirizzo).unwrap();
        ascolto.set_nonblocking(true).unwrap();
        let indirizzo = ascolto.local_addr().unwrap();
        let dati = Arc::new(Mutex::new(Dati {
            dispositivi,
            profili: vec!["Gioco".into(), "Notte".into()],
            ..Dati::default()
        }));
        let spento = Arc::new(AtomicBool::new(false));
        let (d, s) = (dati.clone(), spento.clone());
        std::thread::spawn(move || {
            while !s.load(Ordering::SeqCst) {
                match ascolto.accept() {
                    Ok((flusso, _)) => {
                        flusso.set_nonblocking(false).unwrap();
                        d.lock().unwrap().flussi.push(flusso.try_clone().unwrap());
                        let d = d.clone();
                        std::thread::spawn(move || servi(flusso, d));
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(5)),
                }
            }
        });
        Server {
            indirizzo,
            dati,
            spento,
        }
    }

    fn spegni(&self) {
        self.spento.store(true, Ordering::SeqCst);
        for f in self.dati.lock().unwrap().flussi.drain(..) {
            let _ = f.shutdown(Shutdown::Both);
        }
        std::thread::sleep(Duration::from_millis(50));
    }

    fn cambia_elenco(&self, dispositivi: Vec<Finto>) {
        let mut d = self.dati.lock().unwrap();
        d.dispositivi = dispositivi;
        for f in &mut d.flussi {
            let _ = scrivi_pacchetto(f, 0, id::ELENCO_AGGIORNATO, &[]);
        }
    }

    fn quanti(&self, pkt: u32) -> usize {
        let d = self.dati.lock().unwrap();
        d.ricevuti.iter().filter(|p| p.1 == pkt).count()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.spegni();
    }
}

fn servi(mut s: TcpStream, dati_server: Arc<Mutex<Dati>>) {
    while let Ok(p) = leggi_pacchetto(&mut s) {
        let mut d = dati_server.lock().unwrap();
        let risposta = match p.id {
            id::VERSIONE_PROTOCOLLO => Some(4u32.to_le_bytes().to_vec()),
            id::NUMERO_CONTROLLER => Some((d.dispositivi.len() as u32).to_le_bytes().to_vec()),
            id::DATI_CONTROLLER => d.dispositivi.get(p.dispositivo as usize).map(dati),
            id::ELENCO_PROFILI => {
                let mut b = B::default();
                b.u16(d.profili.len() as u16);
                for n in &d.profili {
                    b.s(n);
                }
                Some(b.con_dimensione())
            }
            id::SALVA_PROFILO | id::ELIMINA_PROFILO => {
                let nome = String::from_utf8_lossy(&p.dati[..p.dati.len() - 1]).into_owned();
                d.profili.retain(|n| *n != nome);
                if p.id == id::SALVA_PROFILO {
                    d.profili.push(nome);
                }
                None
            }
            _ => None,
        };
        d.ricevuti.push((p.dispositivo, p.id, p.dati));
        if let Some(r) = risposta {
            let _ = scrivi_pacchetto(&mut s, p.dispositivo, p.id, &r);
        }
    }
}

// ---------------------------------------------------------------------------
// Aiuti
// ---------------------------------------------------------------------------

/// Cartella di prova: i test non toccano mai quella dell'utente.
fn cartella(nome: &str) -> PathBuf {
    let c = std::env::temp_dir().join(format!("mcc-luci-{}-{nome}", std::process::id()));
    let _ = std::fs::remove_dir_all(&c);
    c
}

fn luci_con(cartella: &Path, indirizzo: SocketAddr) -> LuciUi {
    let mut ui = LuciUi::new(cartella.join("luci.json"));
    ui.ambiente = Ambiente {
        indirizzo,
        trova: || None,
        avvia: |_, _| Err("nei test non si avvia nulla".into()),
    };
    ui
}

fn aspetta(ui: &mut LuciUi, cosa: &str, pronto: impl Fn(&LuciUi) -> bool) {
    let fine = Instant::now() + Duration::from_secs(10);
    loop {
        let attesa = ui.aggiorna();
        if !attesa && pronto(ui) {
            return;
        }
        assert!(Instant::now() < fine, "scaduto: {cosa}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn aspetta_server(server: &Server, pkt: u32, oltre: usize) {
    let fine = Instant::now() + Duration::from_secs(5);
    while server.quanti(pkt) <= oltre {
        assert!(Instant::now() < fine, "nessun pacchetto {pkt}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn mouse_esterno() -> LuceEsterna {
    let impostazioni = serde_json::from_value(json!([
        {"id": "lighting.0.mode", "group": "Illuminazione", "label": "Logo: effetto",
         "kind": "select", "value": "Wave", "writable": true,
         "options": [{"value": "Wave", "label": "Onda"}, {"value": "Static", "label": "Fisso"}]},
        {"id": "lighting.0.color", "group": "Illuminazione", "label": "Logo: colore",
         "kind": "color", "value": null, "writable": true,
         "note": "Il mouse non permette di rileggere questo valore: è mostrato l'ultimo scritto."},
        {"id": "dongleLight", "group": "Illuminazione", "label": "LED del ricevitore",
         "kind": "select", "value": 1, "writable": true,
         "options": [{"value": 0, "label": "Spento"}, {"value": 1, "label": "Frequenza di polling"}]}
    ]))
    .unwrap();
    LuceEsterna {
        chiave: "mouse".into(),
        nome: "DeathAdder V3 Pro".into(),
        impostazioni,
    }
}

// ---------------------------------------------------------------------------
// Logica
// ---------------------------------------------------------------------------

#[test]
fn colore_fisso_sulle_periferiche_esterne() {
    let esterna = mouse_esterno();
    let m = modifiche_fisso(&esterna, Colore::nuovo(1, 2, 3));
    assert_eq!(
        m,
        [
            ("mouse".into(), "lighting.0.mode".into(), json!("Static")),
            ("mouse".into(), "lighting.0.color".into(), json!("#010203")),
        ]
    );
    let mut sola_lettura = esterna;
    sola_lettura.impostazioni[1].writable = false;
    assert!(modifiche_fisso(&sola_lettura, Colore::NERO).is_empty());
}

#[test]
fn scelte_salvate_in_luci_json() {
    let dir = cartella("scelte");
    let mut ui = LuciUi::new(dir.join("luci.json"));
    assert_eq!(ui.scelte, Scelte::default());
    ui.scelte.tipo = Tipo::Ciclo;
    ui.scelte.esclusi.insert("app:mouse".into());
    ui.chiudi();
    let riletta = LuciUi::new(dir.join("luci.json"));
    assert_eq!(riletta.scelte, ui.scelte);
    assert!(riletta.lavoro.is_none(), "nessun effetto parte all'avvio");
    std::fs::write(dir.join("luci.json"), "rotto").unwrap();
    assert_eq!(LuciUi::new(dir.join("luci.json")).scelte, Scelte::default());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn collegamento_effetto_e_server_che_sparisce() {
    let dir = cartella("effetto");
    let server = Server::avvia(vec![tastiera("Tastiera"), scheda_madre("Scheda")]);
    let indirizzo = server.indirizzo;
    let mut ui = luci_con(&dir, indirizzo);
    ui.apri();
    aspetta(&mut ui, "collegamento", |ui| ui.foto.collegato);
    assert_eq!(ui.foto.dispositivi.len(), 2);
    assert_eq!(ui.foto.profili.as_deref().unwrap(), ["Gioco", "Notte"]);
    assert_eq!(server.quanti(id::AGGIORNA_LED), 0);

    // Solo il primo dispositivo è incluso.
    let ids = identificativi(&ui.foto.dispositivi);
    ui.invia(Comando::Avvia {
        impostazioni: Impostazioni::default(),
        esclusi: [ids[1].clone()].into(),
    });
    aspetta(&mut ui, "avvio", |ui| ui.foto.in_corso);
    aspetta_server(&server, id::AGGIORNA_LED, 3);
    assert!(server
        .dati
        .lock()
        .unwrap()
        .ricevuti
        .iter()
        .filter(|p| p.1 == id::AGGIORNA_LED)
        .all(|p| p.0 == 0));
    // Mai nella memoria del dispositivo.
    assert_eq!(server.quanti(id::SALVA_MODALITA), 0);
    assert!(!ui.aggiorna(), "nessun comando in sospeso");

    ui.invia(Comando::Ferma);
    aspetta(&mut ui, "arresto", |ui| !ui.foto.in_corso);
    std::thread::sleep(Duration::from_millis(100));
    let fermi = server.quanti(id::AGGIORNA_LED);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(server.quanti(id::AGGIORNA_LED), fermi);

    // L'elenco cambia mentre l'effetto è attivo.
    ui.invia(Comando::Avvia {
        impostazioni: Impostazioni::default(),
        esclusi: Default::default(),
    });
    aspetta(&mut ui, "riavvio", |ui| ui.foto.in_corso);
    server.cambia_elenco(vec![tastiera("Tastiera")]);
    aspetta(&mut ui, "elenco nuovo", |ui| ui.foto.dispositivi.len() == 1);

    server.spegni();
    aspetta(&mut ui, "server sparito", |ui| !ui.foto.collegato);
    assert!(ui.foto.dispositivi.is_empty());
    assert!(ui.foto.problema.is_some());

    // Al ritorno ci si ricollega e l'effetto riparte da solo.
    drop(server);
    let server = Server::su(indirizzo, vec![tastiera("Tastiera")]);
    aspetta(&mut ui, "ritorno", |ui| ui.foto.collegato);
    assert!(ui.foto.in_corso);
    aspetta_server(&server, id::AGGIORNA_LED, 0);

    let inizio = Instant::now();
    ui.chiudi();
    assert!(inizio.elapsed() < Duration::from_secs(2));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn comandi_su_dispositivo_e_profili() {
    let dir = cartella("comandi");
    let server = Server::avvia(vec![tastiera("Tastiera")]);
    let mut ui = luci_con(&dir, server.indirizzo);
    ui.apri();
    aspetta(&mut ui, "collegamento", |ui| ui.foto.collegato);
    let ident = identificativi(&ui.foto.dispositivi)[0].clone();

    ui.invia(Comando::Avvia {
        impostazioni: Impostazioni::default(),
        esclusi: Default::default(),
    });
    aspetta(&mut ui, "avvio", |ui| ui.foto.in_corso);
    let modalita = ui.foto.dispositivi[0].modalita[1].clone();
    ui.invia(Comando::Dispositivo(
        ident.clone(),
        Azione::Modalita {
            numero: 1,
            modalita,
            salva: true,
        },
    ));
    aspetta(&mut ui, "modalità", |ui| !ui.foto.in_corso);
    assert!(ui.messaggio.as_ref().unwrap().0.contains("fermato"));
    assert_eq!(server.quanti(id::AGGIORNA_MODALITA), 1);
    assert_eq!(server.quanti(id::SALVA_MODALITA), 1);

    for azione in [
        Azione::Zona {
            zona: 1,
            colore: Colore::NERO,
        },
        Azione::Led {
            led: 3,
            colore: Colore::NERO,
        },
        Azione::Ridimensiona {
            zona: 0,
            num_led: 10,
        },
    ] {
        ui.invia(Comando::Dispositivo(ident.clone(), azione));
    }
    aspetta(&mut ui, "zone", |_| true);
    assert_eq!(server.quanti(id::AGGIORNA_ZONA), 1);
    assert_eq!(server.quanti(id::AGGIORNA_UN_LED), 1);
    assert_eq!(server.quanti(id::RIDIMENSIONA_ZONA), 1);

    ui.invia(Comando::Profilo(AzioneProfilo::Salva, "Nuovo".into()));
    ui.invia(Comando::Profilo(AzioneProfilo::Elimina, "Gioco".into()));
    ui.invia(Comando::Profilo(AzioneProfilo::Carica, "Notte".into()));
    aspetta(&mut ui, "profili", |_| true);
    assert_eq!(ui.foto.profili.as_deref().unwrap(), ["Notte", "Nuovo"]);
    assert_eq!(server.quanti(id::CARICA_PROFILO), 1);

    ui.invia(Comando::Dispositivo(
        "sparito".into(),
        Azione::Led {
            led: 0,
            colore: Colore::NERO,
        },
    ));
    aspetta(&mut ui, "errore", |_| true);
    assert!(!ui.messaggio.as_ref().unwrap().1);
    ui.chiudi();
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn senza_server_la_pagina_resta_utilizzabile() {
    let dir = cartella("assente");
    let libero = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let mut ui = luci_con(&dir, libero);
    ui.apri();
    aspetta(&mut ui, "tentativo", |ui| ui.foto.cercato);
    assert!(!ui.foto.collegato && !ui.foto.installato);
    ui.invia(Comando::AvviaServer);
    aspetta(&mut ui, "avvio", |_| true);
    assert!(!ui.messaggio.as_ref().unwrap().1);
    ui.chiudi();
    let _ = std::fs::remove_dir_all(dir);
}

// ---------------------------------------------------------------------------
// Disegno
// ---------------------------------------------------------------------------

use crate::ui::tokens;

const FINESTRE: [(f32, f32); 3] = [
    (tokens::MIN_WINDOW_W, tokens::MIN_WINDOW_H),
    (tokens::INITIAL_WINDOW_W, tokens::INITIAL_WINDOW_H),
    (1600.0, 1000.0),
];

fn contesto() -> egui::Context {
    let ctx = egui::Context::default();
    theme::install_fonts(&ctx);
    theme::apply_industrial_theme(&ctx, &theme::Theme::resolved());
    ctx
}

fn ingresso((w, h): (f32, f32)) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(w, h),
        )),
        ..Default::default()
    }
}

fn letti(finti: &[Finto]) -> Foto {
    let dispositivi = finti
        .iter()
        .enumerate()
        .map(|(i, f)| luci::protocollo::leggi_dispositivo(&dati(f), 4, i as u32, i as u32).unwrap())
        .collect();
    Foto {
        cercato: true,
        collegato: true,
        versione: 4,
        dispositivi,
        profili: Some(vec!["Gioco".into(), "Notte".into()]),
        ..Foto::default()
    }
}

fn molti() -> Vec<Finto> {
    let mut v = vec![
        tastiera("Razer BlackWidow V4 Pro (tastiera con un nome davvero molto lungo)"),
        scheda_madre("ASUS ROG STRIX B550-F GAMING (WI-FI)"),
    ];
    v.extend((1..=10).map(|i| scheda_madre(&format!("Corsair Vengeance RGB #{i}"))));
    v
}

#[test]
fn disegna_ogni_sezione() {
    let casi = [Vec::new(), vec![tastiera("Tastiera")], molti()];
    let ctx = contesto();
    for finti in &casi {
        let esterne: Vec<LuceEsterna> = match finti.len() {
            0 => Vec::new(),
            _ => vec![mouse_esterno()],
        };
        let mut ui = LuciUi::new(cartella("disegno").join("luci.json"));
        ui.foto = letti(finti);
        let mut sezioni = vec![Sezione::Tutte];
        sezioni.extend(
            identificativi(&ui.foto.dispositivi)
                .into_iter()
                .take(2)
                .map(Sezione::OpenRgb),
        );
        sezioni.extend(esterne.iter().map(|e| Sezione::Esterna(e.chiave.clone())));
        for misura in FINESTRE {
            for sezione in &sezioni {
                for tipo in [Tipo::Fisso, Tipo::Ciclo] {
                    ui.scelte.tipo = tipo;
                    ui.salvate = ui.scelte.clone();
                    ui.sezione = sezione.clone();
                    let _ = ctx.run(ingresso(misura), |ctx| {
                        let r = ui.disegna(ctx, &esterne);
                        assert!(r.modifiche.is_empty() && !r.indietro);
                    });
                    assert_eq!(&ui.sezione, sezione);
                }
            }
        }
        // Senza OpenRGB, prima e dopo la ricerca, con e senza installazione.
        for (cercato, installato) in [(false, false), (true, false), (true, true)] {
            ui.foto = Foto {
                cercato,
                installato,
                ..Foto::default()
            };
            ui.sezione = Sezione::OpenRgb("sparito".into());
            let _ = ctx.run(ingresso(FINESTRE[0]), |ctx| {
                ui.disegna(ctx, &esterne);
            });
            assert_eq!(ui.sezione, Sezione::Tutte);
        }
    }
}

#[test]
fn celle_di_matrice_e_striscia() {
    let foto = letti(&[tastiera("T")]);
    let zone = &foto.dispositivi[0].zone;
    let matrice = disegno::celle(&zone[0], 4);
    assert_eq!(matrice.len(), 126);
    assert_eq!(matrice[22], (1, 1, 22));
    assert_eq!(disegno::celle(&zone[1], 4), [(0, 0, 0)]);
}

// ---------------------------------------------------------------------------
// Screenshot
// ---------------------------------------------------------------------------

#[test]
#[ignore = "genera screenshot: SHOTS_DIR=/cartella cargo test luci::tests::screenshot -- --ignored"]
fn screenshot() {
    let dir = std::env::var("SHOTS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir().join("mcc-luci-shots"));
    std::fs::create_dir_all(&dir).unwrap();
    let esterne = [mouse_esterno()];
    let mut ui = LuciUi::new(cartella("shots").join("luci.json"));
    let salva = |ui: &mut LuciUi, misura, scorri: f32, nome: &str| {
        ui.salvate = ui.scelte.clone();
        crate::shots::scatta(misura, scorri, &dir.join(nome), |ctx| {
            ui.disegna(ctx, &esterne);
        });
    };
    let piccola = FINESTRE[0];
    let grande = FINESTRE[2];

    ui.foto = Foto {
        cercato: true,
        installato: true,
        ..Foto::default()
    };
    salva(&mut ui, piccola, 0.0, "01-senza-openrgb.png");
    salva(&mut ui, piccola, 2000.0, "02-senza-openrgb-fondo.png");

    ui.foto = letti(&molti());
    ui.scelte.tipo = Tipo::Ciclo;
    salva(&mut ui, piccola, 0.0, "03-tutte.png");
    salva(&mut ui, piccola, 2000.0, "04-tutte-fondo.png");
    ui.foto.in_corso = true;
    ui.scelte.tipo = Tipo::Fisso;
    salva(&mut ui, grande, 0.0, "05-tutte-attivo.png");

    let ids = identificativi(&ui.foto.dispositivi);
    ui.foto.in_corso = false;
    ui.sezione = Sezione::OpenRgb(ids[0].clone());
    salva(&mut ui, piccola, 0.0, "06-tastiera.png");
    salva(&mut ui, piccola, 420.0, "07-tastiera-zone.png");
    salva(&mut ui, piccola, 2000.0, "08-tastiera-profili.png");
    ui.sezione = Sezione::OpenRgb(ids[1].clone());
    salva(&mut ui, FINESTRE[1], 0.0, "09-scheda-madre.png");
    ui.sezione = Sezione::Esterna("mouse".into());
    salva(&mut ui, piccola, 0.0, "10-mouse.png");

    // Per il sito: un PC con tre dispositivi.
    ui.foto = letti(&[
        tastiera("Razer BlackWidow V4 Pro"),
        scheda_madre("ASUS ROG STRIX B550-F"),
        scheda_madre("Corsair Vengeance RGB"),
    ]);
    let ids = identificativi(&ui.foto.dispositivi);
    ui.sezione = Sezione::OpenRgb(ids[0].clone());
    salva(&mut ui, piccola, 420.0, "11-sito.png");
    ui.sezione = Sezione::Tutte;
    ui.scelte.tipo = Tipo::Ciclo;
    salva(&mut ui, piccola, 0.0, "12-sito-tutte.png");
}
