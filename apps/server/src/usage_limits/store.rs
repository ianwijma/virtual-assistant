//! Where it is kept when the admins are warned, and what they were told already.

use std::collections::HashMap;

use heem_core::ports::PortError;
use heem_protocol::ids::Timestamp;
use heem_protocol::usage_limits::{UsageBalanceWarning, UsageService};
use rusqlite::{OptionalExtension, params};

use super::SERVICES;
use super::notices::{Notice, NoticeLevel};
use crate::db::Database;

/// The name a service is stored under.
pub(super) fn service_key(service: UsageService) -> &'static str {
    match service {
        UsageService::ClaudeCode => "claude_code",
        UsageService::Codex => "codex",
        UsageService::OpenRouter => "openrouter",
        UsageService::ElevenLabs => "elevenlabs",
        UsageService::Cartesia => "cartesia",
        UsageService::Deepgram => "deepgram",
    }
}

/// When the admins are warned.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct WarningSettings {
    /// From which percentage. None: only when a limit is reached.
    pub warn_at_percent: Option<u8>,
    /// For the services that tell only what is left.
    pub balance_warnings: Vec<UsageBalanceWarning>,
}

impl WarningSettings {
    /// Below which amount of a service the admins are warned.
    pub fn warn_below(&self, service: UsageService) -> Option<f64> {
        self.balance_warnings
            .iter()
            .find(|warning| warning.service_name == service)
            .map(|warning| warning.warn_below_amount)
    }
}

pub(super) struct UsageLimitStore {
    db: Database,
}

impl UsageLimitStore {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn settings(&self) -> Result<WarningSettings, PortError> {
        self.db.with(|connection| {
            let warn_at_percent = connection
                .query_row(
                    "SELECT warn_at_percent FROM usage_limit_settings",
                    [],
                    |row| row.get(0),
                )
                .optional()?
                .flatten();
            let mut statement = connection
                .prepare("SELECT service_name, warn_below_amount FROM usage_balance_warnings")?;
            let stored: HashMap<String, f64> = statement
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<Result<_, _>>()?;
            Ok(WarningSettings {
                warn_at_percent,
                balance_warnings: SERVICES
                    .into_iter()
                    .filter_map(|service_name| {
                        Some(UsageBalanceWarning {
                            service_name,
                            warn_below_amount: *stored.get(service_key(service_name))?,
                        })
                    })
                    .collect(),
            })
        })
    }

    pub fn save_settings(
        &self,
        warn_at_percent: Option<u8>,
        balance_warnings: &[UsageBalanceWarning],
    ) -> Result<(), PortError> {
        self.db.with(|connection| {
            let transaction = connection.transaction()?;
            transaction.execute(
                "INSERT OR REPLACE INTO usage_limit_settings (settings_row, warn_at_percent) \
                 VALUES (1, ?1)",
                [warn_at_percent],
            )?;
            transaction.execute("DELETE FROM usage_balance_warnings", [])?;
            for warning in balance_warnings {
                transaction.execute(
                    "INSERT OR REPLACE INTO usage_balance_warnings \
                     (service_name, warn_below_amount) VALUES (?1, ?2)",
                    params![service_key(warning.service_name), warning.warn_below_amount],
                )?;
            }
            transaction.commit()
        })
    }

    /// What the admins were told about a limit.
    pub fn notice(
        &self,
        service: UsageService,
        limit_key: &str,
    ) -> Result<Option<Notice>, PortError> {
        self.db.with(|connection| {
            connection
                .query_row(
                    "SELECT notice_level, starts_again_at FROM usage_limit_notices \
                     WHERE service_name = ?1 AND limit_key = ?2",
                    params![service_key(service), limit_key],
                    |row| {
                        let level: String = row.get(0)?;
                        Ok(Notice {
                            level: if level == "reached" {
                                NoticeLevel::Reached
                            } else {
                                NoticeLevel::Near
                            },
                            starts_again_at: row.get::<_, Option<i64>>(1)?.map(Timestamp),
                        })
                    },
                )
                .optional()
        })
    }

    /// Note what the admins are told about a limit. None: nothing any more.
    pub fn set_notice(
        &self,
        service: UsageService,
        limit_key: &str,
        notice: Option<Notice>,
    ) -> Result<(), PortError> {
        self.db.with(|connection| {
            match notice {
                Some(notice) => connection.execute(
                    "INSERT OR REPLACE INTO usage_limit_notices \
                     (service_name, limit_key, notice_level, starts_again_at) \
                     VALUES (?1, ?2, ?3, ?4)",
                    params![
                        service_key(service),
                        limit_key,
                        match notice.level {
                            NoticeLevel::Near => "near",
                            NoticeLevel::Reached => "reached",
                        },
                        notice.starts_again_at.map(|at| at.0)
                    ],
                )?,
                None => connection.execute(
                    "DELETE FROM usage_limit_notices WHERE service_name = ?1 AND limit_key = ?2",
                    params![service_key(service), limit_key],
                )?,
            };
            Ok(())
        })
    }
}
