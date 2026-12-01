// The glass trial: one undecorated launcher window. `--opaque` makes the
// window non-transparent (transparent windows are unreliable on NVIDIA).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::OnceLock;
use std::time::Instant;

use serde::Serialize;
use tauri::{WebviewUrl, WebviewWindowBuilder};

static STARTED: OnceLock<Instant> = OnceLock::new();
static OPAQUE: OnceLock<bool> = OnceLock::new();

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TrialInfo {
    opaque: bool,
    /// Milliseconds since this process started, at the moment of the call.
    since_start_ms: f64,
}

#[tauri::command]
fn trial_info() -> TrialInfo {
    TrialInfo {
        opaque: OPAQUE.get().copied().unwrap_or(false),
        since_start_ms: STARTED
            .get()
            .map_or(0.0, |t| t.elapsed().as_secs_f64() * 1000.0),
    }
}

fn main() {
    let _ = STARTED.set(Instant::now());
    let opaque = std::env::args().any(|a| a == "--opaque");
    let _ = OPAQUE.set(opaque);

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![trial_info])
        .setup(move |app| {
            let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("Heem glass trial")
                .inner_size(1008.0, 560.0)
                .center()
                .resizable(false)
                .decorations(false)
                .transparent(!opaque)
                .build()?;
            // Test hook for screenshots, debug builds only: run this script
            // once, after start-up.
            #[cfg(debug_assertions)]
            if let Ok(script) = std::env::var("GLASS_TRIAL_EVAL") {
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(2500));
                    let _ = window.eval(&script);
                });
            }
            #[cfg(not(debug_assertions))]
            let _ = window;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running the glass trial");
}
