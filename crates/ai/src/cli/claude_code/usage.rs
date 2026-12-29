//! How much of the Claude plan is used, as Claude Code tells it.
//!
//! The tool is started for this one question and ends after it. No message goes to a
//! model, so asking uses nothing of the plan. The question, `get_usage`, is marked as
//! experimental by its makers: an answer in another form gives an error, never a guess.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use heem_core::ports::PortError;
use heem_protocol::ids::Timestamp;
use heem_protocol::usage_limits::{UsageAmount, UsageLimit};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use super::process::command;

/// How long the tool may take, its start included.
const ANSWER_LIMIT: Duration = Duration::from_secs(40);
/// The id of the one request.
const REQUEST_ID: &str = "heem-usage";

/// The windows of the plan, by their name in the answer.
const WINDOWS: [(&str, &str); 4] = [
    ("five_hour", "5 hours"),
    ("seven_day", "Week"),
    ("seven_day_opus", "Week, Opus"),
    ("seven_day_sonnet", "Week, Sonnet"),
];

/// Ask the tool at `binary_path`, signed in in `home_dir`. `Refused` when the sign-in
/// has no plan with limits.
pub async fn plan_usage(binary_path: &Path, home_dir: &Path) -> Result<Vec<UsageLimit>, PortError> {
    tokio::time::timeout(ANSWER_LIMIT, ask(binary_path, home_dir))
        .await
        .map_err(|_| PortError::timed_out("Claude Code did not answer in time"))?
}

async fn ask(binary_path: &Path, home_dir: &Path) -> Result<Vec<UsageLimit>, PortError> {
    let mut child = command(binary_path, home_dir)
        .args([
            "-p",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
            "--tools",
            "",
            "--setting-sources",
            "",
            "--disable-slash-commands",
            "--strict-mcp-config",
            "--mcp-config",
            r#"{"mcpServers":{}}"#,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|error| PortError::unavailable(format!("cannot start Claude Code: {error}")))?;
    let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
        return Err(PortError::other("Claude Code has no input or output"));
    };
    let request = json!({
        "type": "control_request",
        "request_id": REQUEST_ID,
        "request": { "subtype": "get_usage", "skip_behaviors": true },
    });
    let stopped = |_| PortError::unavailable("Claude Code stopped before it answered");
    stdin
        .write_all(format!("{request}\n").as_bytes())
        .await
        .map_err(stopped)?;
    stdin.flush().await.map_err(stopped)?;
    let mut lines = BufReader::new(stdout).lines();
    let mut answer = None;
    while let Some(line) = lines.next_line().await.map_err(stopped)? {
        answer = answer_of_line(&line);
        if answer.is_some() {
            break;
        }
    }
    let _ = child.kill().await;
    answer.unwrap_or_else(|| Err(stopped(std::io::ErrorKind::BrokenPipe.into())))
}

/// The answer to the question, when this line holds it.
pub(super) fn answer_of_line(line: &str) -> Option<Result<Vec<UsageLimit>, PortError>> {
    let line: Value = serde_json::from_str(line).ok()?;
    let answer = line.get("response")?;
    if line["type"] != "control_response" || answer["request_id"] != REQUEST_ID {
        return None;
    }
    if answer["subtype"] != "success" {
        return Some(Err(PortError::unavailable(
            "Claude Code did not tell the usage",
        )));
    }
    Some(limits_of(&answer["response"]))
}

fn limits_of(usage: &Value) -> Result<Vec<UsageLimit>, PortError> {
    match usage["rate_limits_available"].as_bool() {
        Some(true) => {}
        Some(false) => {
            return Err(PortError::refused(
                "Claude Code is signed in without a plan that has limits.",
            ));
        }
        None => {
            return Err(PortError::unavailable(
                "the answer of Claude Code cannot be read",
            ));
        }
    }
    let windows = &usage["rate_limits"];
    let mut limits: Vec<_> = WINDOWS
        .iter()
        .filter_map(|(key, name)| limit_of((*key).to_owned(), (*name).to_owned(), &windows[*key]))
        .collect();
    for window in windows["model_scoped"].as_array().into_iter().flatten() {
        if let Some(model) = window["display_name"].as_str() {
            limits.extend(limit_of(
                format!("week_of_model:{model}"),
                format!("Week, {model}"),
                window,
            ));
        }
    }
    let extra = &windows["extra_usage"];
    if extra["is_enabled"] == true {
        limits.extend(limit_of(
            "extra_usage".to_owned(),
            "Extra usage, month".to_owned(),
            extra,
        ));
    }
    if limits.is_empty() {
        return Err(PortError::unavailable("Claude Code told no limits"));
    }
    Ok(limits)
}

/// None when the tool does not know how much is used.
fn limit_of(limit_key: String, limit_name: String, window: &Value) -> Option<UsageLimit> {
    Some(UsageLimit {
        limit_key,
        limit_name,
        amount: UsageAmount::Percent {
            used_percent: window["utilization"].as_f64()?,
        },
        starts_again_at: window["resets_at"]
            .as_str()
            .and_then(|text| text.parse::<jiff::Timestamp>().ok())
            .map(|at| Timestamp(at.as_millisecond())),
    })
}
