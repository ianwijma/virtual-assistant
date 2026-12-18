//! Glance bars: the few facts an idle household tablet shows. See
//! `docs/design/technical/server/glance-bars.md`.

mod pick;
mod service;

use std::time::Duration;

use tokio::task::JoinHandle;

pub use pick::{
    GlanceChoice, GlanceFacts, ListFact, NotificationFact, PinnedBar, TimerFact, pick_bars,
};
pub use service::GlanceService;

use crate::bootstrap::AppState;

/// Every second: send each household tablet with an idle screen its bars, when
/// they differ from the ones it was last sent.
pub fn spawn_glance_ticks(state: AppState) -> JoinHandle<()> {
    tokio::spawn(async move {
        let glance = GlanceService::new(&state);
        let mut interval = tokio::time::interval(Duration::from_secs(1));
        loop {
            interval.tick().await;
            let connected = state.connections.idle_screen_connections();
            glance.forget_except(&connected);
            for (connection, device) in &connected {
                if !glance.wants_bars(device) {
                    continue;
                }
                match glance.changed_bars(*connection, device) {
                    Ok(Some(envelope)) => {
                        let _ = state.connections.send_to_connection(*connection, envelope);
                    }
                    Ok(None) => {}
                    Err(error) => tracing::error!("cannot work out the glance bars: {error}"),
                }
            }
        }
    })
}
