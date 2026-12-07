//! Reporting a wrong match: the log, and the notice to the admins.

use std::sync::Mutex;

use heem_protocol::audio::AudioFrame;
use heem_protocol::ids::{AssistantId, DeviceId, PersonId, Timestamp};

/// How long a kept wake word snippet stays, in milliseconds (30 days).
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
    /// The wake word audio, when there is some.
    pub wake_word_snippet: Option<Vec<AudioFrame>>,
}

/// One line of the log. It holds no audio: a snippet is kept only with its
/// notice.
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
}

/// The notice for the admins.
#[derive(Clone, Debug, PartialEq)]
pub struct WrongMatchNotice {
    /// When it was reported.
    pub at: Timestamp,
    /// The device that heard it.
    pub device: DeviceId,
    /// The assistant that was summoned.
    pub assistant: AssistantId,
    /// The person the device wrongly matched.
    pub matched_person: PersonId,
    /// The wake word audio. Only when snippets are kept.
    pub wake_word_snippet: Option<Vec<AudioFrame>>,
    /// Until when the snippet is kept. Only when there is a snippet.
    pub snippet_kept_until: Option<Timestamp>,
}

/// The log of wrong matches. It sits with the summoning decisions.
pub trait WrongMatchLog: Send + Sync {
    /// Record one report.
    fn record(&self, entry: WrongMatchLogEntry);
}

/// A [`WrongMatchLog`] in memory.
#[derive(Default)]
pub struct MemoryWrongMatchLog {
    entries: Mutex<Vec<WrongMatchLogEntry>>,
}

impl MemoryWrongMatchLog {
    /// An empty log.
    pub fn new() -> Self {
        Self::default()
    }

    /// Every entry so far.
    pub fn entries(&self) -> Vec<WrongMatchLogEntry> {
        self.entries.lock().unwrap().clone()
    }
}

impl WrongMatchLog for MemoryWrongMatchLog {
    fn record(&self, entry: WrongMatchLogEntry) {
        self.entries.lock().unwrap().push(entry);
    }
}

/// Sends notices to the admins, and to no one else.
pub trait AdminNotices: Send + Sync {
    /// Send one wrong match notice to the admins.
    fn send_wrong_match(&self, notice: WrongMatchNotice);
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
