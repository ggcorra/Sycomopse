//! `cargo run --example applica -- '<profilo JSON>'`, oppure `-- disattiva`.

fn main() -> Result<(), String> {
    let arg = std::env::args().nth(1).unwrap_or_default();
    match arg.as_str() {
        "" => println!("{:#?}\n{:#?}", audio::stato(), audio::dispositivi()?),
        "disattiva" => audio::disattiva()?,
        json => audio::applica(&serde_json::from_str(json).map_err(|e| e.to_string())?)?,
    }
    Ok(())
}
