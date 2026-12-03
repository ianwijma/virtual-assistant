//! The Heem desktop app: the page talks to the bridge, and the bridge to a
//! fake core that answers by rules (MVP).

mod fake_core;

use std::sync::Arc;

use fake_core::FakeCore;
use heem_bridge::Bridge;
use heem_core::fakes::reference_conversation;
use tauri::{WebviewUrl, WebviewWindowBuilder};

/// The page, for `HEEM_CLIENT_WALK`: the page walks itself through the
/// screens, for screenshots. Empty or `1` is the plain walk, anything else
/// names a variant, such as `refused` or `household`.
fn page() -> String {
    match std::env::var("HEEM_CLIENT_WALK") {
        Err(_) => "index.html".to_owned(),
        Ok(walk) if walk.is_empty() || walk == "1" => "index.html?walk".to_owned(),
        Ok(walk) => format!("index.html?walk={walk}"),
    }
}

fn main() {
    let run = futures::executor::block_on(reference_conversation())
        .expect("the reference conversation runs");
    let steps = run.steps;
    let page = page();

    tauri::Builder::default()
        .plugin(heem_bridge::tauri::plugin())
        .setup(move |app| {
            heem_bridge::tauri::attach(app.handle(), Bridge::new(Arc::new(FakeCore::new(steps))));
            WebviewWindowBuilder::new(app, "main", WebviewUrl::App(page.into()))
                .title("Heem")
                .inner_size(960.0, 640.0)
                .decorations(true)
                .build()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            heem_bridge::tauri::bridge_send,
            heem_bridge::tauri::bridge_ready,
            heem_bridge::tauri::bridge_closed
        ])
        .run(tauri::generate_context!())
        .expect("error while running Heem");
}
