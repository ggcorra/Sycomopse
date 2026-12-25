//! Motori software: autoclicker e riproduttore macro su thread dedicati.

use crate::events::{AppEvent, AppSender};
use crate::input;
use crate::settings::AutoConfig;
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::thread::{sleep, JoinHandle};
use std::time::{Duration, Instant};

fn jitter_ms(range: i64) -> i64 {
    if range <= 0 {
        return 0;
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as i64)
        .unwrap_or(0);
    // Pseudo-casuale semplice e senza dipendenze esterne.
    let mixed = nanos.wrapping_mul(1_103_515_245).wrapping_add(12_345);
    (mixed.unsigned_abs() as i64 % (range * 2 + 1)) - range
}

pub struct AutoClicker {
    running: Arc<AtomicBool>,
    config: Arc<RwLock<AutoConfig>>,
    thread: Option<JoinHandle<()>>,
}

impl AutoClicker {
    pub fn new(config: AutoConfig) -> Self {
        AutoClicker {
            running: Arc::new(AtomicBool::new(false)),
            config: Arc::new(RwLock::new(config)),
            thread: None,
        }
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn set_config(&self, config: AutoConfig) {
        if let Ok(mut guard) = self.config.write() {
            *guard = config;
        }
    }

    pub fn start(&mut self) -> bool {
        if self.running.swap(true, Ordering::SeqCst) {
            return false;
        }
        let running = self.running.clone();
        let config = self.config.clone();
        let spawned = std::thread::Builder::new()
            .name("autoclicker".into())
            .spawn(move || {
                while running.load(Ordering::SeqCst) {
                    let cfg = config.read().map(|c| c.clone()).unwrap_or(AutoConfig {
                        interval_ms: 50,
                        randomize: false,
                        jitter_ms: 0,
                        button: "left".into(),
                    });

                    input::send_mouse_click(&cfg.button, "click");

                    let mut delay = cfg.interval_ms.max(5);
                    if cfg.randomize && cfg.jitter_ms > 0 {
                        delay = (delay + jitter_ms(cfg.jitter_ms)).max(2);
                    }

                    // Attesa a fette da 10 ms: lo stop non deve bloccare la GUI.
                    let deadline = Instant::now() + Duration::from_millis(delay as u64);
                    while running.load(Ordering::SeqCst) && Instant::now() < deadline {
                        sleep(Duration::from_millis(10));
                    }
                }
            });
        match spawned {
            Ok(handle) => {
                self.thread = Some(handle);
                true
            }
            Err(_) => {
                self.running.store(false, Ordering::SeqCst);
                false
            }
        }
    }

    pub fn stop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

pub struct MacroPlayer {
    stop: Arc<AtomicBool>,
    playing: Arc<AtomicBool>,
    tx: AppSender,
    thread: Option<JoinHandle<()>>,
}

impl MacroPlayer {
    pub fn new(tx: AppSender) -> Self {
        MacroPlayer {
            stop: Arc::new(AtomicBool::new(false)),
            playing: Arc::new(AtomicBool::new(false)),
            tx,
            thread: None,
        }
    }

    pub fn play(&mut self, steps: Vec<Value>, loop_count: i64) -> bool {
        if steps.is_empty() || self.playing.swap(true, Ordering::SeqCst) {
            return false;
        }
        self.stop.store(false, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }

        let stop = self.stop.clone();
        let playing = self.playing.clone();
        let tx = self.tx.clone();

        let spawned = std::thread::Builder::new()
            .name("macro-player".into())
            .spawn(move || {
                let infinite = loop_count <= 0;
                let mut cycle: i64 = 0;
                let mut held: Vec<Held> = Vec::new();

                'outer: while !stop.load(Ordering::SeqCst) {
                    cycle += 1;
                    for step in &steps {
                        if stop.load(Ordering::SeqCst) {
                            break 'outer;
                        }

                        let delay = step
                            .get("delay")
                            .and_then(Value::as_f64)
                            .unwrap_or(0.01)
                            .clamp(0.0, 60.0);

                        let target = Instant::now() + Duration::from_secs_f64(delay);
                        while Instant::now() < target {
                            if stop.load(Ordering::SeqCst) {
                                break 'outer;
                            }
                            sleep(Duration::from_millis(1));
                        }

                        execute_step(step);
                        track_held(&mut held, step);
                    }

                    if !infinite && cycle >= loop_count {
                        break;
                    }
                }

                // Se la macro si ferma a metà, ciò che è rimasto premuto va rilasciato.
                // Solo quello: un rilascio a vuoto del tasto destro aprirebbe un menu.
                for item in held.iter().rev() {
                    match item {
                        Held::Button(button) => input::send_mouse_click(button, "up"),
                        Held::Key(key) => input::send_key_stroke(key, "up"),
                    };
                }

                playing.store(false, Ordering::SeqCst);
                let _ = tx.send(AppEvent::MacroFinished);
            });
        match spawned {
            Ok(handle) => {
                self.thread = Some(handle);
                true
            }
            Err(_) => {
                self.playing.store(false, Ordering::SeqCst);
                false
            }
        }
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.playing.store(false, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn text(step: &Value, key: &str) -> String {
    step.get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

/// Tasto o pulsante tenuto premuto dalla macro.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Held {
    Button(String),
    Key(String),
}

/// Aggiorna l'elenco di ciò che la macro sta tenendo premuto.
fn track_held(held: &mut Vec<Held>, step: &Value) {
    let step_type = text(step, "type");
    let item = match step_type.as_str() {
        "mouse_down" | "mouse_up" => Held::Button(step_button(step)),
        "key_down" | "key_up" => Held::Key(text(step, "key")),
        _ => return,
    };
    held.retain(|other| *other != item);
    if step_type.ends_with("_down") {
        held.push(item);
    }
}

fn step_button(step: &Value) -> String {
    if step.get("button").is_some() {
        text(step, "button")
    } else {
        "left".into()
    }
}

fn execute_step(step: &Value) {
    let step_type = text(step, "type");
    match step_type.as_str() {
        "mouse_down" | "mouse_up" => {
            let button = step_button(step);
            let action = if step_type == "mouse_down" { "down" } else { "up" };
            input::send_mouse_click(&button, action);
        }
        "mouse_wheel" => {
            let delta = step.get("delta").and_then(Value::as_i64).unwrap_or(120) as i32;
            input::send_mouse_wheel(delta);
        }
        "mouse_move" => {
            if let (Some(x), Some(y)) = (
                step.get("x").and_then(Value::as_i64),
                step.get("y").and_then(Value::as_i64),
            ) {
                let relative = step
                    .get("relative")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                if relative {
                    input::move_cursor_relative(x as i32, y as i32);
                } else {
                    input::move_cursor(x as i32, y as i32);
                }
            }
        }
        "key_down" => {
            input::send_key_stroke(&text(step, "key"), "down");
        }
        "key_up" => {
            input::send_key_stroke(&text(step, "key"), "up");
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn track_held_keeps_only_what_is_still_pressed() {
        let mut held = Vec::new();
        for step in [
            json!({"type": "mouse_down", "button": "right"}),
            json!({"type": "mouse_up", "button": "right"}),
            json!({"type": "key_down", "key": "ctrl"}),
            json!({"type": "key_down", "key": "ctrl"}),
            json!({"type": "mouse_move", "x": 1, "y": 1}),
            json!({"type": "mouse_down"}),
        ] {
            track_held(&mut held, &step);
        }
        assert_eq!(
            held,
            [Held::Key("ctrl".into()), Held::Button("left".into())]
        );
        track_held(&mut held, &json!({"type": "key_up", "key": "ctrl"}));
        track_held(&mut held, &json!({"type": "mouse_up", "button": "left"}));
        assert!(held.is_empty());
    }

    #[test]
    fn interrupted_macro_releases_only_held_inputs() {
        let mut held = Vec::new();
        for step in [
            json!({"type": "mouse_down", "button": "left"}),
            json!({"type": "mouse_up", "button": "left"}),
            json!({"type": "key_down", "key": "ctrl"}),
            json!({"type": "mouse_down", "button": "right"}),
        ] {
            track_held(&mut held, &step);
        }
        assert_eq!(
            held,
            [Held::Key("ctrl".into()), Held::Button("right".into())]
        );
    }
}
