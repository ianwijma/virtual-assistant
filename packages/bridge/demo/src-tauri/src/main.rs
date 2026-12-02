//! The Tauri side of the bridge demo: one `health.ping` goes from the page to
//! the core stub and the `health.pong` comes back. A harness, removed later.

use std::sync::Arc;

use heem_bridge::{Bridge, PingCore};

/// The page tells us what it saw. A script reads the line from stdout.
#[tauri::command]
fn demo_report(text: String) {
    println!("REPORT {text}");
    if std::env::var_os("HEEM_DEMO_EXIT").is_some() {
        std::process::exit(0);
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(heem_bridge::tauri::plugin())
        .setup(|app| {
            heem_bridge::tauri::attach(app.handle(), Bridge::new(Arc::new(PingCore)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            heem_bridge::tauri::bridge_send,
            heem_bridge::tauri::bridge_ready,
            heem_bridge::tauri::bridge_closed,
            demo_report
        ])
        .run(tauri::generate_context!())
        .expect("error while running the demo app");
}
