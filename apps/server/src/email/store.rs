//! The email tables: the watched mailboxes. `emails` is written by the watch.

use heem_core::ports::PortError;
use heem_protocol::email::{EmailNotificationLevel, ImapSecurity, MailboxSettings, SmtpSecurity};
use heem_protocol::ids::{PersonId, Timestamp};
use rusqlite::types::Type;
use rusqlite::{OptionalExtension, Row, params};

use crate::db::Database;

/// The email tables of the database.
#[derive(Clone)]
pub struct EmailStore {
    db: Database,
}

const MAILBOX_COLUMNS: &str = "mailbox_id, owner_person_id, email_address, imap_host, imap_port, \
    imap_security, smtp_host, smtp_port, smtp_security, login_name, notification_level, \
    kept_for_days";

impl EmailStore {
    /// A store over the database.
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    /// Every mailbox, in the order they were added. `has_app_password` is false:
    /// the vault knows, not the table.
    pub fn mailboxes(&self) -> Result<Vec<MailboxSettings>, PortError> {
        self.db.with(|connection| {
            let mut statement = connection.prepare(&format!(
                "SELECT {MAILBOX_COLUMNS} FROM email_mailboxes ORDER BY created_at, mailbox_id"
            ))?;
            statement
                .query_map([], read_mailbox)?
                .collect::<rusqlite::Result<Vec<_>>>()
        })
    }

    /// One mailbox, or none.
    pub fn mailbox(&self, mailbox_id: &str) -> Result<Option<MailboxSettings>, PortError> {
        self.db.with(|connection| {
            connection
                .query_row(
                    &format!("SELECT {MAILBOX_COLUMNS} FROM email_mailboxes WHERE mailbox_id = ?1"),
                    [mailbox_id],
                    read_mailbox,
                )
                .optional()
        })
    }

    /// Whether a person is in the household.
    pub fn person_exists(&self, person: &PersonId) -> Result<bool, PortError> {
        self.db.with(|connection| {
            connection
                .query_row(
                    "SELECT 1 FROM people WHERE person_id = ?1",
                    [&person.0],
                    |_| Ok(()),
                )
                .optional()
                .map(|row| row.is_some())
        })
    }

    /// Add a mailbox, or change the settings of the one with the same id. The
    /// place in the inbox the watch has reached is kept.
    pub fn save_mailbox(
        &self,
        mailbox: &MailboxSettings,
        created_at: Timestamp,
    ) -> Result<(), PortError> {
        self.db.with(|connection| {
            connection.execute(
                "INSERT INTO email_mailboxes (mailbox_id, owner_person_id, email_address, \
                 imap_host, imap_port, imap_security, smtp_host, smtp_port, smtp_security, \
                 login_name, notification_level, kept_for_days, created_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13) \
                 ON CONFLICT (mailbox_id) DO UPDATE SET \
                 owner_person_id = excluded.owner_person_id, \
                 email_address = excluded.email_address, imap_host = excluded.imap_host, \
                 imap_port = excluded.imap_port, imap_security = excluded.imap_security, \
                 smtp_host = excluded.smtp_host, smtp_port = excluded.smtp_port, \
                 smtp_security = excluded.smtp_security, login_name = excluded.login_name, \
                 notification_level = excluded.notification_level, \
                 kept_for_days = excluded.kept_for_days",
                params![
                    mailbox.mailbox_id,
                    mailbox.owner_person_id.0,
                    mailbox.email_address,
                    mailbox.imap_host,
                    mailbox.imap_port,
                    imap_security_name(mailbox.imap_security),
                    mailbox.smtp_host,
                    mailbox.smtp_port,
                    smtp_security_name(mailbox.smtp_security),
                    mailbox.login_name,
                    level_name(mailbox.notification_level),
                    mailbox.kept_for_days,
                    created_at.0,
                ],
            )?;
            Ok(())
        })
    }

    /// Remove a mailbox and, with it, its emails. Returns whether there was one.
    pub fn remove_mailbox(&self, mailbox_id: &str) -> Result<bool, PortError> {
        self.db.with(|connection| {
            let removed = connection.execute(
                "DELETE FROM email_mailboxes WHERE mailbox_id = ?1",
                [mailbox_id],
            )?;
            Ok(removed > 0)
        })
    }
}

fn read_mailbox(row: &Row<'_>) -> rusqlite::Result<MailboxSettings> {
    Ok(MailboxSettings {
        mailbox_id: row.get(0)?,
        owner_person_id: PersonId(row.get(1)?),
        email_address: row.get(2)?,
        imap_host: row.get(3)?,
        imap_port: row.get(4)?,
        imap_security: parse_imap_security(&row.get::<_, String>(5)?).ok_or_else(|| bad_text(5))?,
        smtp_host: row.get(6)?,
        smtp_port: row.get(7)?,
        smtp_security: parse_smtp_security(&row.get::<_, String>(8)?).ok_or_else(|| bad_text(8))?,
        login_name: row.get(9)?,
        notification_level: parse_level(&row.get::<_, String>(10)?).ok_or_else(|| bad_text(10))?,
        kept_for_days: row.get(11)?,
        has_app_password: false,
    })
}

fn bad_text(column: usize) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        column,
        Type::Text,
        "not a known value".to_string().into(),
    )
}

fn imap_security_name(security: ImapSecurity) -> &'static str {
    match security {
        ImapSecurity::Tls => "tls",
        ImapSecurity::None => "none",
    }
}

fn parse_imap_security(name: &str) -> Option<ImapSecurity> {
    match name {
        "tls" => Some(ImapSecurity::Tls),
        "none" => Some(ImapSecurity::None),
        _ => None,
    }
}

fn smtp_security_name(security: SmtpSecurity) -> &'static str {
    match security {
        SmtpSecurity::Tls => "tls",
        SmtpSecurity::Starttls => "starttls",
        SmtpSecurity::None => "none",
    }
}

fn parse_smtp_security(name: &str) -> Option<SmtpSecurity> {
    match name {
        "tls" => Some(SmtpSecurity::Tls),
        "starttls" => Some(SmtpSecurity::Starttls),
        "none" => Some(SmtpSecurity::None),
        _ => None,
    }
}

fn level_name(level: EmailNotificationLevel) -> &'static str {
    match level {
        EmailNotificationLevel::Least => "least",
        EmailNotificationLevel::Title => "title",
        EmailNotificationLevel::Summary => "summary",
    }
}

fn parse_level(name: &str) -> Option<EmailNotificationLevel> {
    match name {
        "least" => Some(EmailNotificationLevel::Least),
        "title" => Some(EmailNotificationLevel::Title),
        "summary" => Some(EmailNotificationLevel::Summary),
        _ => None,
    }
}
