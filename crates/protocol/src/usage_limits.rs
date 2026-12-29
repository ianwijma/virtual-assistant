//! Usage limits: how much of each outside service is used, as the service tells it.
//!
//! Admins only. A service that tells less shows less: nothing here is worked out or
//! guessed. The admin key of Cartesia is only ever sent to the server: no reply
//! carries it. A failed request is answered with `admin.refused`
//! ([`crate::admin::AdminRefused`]).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;
use crate::ids::Timestamp;

/// A service whose limits can be asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum UsageService {
    /// Claude Code, with a Claude subscription.
    ClaudeCode,
    /// Codex, with a ChatGPT subscription.
    Codex,
    /// OpenRouter.
    #[serde(rename = "openrouter")]
    #[ts(rename = "openrouter")]
    OpenRouter,
    /// ElevenLabs.
    #[serde(rename = "elevenlabs")]
    #[ts(rename = "elevenlabs")]
    ElevenLabs,
    /// Cartesia.
    Cartesia,
    /// Deepgram.
    Deepgram,
}

/// What an amount counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum UsageUnit {
    /// Characters of text.
    Characters,
    /// The service's own credits.
    Credits,
    /// US dollars.
    Dollars,
}

/// How far a limit is, in the form the service tells it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UsageAmount {
    /// Only a percentage.
    Percent {
        /// How much is used, from 0 to 100.
        used_percent: f64,
    },
    /// How much is used, out of how much.
    OutOf {
        /// How much is used. It can be more than the limit.
        used_amount: f64,
        /// The limit itself.
        limit_amount: f64,
        /// What both count.
        unit: UsageUnit,
    },
    /// Only what is left.
    Left {
        /// How much is left. It can be below zero.
        left_amount: f64,
        /// What it counts.
        unit: UsageUnit,
    },
}

/// One limit of a service.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct UsageLimit {
    /// Tells it from the service's other limits, and stays the same.
    pub limit_key: String,
    /// Its name for people, such as "5 hours".
    pub limit_name: String,
    /// How far it is.
    pub amount: UsageAmount,
    /// When it starts again. None: the service does not tell, or it never does.
    pub starts_again_at: Option<Timestamp>,
}

/// What is known of one service that is set up.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ServiceUsage {
    /// The service.
    pub service_name: UsageService,
    /// Its limits, as it told them last.
    pub limits: Vec<UsageLimit>,
    /// When it told them. None: it has not told any.
    pub told_at: Option<Timestamp>,
    /// Why it does not tell, or why the last try failed, in one sentence.
    pub problem: Option<String>,
}

/// Admin to server: read what is known. Old answers are asked again in the background.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct UsageLimitsRead {}

impl Message for UsageLimitsRead {
    const TYPE: &'static str = "usage_limits.read";
}

/// Below which amount of a service the admins are warned.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct UsageBalanceWarning {
    /// The service.
    pub service_name: UsageService,
    /// The amount, in what the service counts.
    pub warn_below_amount: f64,
}

/// Admin to server: store when the admins are warned.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct UsageLimitsSettingsWrite {
    /// From which percentage the admins are warned, 1 to 99. None: only when a limit
    /// is reached.
    pub warn_at_percent: Option<u8>,
    /// The warnings for what is left. A service that is not in it has none.
    pub balance_warnings: Vec<UsageBalanceWarning>,
    /// A new admin key for Cartesia. Absent: the stored one stays. Empty: it is removed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub cartesia_admin_key: Option<String>,
}

impl Message for UsageLimitsSettingsWrite {
    const TYPE: &'static str = "usage_limits.settings_write";
}

/// Server to admin: what is known. Answers `usage_limits.read` and
/// `usage_limits.settings_write`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct UsageLimitsState {
    /// The services that are set up.
    pub services: Vec<ServiceUsage>,
    /// The services are being asked now: read again in a moment.
    pub is_asking: bool,
    /// From which percentage the admins are warned. None: only when a limit is reached.
    pub warn_at_percent: Option<u8>,
    /// The warnings for what is left, also of a service that is not in `services` now.
    pub balance_warnings: Vec<UsageBalanceWarning>,
    /// Whether an admin key for Cartesia is stored. The key itself is never sent.
    pub has_cartesia_admin_key: bool,
}

impl Message for UsageLimitsState {
    const TYPE: &'static str = "usage_limits.state";
}
