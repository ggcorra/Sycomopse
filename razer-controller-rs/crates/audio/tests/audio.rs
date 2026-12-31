use audio::biquad::{picco_db, Biquad};
use audio::hrir::{genera, LUNGHEZZA};
use audio::wav::{codifica, Formato};
use audio::{apo, pipewire, preset, Banda, Profilo, Surround, TipoFiltro, PRESET};
use std::fs;

fn cartella(nome: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("audio-test-{}-{nome}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn risposta_al_centro_uguale_al_guadagno() {
    for (f, g, q) in [(100.0, 6.0, 1.41), (1000.0, -12.0, 4.0), (8000.0, 3.5, 0.7)] {
        let b = Banda {
            frequenza: f,
            guadagno_db: g,
            q,
            tipo: TipoFiltro::Picco,
        };
        assert!((Biquad::da_banda(&b, 48000.0).risposta_db(f, 48000.0) - g).abs() < 1e-6);
    }
    let scaffale = Banda {
        frequenza: 1000.0,
        guadagno_db: 8.0,
        q: 0.707,
        tipo: TipoFiltro::ScaffaleBasso,
    };
    let c = Biquad::da_banda(&scaffale, 48000.0);
    assert!((c.risposta_db(10.0, 48000.0) - 8.0).abs() < 0.01);
    assert!((c.risposta_db(1000.0, 48000.0) - 4.0).abs() < 1e-6);
}

#[test]
fn il_preamp_impedisce_di_superare_zero() {
    let freq: Vec<f64> = (0..5000)
        .map(|i| 5.0 * 4400f64.powf(i as f64 / 4999.0))
        .collect();
    for (nome, _) in PRESET {
        let p = Profilo {
            bande: preset(nome).unwrap(),
            ..Profilo::default()
        };
        p.valida().unwrap();
        assert!(p.risposta_db(&freq).iter().all(|&v| v <= 0.0), "{nome}");
    }
    // Bande sovrapposte: il picco reale supera il guadagno della singola banda.
    let b = Banda {
        guadagno_db: 6.0,
        ..Banda::default()
    };
    assert!(picco_db(&[b, b]) > 11.9);
    assert_eq!(Profilo::default().preamp_effettivo(), 0.0);
}

#[test]
fn intervalli() {
    let mut p = Profilo::default();
    p.bande[0].q = f64::NAN;
    assert!(p.valida().is_err());
    let p = Profilo {
        dispositivo: Some("x\"\ny".into()),
        ..Profilo::default()
    };
    assert!(p.valida().is_err());
    let p: Profilo = serde_json::from_str("{}").unwrap();
    assert_eq!(p, Profilo::default());
}

fn inizio(h: &[f32]) -> usize {
    let max = h.iter().fold(0f32, |m, v| m.max(v.abs()));
    h.iter().position(|v| v.abs() > 0.3 * max).unwrap()
}

fn energia(h: &[f32]) -> f32 {
    h.iter().map(|v| v * v).sum()
}

#[test]
fn hrir_simmetriche_e_con_itd() {
    let s = Surround {
        attivo: true,
        intensita: 100,
        ..Surround::default()
    };
    for rate in [44100, 48000] {
        let h = genera(&s, rate);
        assert_eq!((h.len(), h[0].len()), (16, LUNGHEZZA));
        // Coppie speculari: FL/FR, RL/RR, SL/SR.
        for (sx, dx) in [(0, 1), (4, 5), (6, 7)] {
            for (a, b) in [(sx * 2, dx * 2 + 1), (sx * 2 + 1, dx * 2)] {
                assert!(h[a].iter().zip(&h[b]).all(|(x, y)| (x - y).abs() < 1e-5));
            }
            // Sorgente a sinistra: prima e più forte a sinistra.
            assert!(inizio(&h[sx * 2]) < inizio(&h[sx * 2 + 1]));
            assert!(energia(&h[sx * 2]) > energia(&h[sx * 2 + 1]));
        }
        // Centro e LFE uguali alle due orecchie.
        for c in [2, 3] {
            assert_eq!(h[c * 2], h[c * 2 + 1]);
        }
        // ITD laterale plausibile (0,5-0,8 ms).
        let itd = (inizio(&h[13]) - inizio(&h[12])) as f32 / rate as f32 * 1000.0;
        assert!((0.5..0.8).contains(&itd), "{itd}");
    }
    // Intensità 0: puro downmix.
    let secco = genera(&Surround { intensita: 0, ..s }, 48000);
    assert!(energia(&secco[1]) == 0.0 && energia(&secco[0]) > 0.0);
}

#[test]
fn intestazione_wav() {
    let w = codifica(&[vec![0.0, 1.0], vec![-1.0, 0.5]], 48000, Formato::Pcm16);
    assert_eq!(&w[..4], b"RIFF");
    assert_eq!(w.len(), 44 + 8);
    assert_eq!(&w[46..48], (-32767i16).to_le_bytes());
    assert_eq!(
        codifica(&[vec![0.0; 3]], 44100, Formato::Float32).len(),
        44 + 12
    );
}

#[test]
fn include_idempotente() {
    let utente = b"\xef\xbb\xbfPreamp: -3 dB\r\nInclude: example.txt\r\n";
    let uno = apo::aggiungi_include(utente);
    assert_eq!(apo::aggiungi_include(&uno), uno);
    assert!(uno.starts_with(b"\xef\xbb\xbfInclude: MouseControlCenter.txt\r\nPreamp"));
    assert_eq!(apo::togli_include(&uno), utente);

    let d = cartella("apo");
    fs::write(d.join("config.txt"), utente).unwrap();
    let mut p = Profilo {
        attivo: true,
        ..Profilo::default()
    };
    p.surround.attivo = true;
    apo::applica_in(&d, &p).unwrap();
    apo::applica_in(&d, &p).unwrap();
    assert_eq!(fs::read(d.join("config.txt")).unwrap(), uno);
    assert_eq!(fs::read(d.join(apo::BACKUP)).unwrap(), utente);
    assert!(d.join("hrir_48000.wav").exists());
    apo::disattiva_in(&d).unwrap();
    assert_eq!(fs::read(d.join("config.txt")).unwrap(), utente);
    assert!(!d.join(apo::NOSTRO).exists() && !d.join("hrir_48000.wav").exists());
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn istantanea_apo() {
    let p = Profilo {
        preamp_auto: false,
        preamp_db: -4.0,
        bande: vec![
            Banda {
                frequenza: 100.0,
                guadagno_db: 4.0,
                q: 0.7,
                tipo: TipoFiltro::ScaffaleBasso,
            },
            Banda {
                frequenza: 80.0,
                q: 0.7,
                tipo: TipoFiltro::PassaAlto,
                ..Banda::default()
            },
            Banda::default(),
        ],
        dispositivo: Some("{abc}".into()),
        ..Profilo::default()
    };
    assert_eq!(
        apo::testo(&p),
        "# Generato da Mouse Control Center: non modificare.\nDevice: {abc}\nChannel: all\n\
         Preamp: -4.00 dB\nFilter 1: ON LSC Fc 100.00 Hz Gain 4.00 dB Q 0.700\n\
         Filter 2: ON HPQ Fc 80.00 Hz Q 0.700\nDevice: all\nChannel: all\n"
    );
    let mut p = Profilo::default();
    p.surround.attivo = true;
    let t = apo::testo(&p);
    assert!(t.contains("Copy: VFLL=L VFLR=L VFRL=R"));
    assert!(
        t.contains("Convolution: hrir_44100.wav")
            && t.contains(" L=VFLL+VFRL+VFCL+VLFEL+VRLL+VRRL+VSLL+VSRL ")
    );
    // Ogni If ha il suo EndIf ("EndIf:" contiene "If:").
    assert_eq!(t.matches("If:").count(), 2 * t.matches("EndIf:").count());
}

#[test]
fn istantanea_pipewire() {
    let mut p = Profilo {
        bande: preset("Bassi").unwrap(),
        ..Profilo::default()
    };
    let c = pipewire::configurazione(&p, "scheda", &[]);
    assert!(c.contains("audio.position = [ FL FR ]") && c.contains("target.object = \"scheda\""));
    assert!(c.contains("inputs = [ \"pre_L:In 1\" \"pre_R:In 1\" ]"));
    assert!(c.contains("outputs = [ \"eq4_L:Out\" \"eq4_R:Out\" ]"));
    assert_eq!(c.matches("label = bq_raw").count(), 8);
    assert!(!c.contains("convolver"));
    p.surround.attivo = true;
    let c = pipewire::configurazione(&p, "scheda", &["/tmp/a b.wav".into()]);
    assert!(c.contains("audio.position = [ FL FR FC LFE RL RR SL SR ]"));
    assert_eq!(c.matches("label = convolver").count(), 16);
    assert!(c.contains("filename = [ \"/tmp/a b.wav\" ] channel = 15"));
}

#[test]
fn lettura_pw_dump_e_registro() {
    let dump = r#"[
      {"info":{"props":{"media.class":"Audio/Sink","node.name":"a","node.description":"Cuffie"}}},
      {"info":{"props":{"media.class":"Audio/Sink","node.name":"mcc_audio"}}},
      {"metadata":[{"key":"default.audio.sink","value":{"name":"a"}}]}]"#;
    let u = pipewire::uscite(dump).unwrap();
    assert_eq!(u.len(), 1);
    assert!(u[0].predefinito && u[0].nome == "Cuffie" && pipewire::nodo_presente(dump));

    let reg = "\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\EqualizerAPO\r\n    ConfigPath    REG_SZ    C:\\Program Files\\EqualizerAPO\\config\r\n";
    assert_eq!(
        audio::windows::leggi_valore(reg, "ConfigPath").unwrap(),
        r"C:\Program Files\EqualizerAPO\config"
    );
    let base =
        r"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render";
    let reg = format!(
        "{base}\\{{1}}\n    DeviceState    REG_DWORD    0x1\n{base}\\{{1}}\\Properties\n    \
         {{a45c254e-df1c-4efd-8020-67d146a850e0}},2    REG_SZ    Altoparlanti\n    \
         {{b3f8fa53-0004-438e-9003-51a46e139bfc}},6    REG_SZ    USB Audio\n\
         {base}\\{{2}}\n    DeviceState    REG_DWORD    0x4\n"
    );
    let u = audio::windows::leggi_uscite(&reg);
    assert_eq!(u.len(), 1);
    assert_eq!(
        (u[0].id.as_str(), u[0].nome.as_str()),
        ("{1}", "Altoparlanti (USB Audio)")
    );
}

/// La documentazione di Equalizer APO non prevede `||`: una condizione non
/// valida spegnerebbe il surround senza avvisi.
#[test]
fn surround_apo_un_blocco_per_frequenza() {
    let mut p = audio::Profilo::default();
    p.surround.attivo = true;
    let testo = audio::apo::testo(&p);
    assert!(!testo.contains("||"));
    assert_eq!(testo.matches("Convolution: ").count(), 2);
    assert_eq!(testo.matches("If: ").count(), testo.matches("EndIf:").count());
}
