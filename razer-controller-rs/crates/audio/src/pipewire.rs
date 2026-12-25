//! Generazione della configurazione PipeWire (funzioni pure) e lettura di `pw-dump`.

use crate::biquad::{agisce, Biquad};
use crate::hrir::{CANALI, FREQUENZE_CAMPIONAMENTO};
use crate::modello::Profilo;
use crate::Dispositivo;
use serde_json::Value;
use std::fmt::Write;

/// Nome del nodo (scheda virtuale) creato da noi.
pub const NODO: &str = "mcc_audio";
pub const NODO_USCITA: &str = "mcc_audio_uscita";
const FREQUENZE_FILTRI: [u32; 6] = [44100, 48000, 88200, 96000, 176400, 192000];

fn stringa(s: &str) -> String {
    Value::from(s).to_string()
}

/// Filtri di un orecchio: preamp e bande. Ritorna (primo ingresso, ultima uscita).
fn catena(p: &Profilo, lato: &str, nodi: &mut String, link: &mut String) -> (String, String) {
    let pre = format!("pre_{lato}");
    let guadagno = 10f64.powf(p.preamp_effettivo() / 20.0);
    let _ = writeln!(
        nodi,
        "          {{ type = builtin label = mixer name = {pre} control = {{ \"Gain 1\" = {guadagno:.8} }} }}"
    );
    let mut uscita = format!("{pre}:Out");
    for (i, banda) in p.bande.iter().filter(|b| agisce(b)).enumerate() {
        let nome = format!("eq{}_{lato}", i + 1);
        // Coefficienti espliciti: la risposta è identica alla curva mostrata.
        let _ = writeln!(
            nodi,
            "          {{ type = builtin label = bq_raw name = {nome} config = {{ coefficients = ["
        );
        for rate in FREQUENZE_FILTRI {
            let c = Biquad::da_banda(banda, f64::from(rate));
            let _ = writeln!(
                nodi,
                "            {{ rate = {rate} b0 = {:.12} b1 = {:.12} b2 = {:.12} a0 = 1.0 a1 = {:.12} a2 = {:.12} }}",
                c.b0, c.b1, c.b2, c.a1, c.a2
            );
        }
        nodi.push_str("          ] } }\n");
        let _ = writeln!(
            link,
            "          {{ output = \"{uscita}\" input = \"{nome}:In\" }}"
        );
        uscita = format!("{nome}:Out");
    }
    (format!("{pre}:In 1"), uscita)
}

/// Configurazione completa per `pipewire -c`.
///
/// `uscita` è il `node.name` della scheda reale; `hrir` sono i percorsi dei WAV
/// (uno per frequenza), usati solo col surround attivo.
pub fn configurazione(p: &Profilo, uscita: &str, hrir: &[String]) -> String {
    let surround = p.surround.attivo;
    let mut nodi = String::new();
    let mut link = String::new();
    let (in_l, out_l) = catena(p, "L", &mut nodi, &mut link);
    let (in_r, out_r) = catena(p, "R", &mut nodi, &mut link);
    let (ingressi, posizioni) = if surround {
        let file: Vec<String> = hrir.iter().map(|f| stringa(f)).collect();
        let file = file.join(" ");
        nodi.push_str("          { type = builtin label = mixer name = mixL }\n");
        nodi.push_str("          { type = builtin label = mixer name = mixR }\n");
        for (i, c) in CANALI.iter().enumerate() {
            let _ = writeln!(
                nodi,
                "          {{ type = builtin label = copy name = copia{c} }}"
            );
            for (orecchio, lato) in ["L", "R"].iter().enumerate() {
                let _ = writeln!(
                    nodi,
                    "          {{ type = builtin label = convolver name = conv{c}_{lato} config = {{ filename = [ {file} ] channel = {} }} }}",
                    i * 2 + orecchio
                );
                let _ = writeln!(
                    link,
                    "          {{ output = \"copia{c}:Out\" input = \"conv{c}_{lato}:In\" }}"
                );
                let _ = writeln!(
                    link,
                    "          {{ output = \"conv{c}_{lato}:Out\" input = \"mix{lato}:In {}\" }}",
                    i + 1
                );
            }
        }
        let _ = writeln!(
            link,
            "          {{ output = \"mixL:Out\" input = \"{in_l}\" }}"
        );
        let _ = writeln!(
            link,
            "          {{ output = \"mixR:Out\" input = \"{in_r}\" }}"
        );
        let ingressi: Vec<String> = CANALI.iter().map(|c| format!("\"copia{c}:In\"")).collect();
        (ingressi.join(" "), CANALI.join(" "))
    } else {
        (format!("\"{in_l}\" \"{in_r}\""), "FL FR".to_string())
    };
    let canali = if surround { 8 } else { 2 };
    let descrizione = if surround {
        "Mouse Control Center 7.1"
    } else {
        "Mouse Control Center EQ"
    };
    let uscita = stringa(uscita);
    format!(
        r#"# Generato da Mouse Control Center: non modificare.
context.properties = {{ log.level = 2 }}
context.spa-libs = {{
  audio.convert.* = audioconvert/libspa-audioconvert
  support.* = support/libspa-support
}}
context.modules = [
  {{ name = libpipewire-module-rt args = {{ }} flags = [ ifexists nofail ] }}
  {{ name = libpipewire-module-protocol-native }}
  {{ name = libpipewire-module-client-node }}
  {{ name = libpipewire-module-adapter }}
  {{ name = libpipewire-module-filter-chain
    args = {{
      node.description = "{descrizione}"
      media.name = "{descrizione}"
      filter.graph = {{
        nodes = [
{nodi}        ]
        links = [
{link}        ]
        inputs = [ {ingressi} ]
        outputs = [ "{out_l}" "{out_r}" ]
      }}
      capture.props = {{
        node.name = "{NODO}"
        media.class = Audio/Sink
        audio.channels = {canali}
        audio.position = [ {posizioni} ]
      }}
      playback.props = {{
        node.name = "{NODO_USCITA}"
        node.passive = true
        target.object = {uscita}
        audio.channels = 2
        audio.position = [ FL FR ]
      }}
    }}
  }}
]
"#
    )
}

/// Nomi dei file HRIR, uno per frequenza di campionamento.
pub fn nomi_hrir() -> Vec<String> {
    FREQUENZE_CAMPIONAMENTO
        .iter()
        .map(|r| format!("hrir_{r}.wav"))
        .collect()
}

fn e_nostro(nome: &str) -> bool {
    nome.starts_with(NODO)
}

/// Uscite audio presenti nel JSON di `pw-dump` (esclusa la nostra).
pub fn uscite(dump: &str) -> Result<Vec<Dispositivo>, String> {
    let oggetti: Vec<Value> =
        serde_json::from_str(dump).map_err(|e| format!("risposta di pw-dump non valida: {e}"))?;
    let predefinito = metadato(&oggetti, "default.audio.sink");
    Ok(oggetti
        .iter()
        .filter_map(|o| {
            let prop = o.pointer("/info/props")?;
            if prop.get("media.class")?.as_str()? != "Audio/Sink" {
                return None;
            }
            let id = prop.get("node.name")?.as_str()?;
            if e_nostro(id) {
                return None;
            }
            let nome = prop
                .get("node.description")
                .and_then(Value::as_str)
                .unwrap_or(id);
            Some(Dispositivo {
                id: id.to_string(),
                nome: nome.to_string(),
                predefinito: predefinito.as_deref() == Some(id),
            })
        })
        .collect())
}

/// Vero se la nostra scheda virtuale è presente.
pub fn nodo_presente(dump: &str) -> bool {
    serde_json::from_str::<Vec<Value>>(dump).is_ok_and(|v| {
        v.iter()
            .any(|o| o.pointer("/info/props/node.name").and_then(Value::as_str) == Some(NODO))
    })
}

/// Valore `name` di una chiave dei metadati predefiniti.
pub fn metadato_predefinito(dump: &str, chiave: &str) -> Option<String> {
    metadato(&serde_json::from_str::<Vec<Value>>(dump).ok()?, chiave)
}

fn metadato(oggetti: &[Value], chiave: &str) -> Option<String> {
    oggetti
        .iter()
        .filter_map(|o| o.get("metadata")?.as_array())
        .flatten()
        .find(|m| m.get("key").and_then(Value::as_str) == Some(chiave))
        .and_then(|m| m.pointer("/value/name")?.as_str().map(str::to_string))
}
