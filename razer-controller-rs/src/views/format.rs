//! Testi brevi per la rimappatura e per le azioni delle macro.

use serde_json::Value;

pub fn format_config_text(cfg: &Value) -> String {
    match cfg.get("type").and_then(Value::as_str).unwrap_or("default") {
        "default" => "Predefinito di sistema".into(),
        "mouse_remap" => {
            let target = cfg
                .get("target_button")
                .and_then(Value::as_str)
                .unwrap_or("left");
            let mut chars = target.chars();
            let label = match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            };
            format!("Click {label}")
        }
        "key_combo" => {
            let keys = cfg
                .get("keys")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join("+")
                })
                .unwrap_or_default();
            let label = cfg.get("label").and_then(Value::as_str).unwrap_or(&keys);
            format!("Tasti: {label}")
        }
        "rapid_fire" => {
            let target = cfg
                .get("target_button")
                .and_then(Value::as_str)
                .unwrap_or("left");
            let interval = cfg
                .get("interval_ms")
                .and_then(Value::as_i64)
                .unwrap_or(40);
            format!("Rapid-Fire ({target}, {interval} ms)")
        }
        "macro" => format!(
            "Macro: '{}'",
            cfg.get("macro_name").and_then(Value::as_str).unwrap_or("")
        ),
        "dpi_cycle" => "Cambia profilo DPI".into(),
        _ => "Non configurato".into(),
    }
}

pub fn step_type_text(step: &Value) -> String {
    step.get("type")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

pub fn step_detail_text(step: &Value) -> String {
    let step_type = step.get("type").and_then(Value::as_str).unwrap_or("");
    match step_type {
        "mouse_down" | "mouse_up" => format!(
            "Tasto: {} ({}, {})",
            step.get("button").and_then(Value::as_str).unwrap_or(""),
            step.get("x").and_then(Value::as_i64).unwrap_or(0),
            step.get("y").and_then(Value::as_i64).unwrap_or(0)
        ),
        "mouse_move" => format!(
            "Posizione: ({}, {})",
            step.get("x").and_then(Value::as_i64).unwrap_or(0),
            step.get("y").and_then(Value::as_i64).unwrap_or(0)
        ),
        "mouse_wheel" => format!(
            "Scroll: {}",
            step.get("delta").and_then(Value::as_i64).unwrap_or(0)
        ),
        "key_down" | "key_up" => format!(
            "Tasto: {}",
            step.get("key")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_uppercase()
        ),
        _ => String::new(),
    }
}
