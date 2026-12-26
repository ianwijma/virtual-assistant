//! Reporting a wrong match: the log, and the notice to the admins.

use std::sync::{Arc, Mutex};

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_protocol::audio::AudioFrame;
use heem_protocol::ids::{AssistantId, DeviceId, PersonId, Timestamp};
use rusqlite::{Connection, params};

use super::store::{decode_frames, encode_frames};
use crate::db::Database;
use crate::notifications::NotificationService;

/// How long a kept snippet of the matched utterance stays, in milliseconds (30 days).
pub const SNIPPET_KEEP_MILLISECONDS: i64 = 30 * 24 * 60 * 60 * 1000;

/// How the wrong match was reported.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportedBy {
    /// By a touch on the device.
    Touch,
    /// By speaking.
    Spoken,
}

/// A report that the device took someone for the wrong person.
#[derive(Clone, Debug, PartialEq)]
pub struct WrongMatchReport {
    /// When it was reported.
    pub at: Timestamp,
    /// The device that heard it.
    pub device: DeviceId,
    /// The assistant that was summoned.
    pub assistant: AssistantId,
    /// The person the device wrongly matched.
    pub matched_person: PersonId,
    /// How it was reported.
    pub report_method: ReportedBy,
    /// The whole utterance that was matched, wake word and request, when there is some.
    pub matched_utterance: Option<Vec<AudioFrame>>,
}

/// The id of one logged report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WrongMatchReportId(pub i64);

/// One line of the log. It holds the snippet kept with the notice, until the
/// notice is removed or the snippet expires.
#[derive(Clone, Debug, PartialEq)]
pub struct WrongMatchLogEntry {
    /// When it was reported.
    pub at: Timestamp,
    /// The device that heard it.
    pub device: DeviceId,
    /// The assistant that was summoned.
    pub assistant: AssistantId,
    /// The person the device wrongly matched.
    pub matched_person: PersonId,
    /// How it was reported.
    pub report_method: ReportedBy,
    /// Whether a snippet went with the notice.
    pub snippet_sent: bool,
    /// The whole utterance that was matched, wake word and request, kept with the
    /// notice. Both this and `snippet_kept_until` are set, or neither.
    pub matched_utterance: Option<Vec<AudioFrame>>,
    /// Until when the snippet is kept.
    pub snippet_kept_until: Option<Timestamp>,
}

/// The notice for the admins.
#[derive(Clone, Debug, PartialEq)]
pub struct WrongMatchNotice {
    /// The logged report this notice is about.
    pub report: WrongMatchReportId,
    /// When it was reported.
    pub at: Timestamp,
    /// The device that heard it.
    pub device: DeviceId,
    /// The assistant that was summoned.
    pub assistant: AssistantId,
    /// The person the device wrongly matched.
    pub matched_person: PersonId,
}

/// The log of wrong matches. It sits with the summoning decisions.
pub trait WrongMatchLog: Send + Sync {
    /// Record one report, with its snippet when one is kept.
    fn record(&self, entry: WrongMatchLogEntry) -> Result<WrongMatchReportId, PortError>;
    /// Every report, oldest first, with the snippets still kept.
    fn reports(&self) -> Result<Vec<(WrongMatchReportId, WrongMatchLogEntry)>, PortError>;
}

/// A [`WrongMatchLog`] in the server's database.
/// A snippet is never read past its `kept_until` on the server's clock: every
/// read and every new report first removes the expired ones.
pub struct DatabaseWrongMatchLog {
    db: Database,
    clock: Arc<dyn Clock>,
}

impl DatabaseWrongMatchLog {
    /// A log over the database, with the server's clock.
    pub fn new(db: Database, clock: Arc<dyn Clock>) -> Self {
        Self { db, clock }
    }
}

/// Whether this device reported a wrong match of this person at `since` or later.
pub fn wrong_match_reported_since(
    database: &Database,
    device: &DeviceId,
    person: &PersonId,
    since: Timestamp,
) -> Result<bool, PortError> {
    database.with(|connection| {
        connection.query_row(
            "SELECT EXISTS (SELECT 1 FROM wrong_match_reports
                            WHERE device_id = ?1 AND matched_person_id = ?2
                              AND reported_at >= ?3)",
            params![device.0, person.0, since.0],
            |row| row.get(0),
        )
    })
}

/// Remove a report's snippet, when its notice is removed. It takes a
/// connection, so it can share the transaction that removes the notice.
pub(crate) fn delete_snippet(
    conn: &Connection,
    report: WrongMatchReportId,
) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM wrong_match_snippets WHERE report_id = ?1",
        params![report.0],
    )?;
    Ok(())
}

fn delete_expired(conn: &Connection, now: Timestamp) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM wrong_match_snippets WHERE kept_until <= ?1",
        params![now.0],
    )?;
    Ok(())
}

impl WrongMatchLog for DatabaseWrongMatchLog {
    fn record(&self, entry: WrongMatchLogEntry) -> Result<WrongMatchReportId, PortError> {
        let snippet = entry
            .matched_utterance
            .as_deref()
            .zip(entry.snippet_kept_until)
            .map(|(frames, kept_until)| (encode_frames(frames), kept_until));
        let now = self.clock.now();
        self.db.with(|conn| {
            let tx = conn.transaction()?;
            delete_expired(&tx, now)?;
            tx.execute(
                "INSERT INTO wrong_match_reports
                    (reported_at, device_id, assistant_id, matched_person_id, report_method, snippet_sent)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    entry.at.0,
                    entry.device.0,
                    entry.assistant.0,
                    entry.matched_person.0,
                    match entry.report_method {
                        ReportedBy::Touch => "touch",
                        ReportedBy::Spoken => "spoken",
                    },
                    entry.snippet_sent
                ],
            )?;
            let report_id = tx.last_insert_rowid();
            if let Some((frames, kept_until)) = &snippet {
                tx.execute(
                    "INSERT INTO wrong_match_snippets (report_id, snippet_frames, kept_until)
                     VALUES (?1, ?2, ?3)",
                    params![report_id, frames, kept_until.0],
                )?;
            }
            tx.commit()?;
            Ok(WrongMatchReportId(report_id))
        })
    }

    fn reports(&self) -> Result<Vec<(WrongMatchReportId, WrongMatchLogEntry)>, PortError> {
        type Row = (
            i64,
            i64,
            String,
            String,
            String,
            String,
            bool,
            Option<Vec<u8>>,
            Option<i64>,
        );
        let now = self.clock.now();
        let rows: Vec<Row> = self.db.with(|conn| {
            delete_expired(conn, now)?;
            let mut statement = conn.prepare(
                "SELECT r.report_id, r.reported_at, r.device_id, r.assistant_id,
                        r.matched_person_id, r.report_method, r.snippet_sent,
                        s.snippet_frames, s.kept_until
                 FROM wrong_match_reports r
                 LEFT JOIN wrong_match_snippets s
                     ON s.report_id = r.report_id AND s.kept_until > ?1
                 ORDER BY r.report_id",
            )?;
            statement
                .query_map(params![now.0], |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                        row.get(6)?,
                        row.get(7)?,
                        row.get(8)?,
                    ))
                })?
                .collect()
        })?;
        rows.into_iter()
            .map(
                |(
                    report_id,
                    at,
                    device,
                    assistant,
                    person,
                    method,
                    snippet_sent,
                    frames,
                    kept_until,
                )| {
                    let matched_utterance =
                        frames.map(|bytes| decode_frames(&bytes)).transpose()?;
                    Ok((
                        WrongMatchReportId(report_id),
                        WrongMatchLogEntry {
                            at: Timestamp(at),
                            device: DeviceId(device),
                            assistant: AssistantId(assistant),
                            matched_person: PersonId(person),
                            report_method: if method == "spoken" {
                                ReportedBy::Spoken
                            } else {
                                ReportedBy::Touch
                            },
                            snippet_sent,
                            matched_utterance,
                            snippet_kept_until: kept_until.map(Timestamp),
                        },
                    ))
                },
            )
            .collect()
    }
}

/// Sends notices to the admins, and to no one else.
pub trait AdminNotices: Send + Sync {
    /// Send one wrong match notice to the admins.
    fn send_wrong_match(&self, notice: WrongMatchNotice);
}

/// The notice holds only the key of the report: nothing else of it is passed on.
impl AdminNotices for NotificationService {
    fn send_wrong_match(&self, notice: WrongMatchNotice) {
        self.post_voice_match_report(notice.report.0);
    }
}

/// An [`AdminNotices`] that keeps what it was given, for tests.
#[derive(Default)]
pub struct RecordingAdminNotices {
    sent: Mutex<Vec<WrongMatchNotice>>,
}

impl RecordingAdminNotices {
    /// A fake that has sent nothing yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// The notices sent so far.
    pub fn sent(&self) -> Vec<WrongMatchNotice> {
        self.sent.lock().unwrap().clone()
    }
}

impl AdminNotices for RecordingAdminNotices {
    fn send_wrong_match(&self, notice: WrongMatchNotice) {
        self.sent.lock().unwrap().push(notice);
    }
}
