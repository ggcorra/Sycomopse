use super::worker::{accoda, InfoCuffia};
use super::*;
use crate::ui::theme::Theme;
use cuffie::modello::*;
use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, Sender};

/// Cartella temporanea propria di ogni test: mai quella dell'utente.
fn cartella(nome: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mcc_cuffie_{nome}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("cartella di prova");
    dir
}

struct Finto {
    richieste: Receiver<Richiesta>,
    eventi: Sender<Evento>,
}

/// Pagina con un worker finto: nessun HID, nessun server audio.
fn pagina(nome: &str) -> (CuffieUi, Finto) {
    let mut ui = CuffieUi::con_percorso(cartella(nome).join("audio.json"));
    ui.carica();
    let (tx, richieste) = mpsc::channel();
    let (eventi, rx) = mpsc::channel();
    let (_, finito) = mpsc::channel();
    ui.canali = Some(Canali { tx, rx, finito });
    (ui, Finto { richieste, eventi })
}

fn info() -> Vec<InfoCuffia> {
    cuffie::dispositivi::tutti()
        .iter()
        .map(|d| InfoCuffia::da(d.as_ref(), d.product_ids()[0]))
        .collect()
}

fn con_capacita(c: Capacita) -> InfoCuffia {
    info()
        .into_iter()
        .find(|i| i.capacita.contains(&c))
        .expect("un driver con la funzione")
}

fn stato_audio(disponibile: bool) -> audio::StatoAudio {
    audio::StatoAudio {
        motore: "PipeWire".into(),
        disponibile,
        messaggio: if disponibile {
            "Pronto.".into()
        } else {
            "PipeWire non trovato o non in esecuzione. Installa PipeWire 1.0 o successivo.".into()
        },
        note: vec!["Per il surround scegli 7.1 nel gioco o nel lettore.".into()],
    }
}

fn uscite() -> Vec<audio::Dispositivo> {
    vec![audio::Dispositivo {
        id: "alsa_output.usb-Cuffie.analog-stereo".into(),
        nome: "Cuffie USB con un nome molto lungo Stereo analogico".into(),
        predefinito: true,
    }]
}

#[test]
fn la_coda_tiene_solo_l_ultimo_valore_di_un_cursore() {
    let mut coda = VecDeque::new();
    let k = (1, 2);
    for r in [
        Richiesta::Scrivi(k, Comando::Sidetone(1)),
        Richiesta::Scrivi(k, Comando::Luci(true)),
        Richiesta::Scrivi((1, 3), Comando::Sidetone(9)),
        Richiesta::Scrivi(k, Comando::Sidetone(2)),
        Richiesta::Audio,
        Richiesta::Audio,
    ] {
        accoda(&mut coda, r);
    }
    assert_eq!(
        Vec::from(coda),
        [
            Richiesta::Scrivi(k, Comando::Luci(true)),
            Richiesta::Scrivi((1, 3), Comando::Sidetone(9)),
            Richiesta::Scrivi(k, Comando::Sidetone(2)),
            Richiesta::Audio,
        ]
    );
}

#[test]
fn scrittura_riuscita_ricordata_e_fallita_segnalata() {
    let (mut ui, finto) = pagina("scrittura");
    let info = con_capacita(Capacita::Sidetone);
    let chiave = info.chiave;
    let salvata = chiave_salvata(&info);
    finto.eventi.send(Evento::Cuffie(vec![info])).unwrap();
    ui.invia(Richiesta::Rileva);
    assert!(ui.aggiorna(), "richiesta in sospeso");
    finto.eventi.send(Evento::Inattivo(1)).unwrap();
    assert!(!ui.aggiorna());

    let comando = Comando::Sidetone(70);
    ui.cuffie[0]
        .bozza
        .insert(Capacita::Sidetone, comando.clone());
    finto
        .eventi
        .send(Evento::Scritto(chiave, comando.clone(), Ok(())))
        .unwrap();
    ui.aggiorna();
    assert!(ui.cuffie[0].bozza.is_empty() && ui.errore.is_none());
    assert_eq!(
        dati::leggi(&ui.percorso).cuffie[&salvata],
        std::slice::from_ref(&comando)
    );

    finto
        .eventi
        .send(Evento::Scritto(
            chiave,
            Comando::Sidetone(3),
            Err("La cuffia non risponde".into()),
        ))
        .unwrap();
    ui.aggiorna();
    assert!(ui.errore.as_deref().unwrap().contains("non riuscita"));
    assert_eq!(ui.dati.cuffie[&salvata], [comando]);
}

#[test]
fn rilegge_solo_lo_stato_e_solo_ogni_tanto() {
    let (mut ui, finto) = pagina("rilettura");
    let info = con_capacita(Capacita::Batteria);
    finto.eventi.send(Evento::Cuffie(vec![info])).unwrap();
    ui.aggiorna();
    ui.rileggi();
    assert!(finto.richieste.try_recv().is_err());
    ui.ultima_lettura = Instant::now().checked_sub(RILETTURA).unwrap();
    ui.rileggi();
    let Ok(Richiesta::Leggi(_, lette)) = finto.richieste.try_recv() else {
        panic!("manca la rilettura");
    };
    assert!(lette.contains(&Capacita::Batteria));
    assert!(lette.iter().all(|c| sola_lettura(*c)));
}

#[test]
fn profilo_da_applicare_e_modifiche_non_applicate() {
    let (mut ui, finto) = pagina("profilo");
    assert!(!ui.non_applicato());
    ui.dati.profilo.surround.attivo = true;
    let p = ui.da_applicare();
    assert!(p.attivo && p.bande.is_empty());
    p.valida().unwrap();
    assert!(ui.non_applicato());

    finto
        .eventi
        .send(Evento::Applicato(p.clone(), Ok(())))
        .unwrap();
    ui.aggiorna();
    assert!(!ui.non_applicato());
    ui.dati.eq_attivo = true;
    assert!(ui.non_applicato());

    finto
        .eventi
        .send(Evento::Applicato(ui.da_applicare(), Err("no".into())))
        .unwrap();
    ui.aggiorna();
    assert_eq!(ui.dati.applicato, Some(p));
    assert!(ui.errore.is_some());
}

#[test]
fn preset_utente() {
    let (mut ui, _finto) = pagina("preset");
    ui.dati.profilo.bande = audio::preset("Bassi").unwrap();
    ui.nome_preset = "Bassi".into();
    ui.salva_preset();
    assert!(ui.dati.preset.is_empty() && ui.errore.is_some());
    ui.nome_preset = "  Mio ".into();
    ui.salva_preset();
    ui.nome_preset = "Mio".into();
    ui.salva_preset();
    assert_eq!(ui.dati.preset.len(), 1);
}

#[test]
fn worker_interrotto_segnalato() {
    let (mut ui, finto) = pagina("interrotto");
    ui.cerca();
    drop(finto);
    assert!(!ui.aggiorna());
    assert!(ui.errore.is_some() && ui.canali.is_none());
}

#[test]
fn json_andata_e_ritorno_e_file_corrotto() {
    let percorso = cartella("json").join("audio.json");
    assert_eq!(dati::leggi(&percorso), Dati::default());

    let mut d = Dati {
        eq_attivo: true,
        ..Dati::default()
    };
    d.profilo.bande = audio::preset("Voce").unwrap();
    d.applicato = Some(d.profilo.clone());
    d.preset.push(dati::PresetUtente {
        nome: "Mio".into(),
        bande: d.profilo.bande.clone(),
    });
    d.ricorda("1038:0001", Comando::Sidetone(10));
    d.ricorda("1038:0001", Comando::Equalizzatore(vec![0.5, -0.1]));
    d.ricorda("1038:0001", Comando::Sidetone(20));
    assert_eq!(d.cuffie["1038:0001"].len(), 2);
    dati::scrivi(&percorso, &d).unwrap();
    assert_eq!(dati::leggi(&percorso), d);

    for guasto in [&b"{\"eq_attivo\""[..], b"null", b"{\"preset\": 3}"] {
        std::fs::write(&percorso, guasto).unwrap();
        assert_eq!(dati::leggi(&percorso), Dati::default());
        let copia = percorso.with_file_name("audio.json.corrotto");
        assert_eq!(std::fs::read(copia).unwrap(), guasto);
    }
}

#[test]
fn ogni_funzione_ha_un_controllo() {
    let coperte = pagina_cuffia::coperte();
    for info in info() {
        for c in &info.capacita {
            assert!(coperte.contains(c), "{} {c:?}", info.nome);
        }
    }
}

fn contesto() -> egui::Context {
    let ctx = egui::Context::default();
    theme::install_fonts(&ctx);
    theme::apply_industrial_theme(&ctx, &Theme::resolved());
    ctx
}

fn ingresso(w: f32, h: f32) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h))),
        ..Default::default()
    }
}

/// Valori di esempio per tutto ciò che è leggibile.
fn riempi_letture(s: &mut StatoCuffia) {
    for &c in &s.info.leggibili {
        let v = match c {
            Capacita::Batteria => Valore::Batteria(Batteria {
                livello: Some(74),
                stato: StatoBatteria::InUso,
            }),
            Capacita::Chatmix => Valore::Numero(40),
            Capacita::MicrofonoCollegato => Valore::Attivo(true),
            Capacita::MicrofonoMuto => Valore::Attivo(false),
            _ => Valore::Numero(1),
        };
        s.letti.insert(c, Ok(v));
    }
}

#[test]
fn tutte_le_sezioni_di_ogni_driver_si_disegnano() {
    let (mut ui, finto) = pagina("disegno");
    let ctx = contesto();
    finto
        .eventi
        .send(Evento::Audio(stato_audio(true), Ok(uscite())))
        .unwrap();
    let misure = [
        (tokens::MIN_WINDOW_W, tokens::MIN_WINDOW_H),
        (tokens::INITIAL_WINDOW_W, tokens::INITIAL_WINDOW_H),
        (1920.0, 1080.0),
    ];
    // Senza cuffie, poi una per volta.
    let mut casi = vec![Vec::new()];
    casi.extend(info().into_iter().map(|i| vec![i]));
    casi.push(info().into_iter().take(2).collect());
    for caso in casi {
        let nessuna = caso.is_empty();
        finto.eventi.send(Evento::Cuffie(caso)).unwrap();
        ui.aggiorna();
        ui.errore = Some("Errore di prova lungo ".repeat(8));
        ui.parametrico = !ui.parametrico;
        for sezione in [Sezione::Cuffia, Sezione::Equalizzatore, Sezione::Surround] {
            if sezione == Sezione::Cuffia && nessuna {
                continue;
            }
            ui.sezione = Some(sezione);
            for (w, h) in misure {
                let _ = ctx.run(ingresso(w, h), |ctx| {
                    assert!(!ui.disegna(ctx));
                });
            }
        }
    }
    // Disegnare non deve inviare comandi alle cuffie.
    assert!(finto
        .richieste
        .try_iter()
        .all(|r| !matches!(r, Richiesta::Scrivi(..) | Richiesta::Applica(_))));
}

// ---------------------------------------------------------------------------
// Screenshot
// ---------------------------------------------------------------------------

/// Disegna la pagina, eventualmente scorsa verso il basso, e salva il PNG.
fn fotografa(ui: &mut CuffieUi, misura: (f32, f32), scorri: f32, percorso: &std::path::Path) {
    crate::shots::scatta(misura, scorri, percorso, |ctx| {
        ui.disegna(ctx);
    });
}

#[test]
#[ignore = "genera screenshot: SHOTS_DIR=/cartella cargo test cuffie::prove::screenshot -- --ignored"]
fn screenshot() {
    let out = std::env::var("SHOTS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir().join("mcc-shots-cuffie"));
    std::fs::create_dir_all(&out).expect("cartella screenshot");
    let (mut ui, finto) = pagina("shots");
    let minima = (tokens::MIN_WINDOW_W, tokens::MIN_WINDOW_H);
    let grande = (tokens::INITIAL_WINDOW_W, tokens::INITIAL_WINDOW_H);
    finto
        .eventi
        .send(Evento::Audio(stato_audio(true), Ok(uscite())))
        .unwrap();
    finto.eventi.send(Evento::Cuffie(Vec::new())).unwrap();
    ui.dati.eq_attivo = true;
    ui.dati.profilo.bande = audio::preset("Passi/FPS").unwrap();
    ui.aggiorna();
    fotografa(&mut ui, minima, 0.0, &out.join("01-nessuna-cuffia.png"));

    finto
        .eventi
        .send(Evento::Audio(
            stato_audio(false),
            Err("pw-dump non trovato".into()),
        ))
        .unwrap();
    ui.aggiorna();
    ui.sezione = Some(Sezione::Surround);
    fotografa(
        &mut ui,
        minima,
        0.0,
        &out.join("02-surround-senza-motore.png"),
    );

    finto
        .eventi
        .send(Evento::Audio(stato_audio(true), Ok(uscite())))
        .unwrap();
    ui.aggiorna();
    fotografa(&mut ui, grande, 0.0, &out.join("03-surround.png"));
    fotografa(
        &mut ui,
        minima,
        900.0,
        &out.join("03-surround-requisiti.png"),
    );
    ui.sezione = Some(Sezione::Equalizzatore);
    fotografa(&mut ui, minima, 420.0, &out.join("04-eq-bande.png"));
    ui.parametrico = true;
    fotografa(&mut ui, minima, 700.0, &out.join("05-eq-parametrico.png"));
    ui.parametrico = false;

    // La cuffia con più funzioni, quella con il parametrico e una con i colori.
    let mut tutte = info();
    tutte.sort_by_key(|i| std::cmp::Reverse(i.capacita.len()));
    let ricca = tutte[0].clone();
    let colori = con_capacita(Capacita::ColoreLuci);
    let pulsante = con_capacita(Capacita::AncModalitaPulsante);
    for (nome, info, scorrimenti) in [
        ("06-ricca", ricca, &[0.0, 520.0, 1100.0, 1700.0, 3000.0][..]),
        ("07-colori", colori, &[0.0, 600.0]),
        ("08-anc", pulsante, &[0.0, 600.0]),
    ] {
        println!("{nome}: {} {:?}", info.nome, info.capacita);
        finto
            .eventi
            .send(Evento::Cuffie(vec![info, tutte[1].clone()]))
            .unwrap();
        ui.aggiorna();
        ui.selezionata = 0;
        riempi_letture(&mut ui.cuffie[0]);
        ui.sezione = Some(Sezione::Cuffia);
        for (i, s) in scorrimenti.iter().enumerate() {
            fotografa(&mut ui, minima, *s, &out.join(format!("{nome}-{i}.png")));
        }
    }
    // Parametrico della cuffia, in una finestra alta.
    let parametrico = con_capacita(Capacita::EqualizzatoreParametrico);
    finto
        .eventi
        .send(Evento::Cuffie(vec![parametrico]))
        .unwrap();
    ui.aggiorna();
    fotografa(
        &mut ui,
        (1100.0, 2400.0),
        0.0,
        &out.join("10-parametrico-cuffia.png"),
    );
    ui.errore = Some(
        "Sidetone: impostazione non riuscita. La cuffia non risponde: controlla che sia accesa"
            .into(),
    );
    fotografa(&mut ui, grande, 0.0, &out.join("09-errore.png"));
}
