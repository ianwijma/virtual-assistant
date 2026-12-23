//! The server's own recent log lines, kept for the reports people file.
//!
//! The lines live in memory only: they are forgotten when the server restarts.

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::sync::{Mutex, OnceLock};

use heem_core::ports::permission::Actor;
use tracing::field::{Field, Visit};
use tracing::{Event, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::layer::Context;

use super::service::ReportAttachments;

/// How many of the latest log lines are kept.
pub const SERVER_LOG_LINES_KEPT: usize = 100;

fn buffer() -> &'static Mutex<VecDeque<String>> {
    static BUFFER: OnceLock<Mutex<VecDeque<String>>> = OnceLock::new();
    BUFFER.get_or_init(|| Mutex::new(VecDeque::with_capacity(SERVER_LOG_LINES_KEPT)))
}

/// Writes the message first, then `key=value` for every other field.
struct LineWriter {
    message: String,
    fields: String,
}

impl Visit for LineWriter {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            let _ = write!(self.message, "{value:?}");
        } else {
            let _ = write!(self.fields, " {}={value:?}", field.name());
        }
    }
}

/// A layer that keeps the last [`SERVER_LOG_LINES_KEPT`] formatted events.
pub struct ServerLogLineLayer;

impl<S: Subscriber> Layer<S> for ServerLogLineLayer {
    fn on_event(&self, event: &Event<'_>, _context: Context<'_, S>) {
        let mut writer = LineWriter {
            message: String::new(),
            fields: String::new(),
        };
        event.record(&mut writer);
        let metadata = event.metadata();
        let line = format!(
            "{} {}: {}{}",
            metadata.level(),
            metadata.target(),
            writer.message,
            writer.fields
        );
        let mut lines = buffer()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if lines.len() >= SERVER_LOG_LINES_KEPT {
            lines.pop_front();
        }
        lines.push_back(line);
    }
}

/// The layer to add to the tracing registry.
pub fn server_log_layer() -> ServerLogLineLayer {
    ServerLogLineLayer
}

/// The kept log lines, oldest first.
pub fn recent_server_log_lines() -> Vec<String> {
    buffer()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .iter()
        .cloned()
        .collect()
}

/// A report gets the server's recent log lines and no facts of its own.
pub struct ServerLogAttachments;

impl ReportAttachments for ServerLogAttachments {
    fn facts(&self, _actor: &Actor) -> Vec<(String, String)> {
        Vec::new()
    }

    fn recent_logs(&self, _actor: &Actor) -> Vec<String> {
        recent_server_log_lines()
    }
}
