use luci::effetti::{calcola, Effetto, Impostazioni, Motore, PosizioneLed, Uscita};
use luci::Colore;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn riga(n: usize) -> Vec<PosizioneLed> {
    (0..n).map(|i| PosizioneLed { x: i as f32 / (n - 1) as f32, y: 0.0 }).collect()
}

fn imp(effetto: Effetto) -> Impostazioni {
    Impostazioni { effetto, luminosita: 1.0, velocita: 1.0, fps: 30 }
}

#[test]
fn deterministici_e_corretti() {
    let led = riga(5);
    let c = Colore::nuovo(200, 100, 50);
    for e in [
        Effetto::Fisso(c),
        Effetto::Respiro(c),
        Effetto::Arcobaleno,
        Effetto::Onda(c),
        Effetto::CicloColori(vec![]),
        Effetto::CicloColori(vec![c, Colore::NERO]),
    ] {
        let i = imp(e);
        for t in [0.0, 0.37, 12.5, 1e9] {
            assert_eq!(calcola(&i, t, &led), calcola(&i, t, &led));
            assert_eq!(calcola(&i, t, &led).len(), 5);
        }
    }
    assert_eq!(calcola(&imp(Effetto::Fisso(c)), 3.0, &led), [c; 5]);
    assert_eq!(calcola(&imp(Effetto::Respiro(c)), 0.0, &led), [Colore::NERO; 5]);
    assert_eq!(calcola(&imp(Effetto::Respiro(c)), 0.5, &led), [c; 5]);
    let arco = calcola(&imp(Effetto::Arcobaleno), 0.0, &led);
    assert_eq!(arco[0], Colore::nuovo(255, 0, 0));
    assert_ne!(arco[1], arco[2]);
    let ciclo = imp(Effetto::CicloColori(vec![c, Colore::NERO]));
    assert_eq!(calcola(&ciclo, 0.5, &led)[0], Colore::nuovo(100, 50, 25));
    assert_eq!(calcola(&ciclo, 2.0, &led)[0], c);
    let mezzo = Impostazioni { luminosita: 0.5, ..imp(Effetto::Fisso(c)) };
    assert_eq!(calcola(&mezzo, 0.0, &led)[0], Colore::nuovo(100, 50, 25));
    let strano = Impostazioni { velocita: f32::NAN, luminosita: f32::NAN, ..imp(Effetto::Arcobaleno) };
    assert_eq!(calcola(&strano, 1.0, &led), [Colore::NERO; 5]);
}

struct Finta(Arc<Mutex<Vec<Vec<Colore>>>>, usize);

impl Uscita for Finta {
    fn led(&self) -> Vec<PosizioneLed> {
        riga(self.1)
    }
    fn applica(&mut self, c: &[Colore]) {
        self.0.lock().unwrap().push(c.to_vec());
    }
}

#[test]
fn motore_sincrono_limitato_e_si_ferma() {
    let a = Arc::new(Mutex::new(vec![]));
    let b = Arc::new(Mutex::new(vec![]));
    let m = Motore::avvia(
        vec![Box::new(Finta(a.clone(), 4)), Box::new(Finta(b.clone(), 4))],
        Impostazioni { fps: 20, ..imp(Effetto::Arcobaleno) },
    );
    std::thread::sleep(Duration::from_millis(500));
    let inizio = Instant::now();
    m.ferma();
    assert!(inizio.elapsed() < Duration::from_millis(200));
    let (a, b) = (a.lock().unwrap(), b.lock().unwrap());
    assert!((3..=12).contains(&a.len()), "{} fotogrammi", a.len());
    assert_eq!(*a, *b);
}

#[test]
fn effetto_fisso_inviato_una_volta_e_cambio_al_volo() {
    let a = Arc::new(Mutex::new(vec![]));
    let rosso = Colore::nuovo(255, 0, 0);
    let blu = Colore::nuovo(0, 0, 255);
    let m = Motore::avvia(vec![Box::new(Finta(a.clone(), 2))], Impostazioni { fps: 1, ..imp(Effetto::Fisso(rosso)) });
    std::thread::sleep(Duration::from_millis(100));
    m.imposta(Impostazioni { fps: 60, ..imp(Effetto::Fisso(blu)) });
    std::thread::sleep(Duration::from_millis(1200));
    let inizio = Instant::now();
    drop(m);
    assert!(inizio.elapsed() < Duration::from_millis(200));
    assert_eq!(*a.lock().unwrap(), [vec![rosso; 2], vec![blu; 2]]);
}
