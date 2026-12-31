//! Prova manuale: `cargo run --example elenco -- [indirizzo] [versione]`.

use luci::client::{indirizzo_predefinito, Opzioni};
use luci::{Client, Colore};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut argomenti = std::env::args().skip(1);
    let indirizzo = argomenti
        .next()
        .map_or(Ok(indirizzo_predefinito()), |a| a.parse())?;
    let mut opzioni = Opzioni::default();
    if let Some(v) = argomenti.next() {
        opzioni.versione_massima = v.parse()?;
    }
    let mut c = Client::connetti_con(indirizzo, "luci-prova", opzioni)?;
    println!("protocollo {} server «{}» locale {}", c.versione(), c.nome_server(), c.locale());
    for d in c.dispositivi()? {
        println!(
            "[{}] {} ({}, {}) zone={} led={} modalità={}",
            d.indice,
            d.nome,
            d.produttore,
            d.tipo.nome(),
            d.zone.len(),
            d.led.len(),
            d.modalita.len()
        );
        c.modalita_personalizzata(d.indice)?;
        let rossi = vec![Colore::nuovo(255, 0, 0); d.colori.len()];
        c.aggiorna_led(d.indice, &rossi)?;
        for (z, zona) in d.zone.iter().enumerate() {
            println!("    zona {z}: {} {:?} led={}", zona.nome, zona.tipo, zona.num_led);
            c.aggiorna_zona(d.indice, z as u32, &vec![Colore::nuovo(0, 255, 0); zona.num_led as usize])?;
        }
        if !d.led.is_empty() {
            c.aggiorna_un_led(d.indice, 0, Colore::nuovo(0, 0, 255))?;
        }
        if let Some(m) = d.modalita.first() {
            c.aggiorna_modalita(d.indice, 0, m)?;
            if c.versione() >= 3 {
                println!("    salva modalità: {:?}", c.salva_modalita(d.indice, 0, m).map_err(|e| e.to_string()));
            }
        }
        let dopo = c.dispositivo(d.indice)?;
        println!("    colori riletti: {:?}", dopo.colori.iter().take(3).collect::<Vec<_>>());
    }
    if c.versione() >= 2 {
        println!("salva profilo: {:?}", c.salva_profilo("luci-prova").map_err(|e| e.to_string()));
        println!("profili: {:?}", c.profili()?);
        println!("carica: {:?}", c.carica_profilo("luci-prova").map(|d| d.len()).map_err(|e| e.to_string()));
        println!("elimina: {:?}", c.elimina_profilo("luci-prova").map_err(|e| e.to_string()));
        println!("profili: {:?}", c.profili()?);
    }
    Ok(())
}
