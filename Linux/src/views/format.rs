//! Testi brevi per la rimappatura e per le azioni delle macro.

use serde_json::Value;

fn target_label(target: &str) -> &'static str {
    match target {
        "left" => "Sinistro",
        "right" => "Destro",
        "middle" => "Centrale",
        "x1" => "Laterale indietro",
        "x2" => "Laterale avanti",
        _ => "Sconosciuto",
    }
}

pub fn format_config_text(cfg: &Value) -> String {
    match cfg.get("type").and_then(Value::as_str).unwrap_or("default") {
        "default" => "Predefinito".into(),
        "mouse_remap" => {
            let target = cfg
                .get("target_button")
                .and_then(Value::as_str)
                .unwrap_or("left");
            format!("Clic {}", target_label(target))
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
            format!(
                "Ripetizione · {} · {} ms",
                target_label(target),
                interval
            )
        }
        "macro" => format!(
            "Macro: {}",
            cfg.get("macro_name").and_then(Value::as_str).unwrap_or("")
        ),
        "dpi_cycle" => "Cambia profilo DPI".into(),
        _ => "Non configurato".into(),
    }
}

fn number(step: &Value, key: &str) -> i64 {
    step.get(key).and_then(Value::as_i64).unwrap_or(0)
}

pub fn step_type_text(step: &Value) -> String {
    match step.get("type").and_then(Value::as_str).unwrap_or("") {
        "mouse_down" => "Pressione tasto".into(),
        "mouse_up" => "Rilascio tasto".into(),
        "mouse_move" => "Spostamento".into(),
        "mouse_wheel" => "Rotellina".into(),
        "key_down" => "Tasto premuto".into(),
        "key_up" => "Tasto rilasciato".into(),
        other => other.to_string(),
    }
}

pub fn step_detail_text(step: &Value) -> String {
    let step_type = step.get("type").and_then(Value::as_str).unwrap_or("");
    match step_type {
        "mouse_down" | "mouse_up" => {
            let label = target_label(step.get("button").and_then(Value::as_str).unwrap_or(""));
            if step.get("x").is_some() || step.get("y").is_some() {
                format!("{label} · {}, {}", number(step, "x"), number(step, "y"))
            } else {
                label.to_string()
            }
        }
        "mouse_move" => {
            let relative = step
                .get("relative")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if relative {
                format!(
                    "Spostamento relativo {}, {}",
                    number(step, "x"),
                    number(step, "y")
                )
            } else {
                format!("Posizione {}, {}", number(step, "x"), number(step, "y"))
            }
        }
        "mouse_wheel" => format!("Rotellina {}", number(step, "delta")),
        "key_down" | "key_up" => format!(
            "Tasto {}",
            step.get("key")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_uppercase()
        ),
        _ => String::new(),
    }
}
