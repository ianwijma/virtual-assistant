//! How much of the ChatGPT plan is used, as Codex tells it.
//!
//! A process of its own is started for the question and ends after it, so a running
//! conversation is never touched. No thread is made and no message goes to a model.

use std::path::Path;
use std::sync::Arc;

use heem_core::ports::PortError;
use heem_protocol::ids::Timestamp;
use heem_protocol::usage_limits::{UsageAmount, UsageLimit};
use serde_json::{Value, json};

use super::rpc::{Launch, RequestFailure, Rpc};
use super::{CodexConfig, KillOnDrop, TURN_SILENCE_LIMIT};

/// Codex's own name for its normal limit. Its windows need no name in front.
const MAIN_LIMIT: &str = "codex";

/// Ask the tool at `binary_path`, signed in in `home_dir`. `Refused` when the sign-in
/// has no plan with limits.
pub async fn plan_usage(binary_path: &Path, home_dir: &Path) -> Result<Vec<UsageLimit>, PortError> {
    let config = CodexConfig::new(binary_path.to_path_buf(), home_dir.to_path_buf());
    let rpc = Rpc::start(Launch {
        binary_path: &config.binary_path,
        home_dir: &config.home_dir,
        work_dir: &config.work_dir(),
        silence_limit: TURN_SILENCE_LIMIT,
    })?;
    // Also ended when the caller gives up.
    let _ended = KillOnDrop(Some(Arc::clone(&rpc)));
    rpc.request(
        "initialize",
        json!({"clientInfo": {"name": "heem", "version": env!("CARGO_PKG_VERSION")}}),
    )
    .await?;
    rpc.notify("initialized");
    let answer = rpc
        .try_request("account/rateLimits/read", json!({}))
        .await
        .map_err(|failure| match failure {
            // Such as a sign-in with an API key, which has no plan.
            RequestFailure::Refused(_) => {
                PortError::refused("Codex does not tell the usage of this account.")
            }
            other => other.into_error(),
        })?;
    limits_of(&answer)
}

pub(super) fn limits_of(answer: &Value) -> Result<Vec<UsageLimit>, PortError> {
    let mut limits = Vec::new();
    match answer["rateLimitsByLimitId"].as_object() {
        Some(by_id) if !by_id.is_empty() => {
            // Codex's normal limit first, then the others by name.
            let mut ids: Vec<_> = by_id.keys().collect();
            ids.sort_by_key(|id| (id.as_str() != MAIN_LIMIT, id.as_str()));
            for id in ids {
                add_windows(&mut limits, id, &by_id[id]);
            }
        }
        _ => add_windows(&mut limits, MAIN_LIMIT, &answer["rateLimits"]),
    }
    if limits.is_empty() {
        return Err(PortError::unavailable("Codex told no limits"));
    }
    Ok(limits)
}

fn add_windows(limits: &mut Vec<UsageLimit>, limit_id: &str, snapshot: &Value) {
    for slot in ["primary", "secondary"] {
        let window = &snapshot[slot];
        let Some(used_percent) = window["usedPercent"].as_f64() else {
            continue;
        };
        let length = window["windowDurationMins"].as_u64();
        let window_name = length.map_or_else(|| "Limit".to_owned(), window_name);
        let limit_name = if limit_id == MAIN_LIMIT {
            window_name
        } else {
            let name = snapshot["limitName"].as_str().unwrap_or(limit_id);
            format!("{window_name}, {name}")
        };
        limits.push(UsageLimit {
            limit_key: format!("{limit_id}:{slot}"),
            limit_name,
            amount: UsageAmount::Percent { used_percent },
            starts_again_at: window["resetsAt"]
                .as_i64()
                .map(|seconds| Timestamp(seconds.saturating_mul(1000))),
        });
    }
}

/// "5 hours", or "Week" for the length of a week.
fn window_name(minutes: u64) -> String {
    const HOUR: u64 = 60;
    const DAY: u64 = 24 * HOUR;
    let counted = |count: u64, one: &str| {
        if count == 1 {
            format!("1 {one}")
        } else {
            format!("{count} {one}s")
        }
    };
    match minutes {
        _ if minutes == 7 * DAY => "Week".to_owned(),
        _ if minutes >= DAY && minutes.is_multiple_of(DAY) => counted(minutes / DAY, "day"),
        _ if minutes >= HOUR && minutes.is_multiple_of(HOUR) => counted(minutes / HOUR, "hour"),
        _ => counted(minutes, "minute"),
    }
}
