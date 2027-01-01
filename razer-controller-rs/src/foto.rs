//! Foto dei dispositivi per le schede del selettore.
//!
//! I mouse usano le foto di OpenMouse. Per le tastiere OpenKey non ne ha: si
//! cerca il modello nel negozio del produttore e si usa la foto del prodotto
//! solo se il nome coincide. Tutto resta nella cache locale; senza rete o senza
//! foto la scheda mostra l'icona.

use crate::openmouse::{load_photo, photo_cache_dir, read_photo, scarica, MouseRuntime};
use crate::ui::canvas::{enhanced_photo, MousePhoto};
use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};

/// Lato massimo della foto in una scheda, in pixel.
const LATO: u32 = 640;
const NEGOZIO: &str = "https://epomaker.com/search/suggest.json";
const MARCA: &str = "epomaker";

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Genere {
    Mouse,
    Tastiera,
}

/// Dispositivo di cui si chiede la foto: tipo, chiave HID e nome.
type Chi = (Genere, String, String);

pub struct Foto {
    runtime: MouseRuntime,
    /// `None` finché la foto non arriva, e per sempre se non esiste.
    pronte: HashMap<Chi, Option<TextureHandle>>,
    tx: Sender<(Chi, Option<ColorImage>)>,
    rx: Receiver<(Chi, Option<ColorImage>)>,
}

impl Foto {
    pub fn new(runtime: MouseRuntime) -> Self {
        let (tx, rx) = channel();
        Self {
            runtime,
            pronte: HashMap::new(),
            tx,
            rx,
        }
    }

    /// La foto se è pronta; la prima volta ne avvia la ricerca.
    pub fn prendi(
        &mut self,
        ctx: &Context,
        genere: Genere,
        key: &str,
        nome: &str,
    ) -> Option<TextureHandle> {
        while let Ok((chi, immagine)) = self.rx.try_recv() {
            let texture = immagine.map(|i| {
                ctx.load_texture(
                    format!("foto_{}_{}", chi.1, chi.2),
                    i,
                    TextureOptions::LINEAR,
                )
            });
            self.pronte.insert(chi, texture);
        }
        let chi = (genere, key.to_string(), nome.to_string());
        if let Some(foto) = self.pronte.get(&chi) {
            return foto.clone();
        }
        self.pronte.insert(chi.clone(), None);
        let (tx, runtime, ctx) = (self.tx.clone(), self.runtime.clone(), ctx.clone());
        std::thread::spawn(move || {
            let foto = match chi.0 {
                Genere::Mouse => load_photo(&runtime, &chi.1, &chi.2),
                Genere::Tastiera => foto_tastiera(&chi.2),
            };
            let _ = tx.send((chi, foto.and_then(|f| miniatura(&f))));
            ctx.request_repaint();
        });
        None
    }

    #[cfg(test)]
    pub fn metti(&mut self, genere: Genere, key: &str, nome: &str, foto: &MousePhoto) {
        let chi = (genere, key.to_string(), nome.to_string());
        self.pronte.insert(chi.clone(), None);
        let _ = self.tx.send((chi, miniatura(foto)));
    }
}

fn miniatura(foto: &MousePhoto) -> Option<ColorImage> {
    let (w, h, rgba) = enhanced_photo(foto);
    let intera = image::RgbaImage::from_raw(w as u32, h as u32, rgba)?;
    let scala = (LATO as f32 / w.max(h) as f32).min(1.0);
    let lato = |v: usize| ((v as f32 * scala).round() as u32).max(1);
    let piccola = image::imageops::thumbnail(&intera, lato(w), lato(h));
    Some(ColorImage::from_rgba_unmultiplied(
        [piccola.width() as usize, piccola.height() as usize],
        &piccola,
    ))
}

/// Parole del nome, senza la marca: `EPOMAKER G84 HE` e `G84 HE` coincidono.
fn parole(nome: &str) -> Vec<String> {
    nome.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|p| !p.is_empty() && !matches!(*p, MARCA | "keyboard" | "wired" | "wireless"))
        .map(str::to_string)
        .collect()
}

/// L'immagine del prodotto che ha proprio questo nome. Niente somiglianze: una
/// `G84 Pro` non deve comparire al posto di una `G84 HE`.
fn immagine_del_prodotto(risposta: &Value, nome: &str) -> Option<String> {
    let cercato = parole(nome);
    risposta
        .pointer("/resources/results/products")?
        .as_array()?
        .iter()
        .filter(|p| {
            p["type"]
                .as_str()
                .is_some_and(|t| t.eq_ignore_ascii_case("keyboard"))
        })
        .find(|p| p["title"].as_str().is_some_and(|t| parole(t) == cercato))
        .and_then(|p| p["image"].as_str())
        .filter(|url| url.starts_with("https://cdn.shopify.com/"))
        .map(|url| {
            format!(
                "{url}{}width=1000",
                if url.contains('?') { '&' } else { '?' }
            )
        })
}

/// Il nome indica un modello (c'è almeno un numero), non un generico "USB Keyboard".
fn ha_un_modello(nome: &str) -> bool {
    nome.chars().any(|c| c.is_ascii_digit()) && parole(nome).iter().any(|p| p.len() > 2)
}

fn foto_tastiera(nome: &str) -> Option<MousePhoto> {
    if !ha_un_modello(nome) {
        return None;
    }
    let modello = parole(nome).join("-");
    if !modello.is_ascii() || modello.len() > 60 {
        return None;
    }
    let dir = photo_cache_dir()?;
    let _ = std::fs::create_dir_all(&dir);
    let file = format!("tastiera-{modello}.img");
    let percorso = dir.join(&file);
    if let Some(foto) = read_photo(&percorso, &file) {
        return Some(foto);
    }
    let elenco = dir.join(format!("tastiera-{modello}.json"));
    let url = format!(
        "{NEGOZIO}?q={}&resources%5Btype%5D=product&resources%5Blimit%5D=10",
        modello.replace('-', "%20")
    );
    let risposta = scarica(&url, &elenco)
        .then(|| std::fs::read(&elenco).ok())
        .flatten()
        .and_then(|t| serde_json::from_slice::<Value>(&t).ok());
    let _ = std::fs::remove_file(&elenco);
    let immagine = immagine_del_prodotto(&risposta?, nome)?;
    if !scarica(&immagine, &percorso) {
        return None;
    }
    let foto = read_photo(&percorso, &file);
    if foto.is_none() {
        let _ = std::fs::remove_file(&percorso);
    }
    foto
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn la_foto_e_solo_quella_dello_stesso_modello() {
        let prodotto = |titolo: &str, tipo: &str| {
            json!({ "title": titolo, "type": tipo,
                "image": format!("https://cdn.shopify.com/{}.webp?v=1", titolo.replace(' ', "_")) })
        };
        let risposta = json!({ "resources": { "results": { "products": [
            prodotto("EPOMAKER G84 Pro", "Keyboard"),
            prodotto("G84 HE", "Keycaps"),
            prodotto("EPOMAKER G84 HE", "Keyboard"),
        ]}}});
        assert_eq!(
            immagine_del_prodotto(&risposta, "G84 HE").as_deref(),
            Some("https://cdn.shopify.com/EPOMAKER_G84_HE.webp?v=1&width=1000")
        );
        assert_eq!(immagine_del_prodotto(&risposta, "G84"), None);
        assert_eq!(immagine_del_prodotto(&json!({}), "G84 HE"), None);
        // Solo dal server delle immagini del negozio.
        let altrove = json!({ "resources": { "results": { "products": [
            { "title": "G84 HE", "type": "Keyboard", "image": "https://example.com/a.webp" }]}}});
        assert_eq!(immagine_del_prodotto(&altrove, "G84 HE"), None);
    }

    #[test]
    fn i_nomi_generici_non_si_cercano() {
        assert!(ha_un_modello("G84 HE"));
        for nome in ["USB Keyboard", "Tastiera", "", "2.4G Wireless"] {
            assert!(!ha_un_modello(nome), "{nome}");
        }
    }

    #[test]
    #[ignore = "scarica la foto vera dalla rete"]
    fn la_g84_he_ha_la_sua_foto() {
        let foto = foto_tastiera("G84 HE").expect("foto");
        assert!(foto.crop.2 - foto.crop.0 > foto.crop.3 - foto.crop.1);
    }
}
