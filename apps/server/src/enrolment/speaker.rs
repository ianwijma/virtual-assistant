//! Who spoke the turn on a household device, and the report that it was the wrong person.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use heem_core::ports::clock::Clock;
use heem_core::settings::SettingOwner;
use heem_protocol::audio::AudioFrame;
use heem_protocol::ids::{AssistantId, DeviceId, PersonId};
use heem_protocol::speaker::SpeakerRecognised;

use super::{ReportedBy, WrongMatchReport, WrongMatchReporter};
use crate::db::Database;
use crate::identity::person_name_in;
use crate::settings::SqliteSettingStore;

/// The setting that says whether the snippets of reports are kept.
const KEEP_SNIPPETS_SETTING: &str = "keep_wrong_match_snippets";

/// The setting of a person's accent.
const ACCENT_SETTING: &str = "accent";

/// Who spoke the current turn of a device.
#[derive(Clone, Debug, PartialEq)]
pub struct TurnSpeaker {
    /// The assistant of the turn.
    pub assistant: AssistantId,
    /// The person who was recognised. `None` when the voice carries on as a guest.
    pub person: Option<PersonId>,
    /// The whole utterance that was matched, wake word and request. Kept with a report.
    pub wake_word_snippet: Vec<AudioFrame>,
}

/// Sent and forgotten: who spoke the current turn on each household device. Lost on
/// restart, like the conversation.
#[derive(Default)]
pub struct TurnSpeakers {
    speakers: Mutex<HashMap<DeviceId, TurnSpeaker>>,
}

impl TurnSpeakers {
    /// A table with no turns.
    pub fn new() -> Self {
        Self::default()
    }

    /// The speaker of the device's current turn. It replaces the turn before.
    pub fn set(&self, device: DeviceId, speaker: TurnSpeaker) {
        self.speakers.lock().unwrap().insert(device, speaker);
    }

    /// The person the device's current turn holds: `None` when the device has no turn,
    /// `Some(None)` when it carries on as a guest.
    pub fn person_of(&self, device: &DeviceId) -> Option<Option<PersonId>> {
        let speakers = self.speakers.lock().unwrap();
        Some(speakers.get(device)?.person.clone())
    }

    /// The device's current turn has no speaker to report, as when the voice was refused.
    pub fn forget(&self, device: &DeviceId) {
        self.speakers.lock().unwrap().remove(device);
    }

    /// What a report is about, when the current speaker is a person. After it the turn
    /// carries on as a guest, so a second touch files no second report.
    pub fn take_report_target(
        &self,
        device: &DeviceId,
    ) -> Option<(AssistantId, PersonId, Vec<AudioFrame>)> {
        let mut speakers = self.speakers.lock().unwrap();
        let turn = speakers.get_mut(device)?;
        let person = turn.person.take()?;
        Some((
            turn.assistant.clone(),
            person,
            std::mem::take(&mut turn.wake_word_snippet),
        ))
    }
}

/// The message that tells a device who was recognised: the person's photo and accent.
/// A value that cannot be read counts as not there.
pub fn speaker_message(
    person: &PersonId,
    database: &Database,
    settings: &SqliteSettingStore,
) -> SpeakerRecognised {
    let has_photo = database
        .with(|connection| {
            connection.query_row(
                "SELECT EXISTS (SELECT 1 FROM person_photos WHERE person_id = ?1)",
                [&person.0],
                |row| row.get(0),
            )
        })
        .unwrap_or_else(|error| {
            tracing::warn!(%error, "cannot read whether the person has a photo");
            false
        });
    let name = person_name_in(database, person).unwrap_or_else(|error| {
        tracing::warn!(%error, "cannot read the name of the person");
        None
    });
    let accent = settings
        .value(&SettingOwner::Person(person.clone()), ACCENT_SETTING)
        .unwrap_or_else(|error| {
            tracing::warn!(%error, "cannot read the accent of the person");
            None
        });
    SpeakerRecognised {
        person: person.clone(),
        name,
        has_photo,
        accent,
    }
}

/// Handles the report of a device that its speaker was taken for the wrong person.
pub struct SpeakerReports {
    turns: Arc<TurnSpeakers>,
    reporter: WrongMatchReporter,
    settings: SqliteSettingStore,
    clock: Arc<dyn Clock>,
}

impl SpeakerReports {
    /// Reports over the current turns, a reporter, the settings and the server's clock.
    pub fn new(
        turns: Arc<TurnSpeakers>,
        reporter: WrongMatchReporter,
        settings: SqliteSettingStore,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            turns,
            reporter,
            settings,
            clock,
        }
    }

    /// A touch on the chip of the device. Ignored when the current turn has no
    /// recognised person. The device is sent nothing back.
    pub fn on_wrong_match(&self, device: &DeviceId) {
        let Some((assistant, matched_person, snippet)) = self.turns.take_report_target(device)
        else {
            return;
        };
        // Kept unless the household switched it off.
        let keep_snippets = match self
            .settings
            .value(&SettingOwner::Household, KEEP_SNIPPETS_SETTING)
        {
            Ok(Some(value)) => value.as_bool().unwrap_or(true),
            Ok(None) => true,
            Err(error) => {
                tracing::warn!(%error, "cannot read the setting {KEEP_SNIPPETS_SETTING}");
                true
            }
        };
        let report = WrongMatchReport {
            at: self.clock.now(),
            device: device.clone(),
            assistant,
            matched_person,
            report_method: ReportedBy::Touch,
            wake_word_snippet: Some(snippet),
        };
        if let Err(error) = self.reporter.report_wrong_match(report, keep_snippets) {
            tracing::warn!(%error, "cannot log the wrong match report");
        }
    }
}

#[cfg(test)]
mod tests {
    use heem_core::fakes::FakeClock;
    use heem_protocol::ids::Timestamp;

    use super::*;
    use crate::enrolment::{DatabaseWrongMatchLog, RecordingAdminNotices, WrongMatchLog};

    struct Fixture {
        turns: Arc<TurnSpeakers>,
        reports: SpeakerReports,
        log: Arc<DatabaseWrongMatchLog>,
        notices: Arc<RecordingAdminNotices>,
    }

    fn fixture() -> Fixture {
        let clock = Arc::new(FakeClock::new(Timestamp(1_000)));
        let database = Database::open_in_memory().unwrap();
        let log = Arc::new(DatabaseWrongMatchLog::new(database.clone(), clock.clone()));
        let notices = Arc::new(RecordingAdminNotices::new());
        let turns = Arc::new(TurnSpeakers::new());
        let reports = SpeakerReports::new(
            turns.clone(),
            WrongMatchReporter::new(log.clone(), notices.clone(), clock.clone()),
            SqliteSettingStore::new(database),
            clock,
        );
        Fixture {
            turns,
            reports,
            log,
            notices,
        }
    }

    fn kitchen() -> DeviceId {
        DeviceId("kitchen".into())
    }

    fn turn(person: Option<&str>) -> TurnSpeaker {
        TurnSpeaker {
            assistant: AssistantId("heem".into()),
            person: person.map(|name| PersonId(name.into())),
            wake_word_snippet: vec![AudioFrame {
                samples: vec![7; 4],
            }],
        }
    }

    #[test]
    fn a_report_after_a_recognised_turn_is_logged_with_its_snippet_once() {
        let fixture = fixture();
        fixture.turns.set(kitchen(), turn(Some("ana")));
        fixture.reports.on_wrong_match(&kitchen());
        // A second touch on the same turn files nothing more.
        fixture.reports.on_wrong_match(&kitchen());
        let entries = fixture.log.reports().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].1.matched_person, PersonId("ana".into()));
        assert_eq!(entries[0].1.report_method, ReportedBy::Touch);
        assert_eq!(
            entries[0].1.wake_word_snippet,
            Some(vec![AudioFrame {
                samples: vec![7; 4]
            }])
        );
        assert_eq!(fixture.notices.sent().len(), 1);
    }

    #[test]
    fn a_report_after_a_guest_turn_logs_nothing() {
        let fixture = fixture();
        fixture.turns.set(kitchen(), turn(None));
        fixture.reports.on_wrong_match(&kitchen());
        fixture.reports.on_wrong_match(&DeviceId("hall".into()));
        assert!(fixture.log.reports().unwrap().is_empty());
        assert!(fixture.notices.sent().is_empty());
    }
}
