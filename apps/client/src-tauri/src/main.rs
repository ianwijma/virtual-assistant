//! The Heem desktop app: the page talks to the bridge, and the bridge to a
//! core that replays the reference conversation (MVP).

mod replay;

use std::sync::Arc;

use heem_bridge::Bridge;
use heem_core::fakes::reference_conversation;
use replay::ReplayCore;
use tauri::{WebviewUrl, WebviewWindowBuilder};

fn main() {
    let run = futures::executor::block_on(reference_conversation())
        .expect("the reference conversation runs");
    let steps = run.steps;
    // The page walks itself through the screens, for screenshots.
    let page = if std::env::var_os("HEEM_CLIENT_WALK").is_some() {
        "index.html?walk"
    } else {
        "index.html"
    };

    tauri::Builder::default()
        .plugin(heem_bridge::tauri::plugin())
        .setup(move |app| {
            heem_bridge::tauri::attach(app.handle(), Bridge::new(Arc::new(ReplayCore::new(steps))));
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
