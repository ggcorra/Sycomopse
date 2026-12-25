//! Server finto che parla il protocollo di OpenRGB, con un serializzatore
//! scritto indipendentemente da quello della libreria.

use luci::client::Opzioni;
use luci::protocollo::{leggi_dispositivo, leggi_pacchetto, scrivi_pacchetto, leggi_profili, id};
use luci::*;
use std::io::Write;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

#[derive(Default)]
struct B(Vec<u8>);

impl B {
    fn u16(mut self, v: u16) -> Self {
        self.0.extend(v.to_le_bytes());
        self
    }
    fn u32(mut self, v: u32) -> Self {
        self.0.extend(v.to_le_bytes());
        self
    }
    fn s(mut self, s: &str) -> Self {
        self = self.u16(s.len() as u16 + 1);
        self.0.extend(s.as_bytes());
        self.0.push(0);
        self
    }
    fn piu(mut self, b: B) -> Self {
        self.0.extend(b.0);
        self
    }
}

fn modalita(v: u32, nome: &str) -> B {
    let mut b = B::default().s(nome);
    if v < 6 {
        b = b.u32(42);
    }
    b = b.u32(0x31).u32(1).u32(10);
    if v >= 3 {
        b = b.u32(0).u32(100);
    }
    b = b.u32(1).u32(2).u32(5);
    if v >= 3 {
        b = b.u32(80);
    }
    b.u32(0).u32(1).u16(1).u32(0x0030_2010)
}

fn dati_controller(v: u32) -> Vec<u8> {
    let mut b = B::default().u32(5).s("Tastiera finta");
    if v >= 1 {
        b = b.s("Marca");
    }
    b = b.s("desc").s("1.0").s("SN").s("HID: x").u16(2).u32(0);
    b = b.piu(modalita(v, "Direct")).piu(modalita(v, "Static"));
    // Una zona a matrice 2x2 con un posto vuoto.
    b = b.u16(1).s("Tasti").u32(2).u32(3).u32(3).u32(3);
    b = b.u16(8 + 16).u32(2).u32(2).u32(0).u32(1).u32(u32::MAX).u32(2);
    if v >= 4 {
        b = b.u16(1).s("seg").u32(1).u32(0).u32(3);
        if v >= 6 {
            b = b.u16(0).u32(0);
        }
    }
    if v >= 5 {
        b = b.u32(0);
    }
    if v >= 6 {
        b = b.u32(0).u16(1).piu(modalita(v, "Zona")).s("Tasti mostrati");
    }
    b = b.u16(3);
    for n in ["A", "B", "C"] {
        b = b.s(n);
        if v < 6 {
            b = b.u32(0);
        }
    }
    b = b.u16(3).u32(0x0000_00ff).u32(0x0000_ff00).u32(0x00ff_0000);
    if v >= 5 {
        b = b.u16(1).s("Alt").u32(3);
    }
    if v >= 6 {
        b = b.s("Nome mostrato").u32(3);
        b.0.extend(b"{}\0");
    }
    B::default().u32(b.0.len() as u32 + 4).piu(b).0
}

type Ricevuto = (u32, u32, Vec<u8>);

/// `massima = 0`: server senza versioni, non risponde alla richiesta.
fn mock(massima: u32) -> (SocketAddr, Receiver<Ricevuto>) {
    let ascolto = TcpListener::bind("127.0.0.1:0").unwrap();
    let indirizzo = ascolto.local_addr().unwrap();
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let (mut s, _) = ascolto.accept().unwrap();
        servi(&mut s, massima, &tx);
    });
    (indirizzo, rx)
}

fn servi(s: &mut TcpStream, massima: u32, tx: &std::sync::mpsc::Sender<Ricevuto>) {
    let mut v = 0;
    while let Ok(p) = leggi_pacchetto(s) {
        let _ = tx.send((p.dispositivo, p.id, p.dati.clone()));
        let rispondi = |s: &mut TcpStream, pkt: u32, dati: &[u8]| {
            scrivi_pacchetto(s, p.dispositivo, pkt, dati).unwrap();
        };
        let mut stato = 0u32;
        match p.id {
            id::VERSIONE_PROTOCOLLO if massima > 0 => {
                let client = u32::from_le_bytes(p.dati[..4].try_into().unwrap());
                v = client.min(massima);
                rispondi(s, p.id, &massima.to_le_bytes());
                if v >= 6 {
                    rispondi(s, id::NOME_SERVER, b"Finto\0");
                }
            }
            id::FLAG_CLIENT => rispondi(s, id::FLAG_SERVER, &(0x1_0001u32).to_le_bytes()),
            id::NUMERO_CONTROLLER => {
                let mut b = B::default().u32(1);
                if v >= 6 {
                    b = b.u32(77);
                }
                // Una notifica spontanea prima della risposta.
                if v >= 1 {
                    rispondi(s, id::ELENCO_AGGIORNATO, &[]);
                }
                rispondi(s, p.id, &b.0);
            }
            id::DATI_CONTROLLER => {
                let atteso = if v >= 6 { 77 } else { 0 };
                assert_eq!(p.dispositivo, atteso);
                let pv = if p.dati.is_empty() {
                    0
                } else {
                    u32::from_le_bytes(p.dati[..4].try_into().unwrap())
                };
                assert_eq!(pv, v);
                rispondi(s, p.id, &dati_controller(v));
            }
            id::ELENCO_PROFILI => {
                let b = B::default().u16(2).s("uno").s("due");
                rispondi(s, p.id, &B::default().u32(b.0.len() as u32 + 4).piu(b).0);
            }
            id::ELIMINA_PROFILO => stato = 3,
            _ => {}
        }
        if v >= 6 {
            let ack = B::default().u32(p.id).u32(stato);
            rispondi(s, id::ACK, &ack.0);
        }
    }
}

fn opzioni() -> Opzioni {
    Opzioni {
        attesa: Duration::from_secs(2),
        attesa_versione: Duration::from_millis(150),
        ..Opzioni::default()
    }
}

#[test]
fn tutte_le_versioni() {
    for massima in [0, 1, 2, 3, 4, 5, 6, 9] {
        let (a, rx) = mock(massima);
        let mut c = Client::connetti_con(a, "prova", opzioni()).unwrap();
        let v = massima.min(6);
        assert_eq!(c.versione(), v, "server {massima}");
        assert_eq!(c.nome_server(), if v >= 6 { "Finto" } else { "" });
        assert!(c.locale());
        let d = c.dispositivi().unwrap().remove(0);
        assert_eq!(d.nome, "Tastiera finta");
        assert_eq!(d.tipo, TipoDispositivo::Tastiera);
        assert_eq!(d.produttore, if v >= 1 { "Marca" } else { "" });
        assert_eq!(d.id, if v >= 6 { 77 } else { 0 });
        assert_eq!(d.modalita.len(), 2);
        assert_eq!(d.modalita[1].nome, "Static");
        assert_eq!(d.modalita[1].valore, if v < 6 { 42 } else { 0 });
        assert_eq!(d.modalita[1].luminosita, if v >= 3 { 80 } else { 0 });
        assert_eq!(d.modalita[1].colori, [Colore::nuovo(0x10, 0x20, 0x30)]);
        assert_eq!(d.zone[0].tipo, TipoZona::Matrice);
        assert_eq!(d.zone[0].matrice.as_ref().unwrap().mappa, [0, 1, u32::MAX, 2]);
        assert_eq!(d.zone[0].segmenti.len(), usize::from(v >= 4));
        assert_eq!(d.led.len(), 3);
        assert_eq!(d.colori[2], Colore::nuovo(0, 0, 255));
        assert_eq!(c.lista_cambiata().unwrap(), v >= 1);

        let p = effetti::posizioni_dispositivo(&d);
        assert_eq!((p[0].x, p[0].y, p[1].x, p[2].x, p[2].y), (0.0, 0.0, 1.0, 1.0, 1.0));

        while rx.try_recv().is_ok() {}
        let rosso = Colore::nuovo(255, 0, 0);
        c.aggiorna_led(0, &[rosso; 3]).unwrap();
        c.aggiorna_zona(0, 0, &[rosso]).unwrap();
        c.aggiorna_un_led(0, 2, rosso).unwrap();
        c.modalita_personalizzata(0).unwrap();
        c.ridimensiona_zona(0, 0, 3).unwrap();
        c.aggiorna_modalita(0, 1, &d.modalita[1]).unwrap();
        assert_eq!(c.salva_modalita(0, 1, &d.modalita[1]).is_ok(), v >= 3);

        let mut visti = Vec::new();
        let quanti = if v >= 3 { 7 } else { 6 };
        for _ in 0..quanti {
            visti.push(rx.recv_timeout(Duration::from_secs(2)).unwrap());
        }
        let atteso_id = if v >= 6 { 77 } else { 0 };
        assert!(visti.iter().all(|p| p.0 == atteso_id));
        assert_eq!(visti[0].1, id::AGGIORNA_LED);
        assert_eq!(&visti[0].2[..10], [18, 0, 0, 0, 3, 0, 255, 0, 0, 0]);
        assert_eq!(&visti[1].2[..], [14, 0, 0, 0, 0, 0, 0, 0, 1, 0, 255, 0, 0, 0]);
        assert_eq!(visti[2].2, [2, 0, 0, 0, 255, 0, 0, 0]);
        assert!(visti[3].2.is_empty());
        assert_eq!(visti[4].2, [0, 0, 0, 0, 3, 0, 0, 0]);
        // La modalità rimandata è identica a quella ricevuta.
        let m = B::default().u32(1).piu(modalita(v, "Static"));
        assert_eq!(visti[5].2, B::default().u32(m.0.len() as u32 + 4).piu(m).0);

        if v >= 2 {
            assert_eq!(c.profili().unwrap(), ["uno", "due"]);
            c.salva_profilo("x").unwrap();
            assert_eq!(c.carica_profilo("x").unwrap().len(), 1);
            let e = c.elimina_profilo("x");
            if v >= 6 {
                assert!(matches!(e, Err(Errore::Rifiutato(3))), "{e:?}");
                assert_eq!(c.profili().unwrap().len(), 2);
            }
            assert!(c.salva_profilo("../x").is_err());
        } else {
            assert!(matches!(c.profili(), Err(Errore::NonSupportato(_))));
        }
    }
}

#[test]
fn versione_massima_del_client() {
    for massima in 0..=6 {
        let (a, _rx) = mock(6);
        let o = Opzioni { versione_massima: massima, ..opzioni() };
        let mut c = Client::connetti_con(a, "p", o).unwrap();
        assert_eq!(c.versione(), massima);
        assert_eq!(c.dispositivi().unwrap()[0].led.len(), 3);
    }
}

/// Generatore deterministico (xorshift).
fn casuale(s: &mut u64) -> u64 {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    *s
}

#[test]
fn dati_troncati_o_alterati() {
    let mut s = 0x1234_5678_9abc_def0;
    for v in 0..=6 {
        let buoni = dati_controller(v);
        assert!(leggi_dispositivo(&buoni, v, 0, 0).is_ok());
        for n in 0..buoni.len() {
            assert!(leggi_dispositivo(&buoni[..n], v, 0, 0).is_err(), "v{v} lungo {n}");
        }
        for _ in 0..4000 {
            let mut d = buoni.clone();
            for _ in 0..1 + casuale(&mut s) % 6 {
                let i = casuale(&mut s) as usize % d.len();
                d[i] = casuale(&mut s) as u8;
            }
            let _ = leggi_dispositivo(&d, (casuale(&mut s) % 7) as u32, 0, 0);
        }
    }
    for _ in 0..4000 {
        let d: Vec<u8> = (0..casuale(&mut s) % 64).map(|_| casuale(&mut s) as u8).collect();
        let _ = leggi_dispositivo(&d, 6, 0, 0);
        let _ = leggi_profili(&d);
        let _ = leggi_pacchetto(&mut d.as_slice());
    }
}

#[test]
fn pacchetti_troncati_o_enormi() {
    let mut intero = Vec::new();
    scrivi_pacchetto(&mut intero, 1, 2, &[9; 20]).unwrap();
    assert_eq!(leggi_pacchetto(&mut intero.as_slice()).unwrap().dati, [9; 20]);
    for n in 0..intero.len() {
        assert!(leggi_pacchetto(&mut &intero[..n]).is_err());
    }
    let mut enorme = intero.clone();
    enorme[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(matches!(leggi_pacchetto(&mut enorme.as_slice()), Err(Errore::Protocollo(_))));
}

/// Un server che risponde alla versione con dei byte arbitrari e poi tace.
fn server_che_manda(byte: Vec<u8>, chiudi: bool) -> SocketAddr {
    let ascolto = TcpListener::bind("127.0.0.1:0").unwrap();
    let a = ascolto.local_addr().unwrap();
    std::thread::spawn(move || {
        let (mut s, _) = ascolto.accept().unwrap();
        leggi_pacchetto(&mut s).unwrap();
        s.write_all(&byte).unwrap();
        if !chiudi {
            std::thread::sleep(Duration::from_secs(3));
        }
    });
    a
}

#[test]
fn server_ostili_e_scadenze() {
    let o = Opzioni { attesa: Duration::from_millis(400), ..opzioni() };
    for (byte, chiudi) in [
        (b"ORGB".to_vec(), true),
        (b"ORGB".to_vec(), false),
        (b"XXXXXXXXXXXXXXXXXXXX".to_vec(), false),
        (vec![], true),
    ] {
        let inizio = Instant::now();
        let r = Client::connetti_con(server_che_manda(byte, chiudi), "p", o.clone());
        assert!(r.is_err());
        assert!(inizio.elapsed() < Duration::from_secs(2));
    }
    let libero = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    assert!(matches!(Client::connetti(libero, "p"), Err(Errore::Connessione(_))));
    assert!(!server::in_ascolto(libero));
}

#[test]
fn motore_su_openrgb() {
    let (a, rx) = mock(6);
    let mut c = Client::connetti_con(a, "p", opzioni()).unwrap();
    let d = c.dispositivi().unwrap().remove(0);
    let c = std::sync::Arc::new(std::sync::Mutex::new(c));
    let uscita = UscitaOpenRgb::nuova(c, &d).unwrap();
    let errore = uscita.errore();
    let motore = Motore::avvia(vec![Box::new(uscita)], Impostazioni::default());
    let fine = Instant::now() + Duration::from_secs(3);
    let mut fotogrammi = 0;
    while fotogrammi < 3 {
        let p = rx.recv_timeout(fine - Instant::now()).unwrap();
        fotogrammi += u32::from(p.1 == id::AGGIORNA_LED);
    }
    assert_eq!(motore.ferma().len(), 1);
    assert_eq!(*errore.lock().unwrap(), None);
}

#[test]
fn server_non_scarica_e_cerca_solo_cartelle_assolute() {
    let base = std::env::temp_dir().join(format!("luci-prova-{}", std::process::id()));
    std::fs::create_dir_all(&base).unwrap();
    assert_eq!(server::cerca_in([base.clone(), "".into(), "rel".into()]), None);
    let nome = if cfg!(windows) { "OpenRGB.exe" } else { "openrgb" };
    std::fs::write(base.join(nome), b"").unwrap();
    assert_eq!(server::cerca_in([base.clone()]), Some(base.join(nome)));
    std::fs::remove_dir_all(&base).unwrap();
    assert_eq!(server::argomenti_server(6742), ["--server", "--noautoconnect", "--server-port", "6742"]);
    let libero = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    assert!(server::avvia("/non/esiste", libero, Duration::from_secs(1)).is_err());
}
