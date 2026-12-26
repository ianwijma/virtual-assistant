//! The email tables: the watched mailboxes. `emails` is written by the watch,
//! and by a search that finds an email at the mail provider.

use heem_core::ports::PortError;
use heem_protocol::email::{
    EmailNotificationLevel, EmailReference, ImapSecurity, MailboxOwner, MailboxSettings,
    SmtpSecurity,
};
use heem_protocol::ids::{PersonId, Timestamp};
use heem_protocol::notifications::NotificationId;
use rusqlite::types::Type;
use rusqlite::{OptionalExtension, Row, params};

use crate::db::Database;

/// The email tables of the database.
#[derive(Clone)]
pub struct EmailStore {
    db: Database,
}

/// How far the watch has read a mailbox.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cursor {
    /// The highest email number seen. None before the first check.
    pub last_seen_uid: Option<u32>,
    /// The inbox's number series. When it changes, the numbers start again.
    pub uid_validity: Option<u32>,
}

/// A mailbox as one look at the table found it: its settings, how far the
/// watch has read it, and its generation. The watch and a reply work from one
/// of these, so they never mix the settings of one account with another's.
pub struct StoredMailbox {
    pub settings: MailboxSettings,
    /// Goes up when the mailbox is replaced by another account or owner.
    pub generation: i64,
    pub cursor: Cursor,
}

/// A new email, as it is kept: noticed by the watch, or found by a search.
pub struct NewEmail {
    pub email_id: String,
    /// The id of the notification that will be posted for it. `None`: found
    /// by a search, and never notified.
    pub notification_id: Option<String>,
    pub mailbox_id: String,
    pub imap_uid: u32,
    pub uid_validity: u32,
    pub message_id_header: Option<String>,
    pub from_address: String,
    pub from_display: String,
    pub reply_address: String,
    pub to_addresses: String,
    pub subject: String,
    pub sent_at: Option<Timestamp>,
    pub body_text: String,
    /// False: the text could not be fetched, and `body_text` says so.
    pub body_text_complete: bool,
    pub attachment_count: u32,
    pub received_at: Timestamp,
}

/// An email that was kept and has no notification yet.
pub struct UnnotifiedEmail {
    pub email_id: String,
    pub notification_id: String,
    pub from_display: String,
    pub subject: String,
    pub body_text: String,
    /// The login code saved by an earlier try to post the notification.
    pub saved_login_code: Option<String>,
}

/// An email as a device asked for it, with whose mailbox it came to.
pub struct EmailForDevice {
    /// None: the household's mailbox.
    pub owner: Option<PersonId>,
    pub email_id: String,
    pub from_address: String,
    pub reply_address: String,
    pub to_addresses: String,
    pub subject: String,
    pub sent_at: Option<i64>,
    pub body_text: String,
    pub attachment_count: u32,
    /// The login code found when the email arrived. Never logged.
    pub login_code: Option<String>,
    /// Without angle brackets.
    pub message_id_header: Option<String>,
    /// The sender's name.
    pub from_display: String,
    /// The mailbox's level of notification.
    pub notification_level: EmailNotificationLevel,
    /// The address of the mailbox it came to.
    pub mailbox_address: String,
}

impl EmailForDevice {
    /// Whether this person may open the email: the owner of its mailbox, or
    /// anyone of the household when the mailbox is the household's.
    pub fn is_for(&self, person: &PersonId) -> bool {
        self.owner.as_ref().is_none_or(|owner| owner == person)
    }
}

/// The email a reply answers, with the mailbox it came to.
pub struct EmailToReply {
    pub mailbox: MailboxSettings,
    /// The mailbox's generation when this was read.
    pub generation: i64,
    /// The notification of the email. An email that never had one, as a search found
    /// it, gives its own id here, which names no notification.
    pub notification_id: NotificationId,
    /// Where the reply goes.
    pub reply_address: String,
    pub subject: String,
    /// Without angle brackets.
    pub message_id_header: Option<String>,
}

/// An email as the assistant reads it.
pub struct EmailToRead {
    pub email_id: String,
    pub from_address: String,
    pub to_addresses: String,
    pub subject: String,
    pub sent_at: Option<i64>,
    pub body_text: String,
    pub attachment_count: u32,
}

/// What a search of the kept emails asks for.
pub struct KeptSearch<'a> {
    /// Each word must be found.
    pub words: &'a [String],
    /// Part of the sender's name or address.
    pub from: Option<&'a str>,
    /// Sent at or after.
    pub since: Option<Timestamp>,
    /// Sent before.
    pub before: Option<Timestamp>,
}

/// A kept email a search found. `email_read` reads its text.
pub struct KeptMatch {
    pub email_id: String,
    pub mailbox_id: String,
    /// The mailbox's generation when the search read it.
    pub generation: i64,
    pub from_display: String,
    pub from_address: String,
    pub subject: String,
    pub sent_at: Option<i64>,
    pub attachment_count: u32,
}

/// A `LIKE` pattern that finds `text` anywhere, with `%`, `_` and `\` taken
/// as they are.
fn like_pattern(text: &str) -> String {
    let escaped = text
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}

const MAILBOX_COLUMNS: &str = "mailbox_id, owner_person_id, email_address, imap_host, imap_port, \
    imap_security, smtp_host, smtp_port, smtp_security, login_name, notification_level, \
    kept_for_days, generation, last_seen_uid, uid_validity";

impl EmailStore {
    /// A store over the database.
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    /// Every mailbox, in the order they were added. `has_app_password` is false:
    /// the vault knows, not the table.
    pub fn mailboxes(&self) -> Result<Vec<StoredMailbox>, PortError> {
        self.db.with(|connection| {
            let mut statement = connection.prepare(&format!(
                "SELECT {MAILBOX_COLUMNS} FROM email_mailboxes ORDER BY created_at, mailbox_id"
            ))?;
            statement
                .query_map([], read_stored_mailbox)?
                .collect::<rusqlite::Result<Vec<_>>>()
        })
    }

    /// One mailbox, or none.
    pub fn mailbox(&self, mailbox_id: &str) -> Result<Option<StoredMailbox>, PortError> {
        self.db.with(|connection| {
            connection
                .query_row(
                    &format!("SELECT {MAILBOX_COLUMNS} FROM email_mailboxes WHERE mailbox_id = ?1"),
                    [mailbox_id],
                    read_stored_mailbox,
                )
                .optional()
        })
    }

    /// Whether the mailbox still has this generation.
    pub fn generation_is_current(
        &self,
        mailbox_id: &str,
        generation: i64,
    ) -> Result<bool, PortError> {
        self.db.with(|connection| {
            connection.query_row(
                "SELECT EXISTS (SELECT 1 FROM email_mailboxes \
                 WHERE mailbox_id = ?1 AND generation = ?2)",
                params![mailbox_id, generation],
                |row| row.get(0),
            )
        })
    }

    /// Whether the mailbox still has this generation and is open to the
    /// person: theirs, or the household's.
    pub fn mailbox_open_to(
        &self,
        person: &PersonId,
        mailbox_id: &str,
        generation: i64,
    ) -> Result<bool, PortError> {
        self.db.with(|connection| {
            connection.query_row(
                "SELECT EXISTS (SELECT 1 FROM email_mailboxes \
                 WHERE mailbox_id = ?1 AND generation = ?2 \
                 AND (owner_person_id = ?3 OR owner_person_id IS NULL))",
                params![mailbox_id, generation, person.0],
                |row| row.get(0),
            )
        })
    }

    /// Count one more look that could not fetch the text of a new email.
    /// Returns how many looks failed so far, or `None` when the mailbox no
    /// longer has `generation`: nothing was stored.
    pub fn add_text_fetch_failure(
        &self,
        mailbox_id: &str,
        generation: i64,
        uid_validity: u32,
        imap_uid: u32,
    ) -> Result<Option<u32>, PortError> {
        self.db.with(|connection| {
            connection
                .query_row(
                    "INSERT INTO email_text_fetch_failures \
                     (mailbox_id, uid_validity, imap_uid, failed_tries) \
                     SELECT ?1, ?2, ?3, 1 WHERE EXISTS (SELECT 1 FROM email_mailboxes \
                       WHERE mailbox_id = ?1 AND generation = ?4) \
                     ON CONFLICT (mailbox_id, uid_validity, imap_uid) \
                     DO UPDATE SET failed_tries = failed_tries + 1 \
                     RETURNING failed_tries",
                    params![mailbox_id, uid_validity, imap_uid, generation],
                    |row| row.get(0),
                )
                .optional()
        })
    }

    /// The notifications of deleted emails that are still to be removed.
    pub fn pending_notification_removals(&self) -> Result<Vec<String>, PortError> {
        self.db.with(|connection| {
            let mut statement =
                connection.prepare("SELECT notification_id FROM email_notification_removals")?;
            statement.query_map([], |row| row.get(0))?.collect()
        })
    }

    /// Note that the notification of a deleted email was removed.
    pub fn notification_removed(&self, notification_id: &str) -> Result<(), PortError> {
        self.db.with(|connection| {
            connection.execute(
                "DELETE FROM email_notification_removals WHERE notification_id = ?1",
                [notification_id],
            )?;
            Ok(())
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
    /// place in the inbox the watch has reached is kept. An existing mailbox
    /// is only changed when it still has `generation`, the one the edit read:
    /// returns false when it does not, and nothing was stored.
    pub fn save_mailbox(
        &self,
        mailbox: &MailboxSettings,
        created_at: Timestamp,
        generation: i64,
    ) -> Result<bool, PortError> {
        self.db.with(|connection| {
            let changed = connection.execute(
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
                 kept_for_days = excluded.kept_for_days \
                 WHERE email_mailboxes.generation = ?14",
                params![
                    mailbox.mailbox_id,
                    owner_person(&mailbox.owner),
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
                    generation,
                ],
            )?;
            Ok(changed > 0)
        })
    }

    /// Record how far the watch has read a mailbox, when the mailbox still has
    /// the generation the watch read. Returns false when it does not: nothing
    /// was stored.
    pub fn set_cursor(
        &self,
        mailbox_id: &str,
        generation: i64,
        cursor: Cursor,
    ) -> Result<bool, PortError> {
        self.db.with(|connection| {
            let changed = connection.execute(
                "UPDATE email_mailboxes SET last_seen_uid = ?1, uid_validity = ?2 \
                 WHERE mailbox_id = ?3 AND generation = ?4",
                params![
                    cursor.last_seen_uid,
                    cursor.uid_validity,
                    mailbox_id,
                    generation
                ],
            )?;
            Ok(changed > 0)
        })
    }

    /// The name of a person, when one is set.
    pub fn person_name(&self, person: &PersonId) -> Result<Option<String>, PortError> {
        self.db.with(|connection| {
            connection
                .query_row(
                    "SELECT person_name FROM people WHERE person_id = ?1",
                    [&person.0],
                    |row| row.get(0),
                )
                .optional()
                .map(Option::flatten)
        })
    }

    /// Keep a new email, when its mailbox still has the generation the watch
    /// read. Returns false when its number was already kept, or the mailbox
    /// was replaced: nothing was stored. When a search kept the email first,
    /// the watch gives it its notification. Its failed text fetches are forgotten.
    pub fn insert_email(&self, email: &NewEmail, generation: i64) -> Result<bool, PortError> {
        self.db.with(|connection| {
            let transaction = connection.transaction()?;
            let changed = insert_email_on(&transaction, email, generation)?;
            transaction.execute(
                "DELETE FROM email_text_fetch_failures \
                 WHERE mailbox_id = ?1 AND uid_validity = ?2 AND imap_uid = ?3",
                params![email.mailbox_id, email.uid_validity, email.imap_uid],
            )?;
            transaction.commit()?;
            Ok(changed)
        })
    }

    /// Keep an email a search found, when its mailbox still has the generation
    /// the search read. It gets no notification. Returns the id of the kept
    /// email: this one, or the one kept before with the same number. `None`
    /// when the mailbox was replaced: nothing was stored.
    pub fn keep_found_email(
        &self,
        email: &NewEmail,
        generation: i64,
    ) -> Result<Option<String>, PortError> {
        self.db.with(|connection| {
            insert_email_on(connection, email, generation)?;
            connection
                .query_row(
                    "SELECT e.email_id FROM emails e \
                     JOIN email_mailboxes m ON m.mailbox_id = e.mailbox_id \
                     WHERE e.mailbox_id = ?1 AND e.uid_validity = ?2 AND e.imap_uid = ?3 \
                     AND m.generation = ?4",
                    params![
                        email.mailbox_id,
                        email.uid_validity,
                        email.imap_uid,
                        generation
                    ],
                    |row| row.get(0),
                )
                .optional()
        })
    }

    /// The emails of a mailbox whose notification was not saved yet, oldest
    /// first. An email a search found has no notification and is not here.
    pub fn unnotified_emails(&self, mailbox_id: &str) -> Result<Vec<UnnotifiedEmail>, PortError> {
        self.db.with(|connection| {
            let mut statement = connection.prepare(
                "SELECT e.email_id, e.notification_id, e.from_display, e.subject, e.body_text, \
                 c.login_code FROM emails e \
                 LEFT JOIN email_login_codes c ON c.email_id = e.email_id \
                 WHERE e.mailbox_id = ?1 AND e.notification_id IS NOT NULL \
                 AND e.notified_at IS NULL \
                 ORDER BY e.received_at, e.imap_uid",
            )?;
            statement
                .query_map([mailbox_id], |row| {
                    Ok(UnnotifiedEmail {
                        email_id: row.get(0)?,
                        notification_id: row.get(1)?,
                        from_display: row.get(2)?,
                        subject: row.get(3)?,
                        body_text: row.get(4)?,
                        saved_login_code: row.get(5)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()
        })
    }

    /// Keep the login code found in an email, before the notification that
    /// offers it is sent, so Copy code finds it from the first tap and a retry
    /// reuses it. The code goes when the email goes.
    pub fn set_login_code(&self, email_id: &str, login_code: &str) -> Result<(), PortError> {
        self.db.with(|connection| {
            connection.execute(
                "INSERT OR REPLACE INTO email_login_codes (email_id, login_code) \
                 VALUES (?1, ?2)",
                params![email_id, login_code],
            )?;
            Ok(())
        })
    }

    /// Note that the notification of an email was saved, in the transaction
    /// that saves the notification.
    pub fn set_email_notified(
        transaction: &rusqlite::Transaction<'_>,
        email_id: &str,
        at: Timestamp,
    ) -> rusqlite::Result<()> {
        transaction.execute(
            "UPDATE emails SET notified_at = ?1 WHERE email_id = ?2",
            params![at.0, email_id],
        )?;
        Ok(())
    }

    /// The email a device named, with whose mailbox it came to. None past its
    /// kept period, also before the watch has removed it. Whether the person
    /// may open it is for the caller to check, with `is_for`.
    pub fn email_for_device(
        &self,
        reference: &EmailReference,
        now: Timestamp,
    ) -> Result<Option<EmailForDevice>, PortError> {
        let (column, id) = match reference {
            EmailReference::Notification { notification_id } => {
                ("notification_id", &notification_id.0)
            }
            EmailReference::Email { email_id } => ("email_id", email_id),
        };
        self.db.with(|connection| {
            connection
                .query_row(
                    &format!(
                        "SELECT m.owner_person_id, e.email_id, e.from_address, e.reply_address, \
                         e.to_addresses, e.subject, e.sent_at, e.body_text, e.attachment_count, \
                         c.login_code, e.message_id_header, e.from_display, m.notification_level, \
                         m.email_address \
                         FROM emails e JOIN email_mailboxes m ON m.mailbox_id = e.mailbox_id \
                         LEFT JOIN email_login_codes c ON c.email_id = e.email_id \
                         WHERE e.{column} = ?1 \
                         AND e.received_at >= ?2 - 86400000 * m.kept_for_days"
                    ),
                    params![id, now.0],
                    |row| {
                        Ok(EmailForDevice {
                            owner: row.get::<_, Option<String>>(0)?.map(PersonId),
                            email_id: row.get(1)?,
                            from_address: row.get(2)?,
                            reply_address: row.get(3)?,
                            to_addresses: row.get(4)?,
                            subject: row.get(5)?,
                            sent_at: row.get(6)?,
                            body_text: row.get(7)?,
                            attachment_count: row.get(8)?,
                            login_code: row.get(9)?,
                            message_id_header: row.get(10)?,
                            from_display: row.get(11)?,
                            notification_level: parse_level(&row.get::<_, String>(12)?)
                                .ok_or_else(|| bad_text(12))?,
                            mailbox_address: row.get(13)?,
                        })
                    },
                )
                .optional()
        })
    }

    /// The email of a person's mailboxes, or the household's, to reply to, with
    /// this id. `None` when there is none, or when the email is in someone
    /// else's mailbox.
    pub fn email_to_reply(
        &self,
        person: &PersonId,
        email_id: &str,
    ) -> Result<Option<EmailToReply>, PortError> {
        self.db.with(|connection| {
            connection
                .query_row(
                    "SELECT m.mailbox_id, m.owner_person_id, m.email_address, m.imap_host, \
                     m.imap_port, m.imap_security, m.smtp_host, m.smtp_port, m.smtp_security, \
                     m.login_name, m.notification_level, m.kept_for_days, \
                     e.reply_address, e.subject, e.message_id_header, m.generation, \
                     COALESCE(e.notification_id, e.email_id) \
                     FROM emails e JOIN email_mailboxes m ON m.mailbox_id = e.mailbox_id \
                     WHERE (m.owner_person_id = ?1 OR m.owner_person_id IS NULL) \
                     AND e.email_id = ?2",
                    params![person.0, email_id],
                    |row| {
                        Ok(EmailToReply {
                            mailbox: read_mailbox(row)?,
                            reply_address: row.get(12)?,
                            subject: row.get(13)?,
                            message_id_header: row.get(14)?,
                            generation: row.get(15)?,
                            notification_id: NotificationId(row.get(16)?),
                        })
                    },
                )
                .optional()
        })
    }

    /// An email of a person's mailboxes to read: the one with this id, or the
    /// newest by its own date when no id is given, so an old email a search
    /// kept is not taken for the newest. `None` when there is none, or when
    /// the email is in someone else's mailbox.
    pub fn email_to_read(
        &self,
        person: &PersonId,
        email_id: Option<&str>,
    ) -> Result<Option<EmailToRead>, PortError> {
        self.db.with(|connection| {
            connection
                .query_row(
                    "SELECT e.email_id, e.from_address, e.to_addresses, e.subject, e.sent_at, \
                     e.body_text, e.attachment_count \
                     FROM emails e JOIN email_mailboxes m ON m.mailbox_id = e.mailbox_id \
                     WHERE (m.owner_person_id = ?1 OR m.owner_person_id IS NULL) \
                     AND (?2 IS NULL OR e.email_id = ?2) \
                     ORDER BY COALESCE(e.sent_at, e.received_at) DESC, e.received_at DESC, \
                     e.imap_uid DESC LIMIT 1",
                    params![person.0, email_id],
                    |row| {
                        Ok(EmailToRead {
                            email_id: row.get(0)?,
                            from_address: row.get(1)?,
                            to_addresses: row.get(2)?,
                            subject: row.get(3)?,
                            sent_at: row.get(4)?,
                            body_text: row.get(5)?,
                            attachment_count: row.get(6)?,
                        })
                    },
                )
                .optional()
        })
    }

    /// The kept emails of a person's mailboxes, and the household's, that hold
    /// every word (in the subject, the sender or the text), from the sender
    /// when one is given, and sent in the range. The newest first, at most `most`.
    pub fn search_kept(
        &self,
        person: &PersonId,
        search: &KeptSearch<'_>,
        most: usize,
    ) -> Result<Vec<KeptMatch>, PortError> {
        let mut sql = String::from(
            "SELECT e.email_id, e.from_display, e.from_address, e.subject, e.sent_at, \
             e.attachment_count, e.mailbox_id, m.generation \
             FROM emails e JOIN email_mailboxes m ON m.mailbox_id = e.mailbox_id \
             WHERE (m.owner_person_id = ?1 OR m.owner_person_id IS NULL)",
        );
        let mut values: Vec<rusqlite::types::Value> = vec![person.0.clone().into()];
        for word in search.words {
            values.push(like_pattern(word).into());
            let at = values.len();
            sql.push_str(&format!(
                " AND (e.subject LIKE ?{at} ESCAPE '\\' OR e.from_display LIKE ?{at} ESCAPE '\\' \
                 OR e.from_address LIKE ?{at} ESCAPE '\\' OR e.body_text LIKE ?{at} ESCAPE '\\')"
            ));
        }
        if let Some(from) = search.from {
            values.push(like_pattern(from).into());
            let at = values.len();
            sql.push_str(&format!(
                " AND (e.from_display LIKE ?{at} ESCAPE '\\' OR e.from_address LIKE ?{at} ESCAPE '\\')"
            ));
        }
        if let Some(since) = search.since {
            values.push(since.0.into());
            sql.push_str(&format!(
                " AND COALESCE(e.sent_at, e.received_at) >= ?{}",
                values.len()
            ));
        }
        if let Some(before) = search.before {
            values.push(before.0.into());
            sql.push_str(&format!(
                " AND COALESCE(e.sent_at, e.received_at) < ?{}",
                values.len()
            ));
        }
        sql.push_str(&format!(
            " ORDER BY COALESCE(e.sent_at, e.received_at) DESC, e.received_at DESC, \
             e.imap_uid DESC LIMIT {most}"
        ));
        self.db.with(|connection| {
            let mut statement = connection.prepare(&sql)?;
            statement
                .query_map(rusqlite::params_from_iter(values), |row| {
                    Ok(KeptMatch {
                        email_id: row.get(0)?,
                        from_display: row.get(1)?,
                        from_address: row.get(2)?,
                        subject: row.get(3)?,
                        sent_at: row.get(4)?,
                        attachment_count: row.get(5)?,
                        mailbox_id: row.get(6)?,
                        generation: row.get(7)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()
        })
    }

    /// Note that a conversation entry holds the text of an email. Runs on the
    /// connection (a transaction) that saves the entry.
    pub fn mark_entry(
        connection: &rusqlite::Connection,
        conversation_id: &str,
        entry_number: i64,
        email_id: Option<&str>,
        read_at: Timestamp,
    ) -> rusqlite::Result<()> {
        connection.execute(
            "INSERT OR IGNORE INTO email_reads_in_conversations \
             (conversation_id, entry_number, email_id, read_at) VALUES (?1, ?2, ?3, ?4)",
            params![conversation_id, entry_number, email_id, read_at.0],
        )?;
        Ok(())
    }

    /// Whether any of these entries of a conversation holds the text of an email.
    pub fn any_entry_marked(
        &self,
        conversation_id: &str,
        entry_numbers: &[i64],
    ) -> Result<bool, PortError> {
        self.db.with(|connection| {
            let mut statement = connection.prepare(
                "SELECT 1 FROM email_reads_in_conversations \
                 WHERE conversation_id = ?1 AND entry_number = ?2",
            )?;
            for number in entry_numbers {
                if statement.exists(params![conversation_id, number])? {
                    return Ok(true);
                }
            }
            Ok(false)
        })
    }

    /// Delete the emails older than their mailbox keeps them. Returns the
    /// notification ids of the emails removed.
    pub fn remove_expired(&self, now: Timestamp) -> Result<Vec<String>, PortError> {
        self.db.with(|connection| {
            let transaction = connection.transaction()?;
            let expired = "received_at < ?1 - 86400000 * \
                 (SELECT kept_for_days FROM email_mailboxes \
                  WHERE email_mailboxes.mailbox_id = emails.mailbox_id)";
            let notifications = notifications_of_emails(&transaction, expired, now.0)?;
            transaction.execute(&format!("DELETE FROM emails WHERE {expired}"), [now.0])?;
            transaction.commit()?;
            Ok(notifications)
        })
    }

    /// Replace a mailbox by another account or owner, in one transaction: the
    /// new settings, the next generation, no emails and no place in the inbox.
    /// A watch that read the old generation can store nothing after this. Only
    /// a mailbox that still has `generation`, the one the edit read, is
    /// replaced: returns nothing when it does not, and nothing was changed.
    /// Otherwise returns the notification ids of the emails removed.
    pub fn replace_mailbox(
        &self,
        mailbox: &MailboxSettings,
        generation: i64,
    ) -> Result<Option<Vec<String>>, PortError> {
        self.db.with(|connection| {
            let transaction = connection.transaction()?;
            let current: bool = transaction.query_row(
                "SELECT EXISTS (SELECT 1 FROM email_mailboxes \
                 WHERE mailbox_id = ?1 AND generation = ?2)",
                params![mailbox.mailbox_id, generation],
                |row| row.get(0),
            )?;
            if !current {
                return Ok(None);
            }
            let notifications =
                notifications_of_emails(&transaction, "mailbox_id = ?1", &mailbox.mailbox_id)?;
            transaction.execute(
                "DELETE FROM emails WHERE mailbox_id = ?1",
                [&mailbox.mailbox_id],
            )?;
            transaction.execute(
                "DELETE FROM email_text_fetch_failures WHERE mailbox_id = ?1",
                [&mailbox.mailbox_id],
            )?;
            transaction.execute(
                "UPDATE email_mailboxes SET owner_person_id = ?2, email_address = ?3, \
                 imap_host = ?4, imap_port = ?5, imap_security = ?6, smtp_host = ?7, \
                 smtp_port = ?8, smtp_security = ?9, login_name = ?10, \
                 notification_level = ?11, kept_for_days = ?12, generation = generation + 1, \
                 last_seen_uid = NULL, uid_validity = NULL \
                 WHERE mailbox_id = ?1",
                params![
                    mailbox.mailbox_id,
                    owner_person(&mailbox.owner),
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
                ],
            )?;
            transaction.commit()?;
            Ok(Some(notifications))
        })
    }

    /// Remove a mailbox and, with it, its emails. Returns the notification ids
    /// of the emails removed, or nothing when there was no such mailbox.
    pub fn remove_mailbox(&self, mailbox_id: &str) -> Result<Option<Vec<String>>, PortError> {
        self.db.with(|connection| {
            let transaction = connection.transaction()?;
            let notifications =
                notifications_of_emails(&transaction, "mailbox_id = ?1", mailbox_id)?;
            let removed = transaction.execute(
                "DELETE FROM email_mailboxes WHERE mailbox_id = ?1",
                [mailbox_id],
            )?;
            transaction.commit()?;
            Ok((removed > 0).then_some(notifications))
        })
    }
}

/// Keep an email, when its mailbox still has `generation`. One statement: the
/// generation is checked and the email stored under the same lock of the
/// database. An email with the same number is kept once, under its first id:
/// when the one kept has no notification (a search found it) and this one has
/// (the watch noticed it), it gets this notification; when the one kept lacks
/// its text and this one has it, it gets the text. Returns whether a row changed.
fn insert_email_on(
    connection: &rusqlite::Connection,
    email: &NewEmail,
    generation: i64,
) -> rusqlite::Result<bool> {
    let changed = connection.execute(
        "INSERT INTO emails (email_id, mailbox_id, imap_uid, uid_validity, \
         message_id_header, from_address, from_display, reply_address, to_addresses, \
         subject, sent_at, body_text, attachment_count, received_at, notification_id, \
         body_text_complete) \
         SELECT ?1, ?2, ?3, ?12, ?4, ?5, ?13, ?14, ?6, ?7, ?8, ?9, ?10, ?11, ?16, ?17 \
         WHERE EXISTS (SELECT 1 FROM email_mailboxes \
                       WHERE mailbox_id = ?2 AND generation = ?15) \
         ON CONFLICT (mailbox_id, uid_validity, imap_uid) DO UPDATE SET \
         notification_id = COALESCE(emails.notification_id, excluded.notification_id), \
         body_text = CASE WHEN emails.body_text_complete = 0 \
             AND excluded.body_text_complete = 1 \
             THEN excluded.body_text ELSE emails.body_text END, \
         body_text_complete = MAX(emails.body_text_complete, excluded.body_text_complete) \
         WHERE (emails.notification_id IS NULL AND excluded.notification_id IS NOT NULL) \
         OR (emails.body_text_complete = 0 AND excluded.body_text_complete = 1)",
        params![
            email.email_id,
            email.mailbox_id,
            email.imap_uid,
            email.message_id_header,
            email.from_address,
            email.to_addresses,
            email.subject,
            email.sent_at.map(|at| at.0),
            email.body_text,
            email.attachment_count,
            email.received_at.0,
            email.uid_validity,
            email.from_display,
            email.reply_address,
            generation,
            email.notification_id,
            email.body_text_complete,
        ],
    )?;
    Ok(changed > 0)
}

/// The notification ids of the emails about to be deleted, noted as still to
/// be removed in the same transaction. `which_emails` is a condition on
/// `emails` with one parameter, `?1`. An email a search found has none.
fn notifications_of_emails(
    connection: &rusqlite::Connection,
    which_emails: &str,
    parameter: impl rusqlite::ToSql,
) -> rusqlite::Result<Vec<String>> {
    let mut statement = connection.prepare(&format!(
        "SELECT notification_id FROM emails \
         WHERE ({which_emails}) AND notification_id IS NOT NULL"
    ))?;
    let ids: Vec<String> = statement
        .query_map([parameter], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut pending = connection.prepare(
        "INSERT OR IGNORE INTO email_notification_removals (notification_id) VALUES (?1)",
    )?;
    for id in &ids {
        pending.execute([id])?;
    }
    Ok(ids)
}

fn read_stored_mailbox(row: &Row<'_>) -> rusqlite::Result<StoredMailbox> {
    Ok(StoredMailbox {
        settings: read_mailbox(row)?,
        generation: row.get(12)?,
        cursor: Cursor {
            last_seen_uid: row.get(13)?,
            uid_validity: row.get(14)?,
        },
    })
}

fn read_mailbox(row: &Row<'_>) -> rusqlite::Result<MailboxSettings> {
    Ok(MailboxSettings {
        mailbox_id: row.get(0)?,
        owner: match row.get::<_, Option<String>>(1)? {
            Some(person_id) => MailboxOwner::Person {
                person_id: PersonId(person_id),
            },
            None => MailboxOwner::Household,
        },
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

/// The column value of an owner: null for the household.
fn owner_person(owner: &MailboxOwner) -> Option<&str> {
    match owner {
        MailboxOwner::Person { person_id } => Some(&person_id.0),
        MailboxOwner::Household => None,
    }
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
    }
}

fn parse_imap_security(name: &str) -> Option<ImapSecurity> {
    match name {
        "tls" => Some(ImapSecurity::Tls),
        _ => None,
    }
}

fn smtp_security_name(security: SmtpSecurity) -> &'static str {
    match security {
        SmtpSecurity::Tls => "tls",
        SmtpSecurity::Starttls => "starttls",
    }
}

fn parse_smtp_security(name: &str) -> Option<SmtpSecurity> {
    match name {
        "tls" => Some(SmtpSecurity::Tls),
        "starttls" => Some(SmtpSecurity::Starttls),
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
