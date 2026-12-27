//! Who spoke the turn on a household device, and the report that it was the wrong person.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use heem_core::ports::clock::Clock;
use heem_core::settings::{KEEP_WRONG_MATCH_SNIPPETS, SettingOwner};
use heem_protocol::audio::AudioFrame;
use heem_protocol::ids::{AssistantId, DeviceId, PersonId};
use heem_protocol::speaker::{SpeakerChipId, SpeakerRecognised};

use super::{ReportedBy, WrongMatchReport, WrongMatchReporter};
use crate::connection::ConnectionId;
use crate::db::Database;
use crate::identity::person_name_in;
use crate::settings::SqliteSettingStore;
use crate::summoning::Summoner;

/// The setting of a person's accent.
const ACCENT_SETTING: &str = "accent";

/// The recognised speaker of a device's conversation: one chip, made for one accepted
/// match. Only recognised persons are reportable.
#[derive(Clone, Debug, PartialEq)]
pub struct TurnSpeaker {
    /// The chip the device was sent for this match.
    pub chip: SpeakerChipId,
    /// The connection the chip was sent over.
    pub connection: ConnectionId,
    /// The number of the device's conversation when the chip was published.
    pub conversation_serial: u64,
    /// The assistant of the turn.
    pub assistant: AssistantId,
    /// The person who was recognised.
    pub person: PersonId,
    /// The whole utterance that was matched, wake word and request. Kept with a report.
    pub matched_utterance: Vec<AudioFrame>,
}

/// Sent and forgotten: the chip each household device shows. Lost on restart, like the
/// conversation. Lock order: the summoner first, then this table.
#[derive(Default)]
pub struct TurnSpeakers {
    speakers: Mutex<HashMap<DeviceId, TurnSpeaker>>,
    next_chip: AtomicU64,
}

impl TurnSpeakers {
    /// A table with no turns.
    pub fn new() -> Self {
        Self::default()
    }

    /// A chip id no other chip of this server run has. The first is 1.
    pub fn next_chip(&self) -> SpeakerChipId {
        SpeakerChipId(self.next_chip.fetch_add(1, Ordering::SeqCst) + 1)
    }

    /// The chip the device shows now. It replaces the chip before.
    pub fn publish(&self, device: DeviceId, speaker: TurnSpeaker) {
        self.speakers.lock().unwrap().insert(device, speaker);
    }

    /// The device shows no reportable chip, as when the voice was refused or the session
    /// closed. Only the connection that published the chip removes it.
    pub fn forget(&self, device: &DeviceId, connection: ConnectionId) {
        let mut speakers = self.speakers.lock().unwrap();
        if speakers
            .get(device)
            .is_some_and(|speaker| speaker.connection == connection)
        {
            speakers.remove(device);
        }
    }

    /// The person on the chip the device shows, when this connection owns it and it was
    /// sent in this conversation.
    pub fn person(
        &self,
        device: &DeviceId,
        connection: ConnectionId,
        conversation_serial: u64,
    ) -> Option<PersonId> {
        let speakers = self.speakers.lock().unwrap();
        speakers
            .get(device)
            .filter(|speaker| {
                speaker.connection == connection
                    && speaker.conversation_serial == conversation_serial
            })
            .map(|speaker| speaker.person.clone())
    }

    /// What a report is about. Only a report that names the device's chip, from the
    /// connection that owns it, in the same conversation, gets it. The chip is gone after
    /// it, so a second touch files no second report.
    pub fn take(
        &self,
        device: &DeviceId,
        connection: ConnectionId,
        chip: SpeakerChipId,
        conversation_serial: u64,
    ) -> Option<TurnSpeaker> {
        let mut speakers = self.speakers.lock().unwrap();
        let speaker = speakers.get(device)?;
        if speaker.chip != chip
            || speaker.connection != connection
            || speaker.conversation_serial != conversation_serial
        {
            return None;
        }
        speakers.remove(device)
    }
}

/// The message that tells a device who was recognised: the person's photo and accent.
/// A value that cannot be read counts as not there.
pub fn speaker_message(
    chip: SpeakerChipId,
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
        chip,
        person: person.clone(),
        name,
        has_photo,
        accent,
    }
}

/// Handles the report of a device that its speaker was taken for the wrong person.
pub struct SpeakerReports {
    turns: Arc<TurnSpeakers>,
    /// Says whether the device's conversation is still the one the chip was sent in.
    summoner: Arc<Mutex<Summoner>>,
    reporter: WrongMatchReporter,
    settings: SqliteSettingStore,
    clock: Arc<dyn Clock>,
}

impl SpeakerReports {
    /// Reports over the current turns, the summoner, a reporter, the settings and the
    /// server's clock.
    pub fn new(
        turns: Arc<TurnSpeakers>,
        summoner: Arc<Mutex<Summoner>>,
        reporter: WrongMatchReporter,
        settings: SqliteSettingStore,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            turns,
            summoner,
            reporter,
            settings,
            clock,
        }
    }

    /// A touch on a chip of the device. Ignored unless the chip is the one the device
    /// shows, sent over this connection, in the conversation that is still open. True
    /// when the report is accepted: the rest of the conversation is a guest's from here
    /// on, also when the report itself cannot be kept. The caller then stops what still
    /// runs for the person and tells the device.
    pub fn on_wrong_match(
        &self,
        device: &DeviceId,
        connection: ConnectionId,
        chip: SpeakerChipId,
    ) -> bool {
        // The conversation is checked, the chip taken and the person forgotten under one
        // summoner lock, so a conversation that closes cannot be reported after it, and no
        // turn starts with the person's permissions in between.
        let taken = {
            let mut summoner = self.summoner.lock().unwrap();
            let Some(serial) = summoner.open_conversation_serial(device) else {
                return false;
            };
            let taken = self.turns.take(device, connection, chip, serial);
            if taken.is_some() {
                summoner.on_wrong_match(device);
            }
            taken
        };
        let Some(TurnSpeaker {
            assistant,
            person: matched_person,
            matched_utterance: snippet,
            ..
        }) = taken
        else {
            return false;
        };
        // Kept unless the household switched it off: the catalogue has the default. When
        // that cannot be read, no sound is kept.
        let keep_snippets = match self
            .settings
            .value_or_default(&SettingOwner::Household, KEEP_WRONG_MATCH_SNIPPETS)
        {
            Ok(value) => value == Some(true.into()),
            Err(error) => {
                tracing::warn!(%error, "cannot read the setting {KEEP_WRONG_MATCH_SNIPPETS}");
                false
            }
        };
        let report = WrongMatchReport {
            at: self.clock.now(),
            device: device.clone(),
            assistant,
            matched_person,
            report_method: ReportedBy::Touch,
            matched_utterance: Some(snippet),
        };
        if let Err(error) = self.reporter.report_wrong_match(report, keep_snippets) {
            tracing::warn!(%error, "cannot log the wrong match report");
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use heem_core::fakes::FakeClock;
    use heem_protocol::ids::Timestamp;

    use super::*;
    use crate::enrolment::{DatabaseWrongMatchLog, RecordingAdminNotices, WrongMatchLog};
    use crate::summoning::{HeardBest, Speaker, SqliteSummoningLog, SummoningSettings};

    const CONNECTION: ConnectionId = 7;

    struct Fixture {
        turns: Arc<TurnSpeakers>,
        summoner: Arc<Mutex<Summoner>>,
        reports: SpeakerReports,
        log: Arc<DatabaseWrongMatchLog>,
        notices: Arc<RecordingAdminNotices>,
        database: Database,
    }

    /// A fixture whose device has an open conversation.
    fn fixture() -> Fixture {
        let clock = Arc::new(FakeClock::new(Timestamp(1_000)));
        let database = Database::open_in_memory().unwrap();
        let log = Arc::new(DatabaseWrongMatchLog::new(database.clone(), clock.clone()));
        let notices = Arc::new(RecordingAdminNotices::new());
        let turns = Arc::new(TurnSpeakers::new());
        let summoner = Arc::new(Mutex::new(Summoner::new(
            SummoningSettings::default(),
            clock.clone(),
            Arc::new(SqliteSummoningLog::new(database.clone())),
            Box::new(HeardBest),
        )));
        summoner
            .lock()
            .unwrap()
            .on_typed(&kitchen(), AssistantId("heem".into()), Speaker::Guest);
        let reports = SpeakerReports::new(
            turns.clone(),
            summoner.clone(),
            WrongMatchReporter::new(log.clone(), notices.clone(), clock.clone()),
            SqliteSettingStore::new(database.clone()),
            clock,
        );
        Fixture {
            turns,
            summoner,
            reports,
            log,
            notices,
            database,
        }
    }

    fn kitchen() -> DeviceId {
        DeviceId("kitchen".into())
    }

    /// The chip a recognised turn shows, published for the open conversation.
    fn publish(fixture: &Fixture) -> SpeakerChipId {
        let chip = fixture.turns.next_chip();
        let serial = fixture
            .summoner
            .lock()
            .unwrap()
            .open_conversation_serial(&kitchen())
            .unwrap();
        fixture.turns.publish(
            kitchen(),
            TurnSpeaker {
                chip,
                connection: CONNECTION,
                conversation_serial: serial,
                assistant: AssistantId("heem".into()),
                person: PersonId("ana".into()),
                matched_utterance: vec![AudioFrame {
                    samples: vec![7; 4],
                }],
            },
        );
        chip
    }

    #[test]
    fn a_report_with_the_wrong_chip_or_connection_files_nothing_and_keeps_the_chip() {
        let fixture = fixture();
        let chip = publish(&fixture);
        let stale = SpeakerChipId(chip.0 + 1);
        assert!(
            !fixture
                .reports
                .on_wrong_match(&kitchen(), CONNECTION, stale)
        );
        assert!(
            !fixture
                .reports
                .on_wrong_match(&kitchen(), CONNECTION + 1, chip)
        );
        assert!(fixture.log.reports().unwrap().is_empty());
        let shown = || fixture.turns.person(&kitchen(), CONNECTION, 1);
        assert_eq!(shown(), Some(PersonId("ana".into())));
        // The chip is still reportable by its owner, once.
        assert!(fixture.reports.on_wrong_match(&kitchen(), CONNECTION, chip));
        assert!(!fixture.reports.on_wrong_match(&kitchen(), CONNECTION, chip));
        assert_eq!(fixture.log.reports().unwrap().len(), 1);
        assert_eq!(shown(), None);
    }

    #[test]
    fn a_report_after_the_conversation_closed_files_nothing() {
        let fixture = fixture();
        let chip = publish(&fixture);
        fixture.summoner.lock().unwrap().on_call_ended(&kitchen());
        fixture.reports.on_wrong_match(&kitchen(), CONNECTION, chip);
        assert!(fixture.log.reports().unwrap().is_empty());
    }

    #[test]
    fn a_report_from_an_earlier_conversation_files_nothing() {
        let fixture = fixture();
        let chip = publish(&fixture);
        {
            // The first conversation ends and a second one opens on the device.
            let mut summoner = fixture.summoner.lock().unwrap();
            summoner.on_call_ended(&kitchen());
            summoner.on_connection_closed(&kitchen());
            summoner.on_typed(&kitchen(), AssistantId("heem".into()), Speaker::Guest);
            assert!(summoner.open_conversation_serial(&kitchen()).is_some());
        }
        fixture.reports.on_wrong_match(&kitchen(), CONNECTION, chip);
        assert!(fixture.log.reports().unwrap().is_empty());
    }

    #[test]
    fn a_report_of_the_right_chip_is_logged_with_its_snippet_once() {
        let fixture = fixture();
        let chip = publish(&fixture);
        fixture.reports.on_wrong_match(&kitchen(), CONNECTION, chip);
        // A second identical touch files nothing more.
        fixture.reports.on_wrong_match(&kitchen(), CONNECTION, chip);
        let entries = fixture.log.reports().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].1.matched_person, PersonId("ana".into()));
        assert_eq!(entries[0].1.report_method, ReportedBy::Touch);
        assert_eq!(
            entries[0].1.matched_utterance,
            Some(vec![AudioFrame {
                samples: vec![7; 4]
            }])
        );
        assert_eq!(fixture.notices.sent().len(), 1);
    }

    #[test]
    fn no_sound_is_kept_when_the_setting_cannot_be_read() {
        let fixture = fixture();
        let chip = publish(&fixture);
        fixture
            .database
            .with(|connection| {
                connection.execute_batch("ALTER TABLE household_settings RENAME TO unreadable")
            })
            .unwrap();
        fixture.reports.on_wrong_match(&kitchen(), CONNECTION, chip);
        let entries = fixture.log.reports().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].1.matched_utterance, None);
    }

    #[test]
    fn a_forget_by_another_connection_keeps_the_chip() {
        let fixture = fixture();
        let chip = publish(&fixture);
        fixture.turns.forget(&kitchen(), CONNECTION + 1);
        fixture.reports.on_wrong_match(&kitchen(), CONNECTION, chip);
        assert_eq!(fixture.log.reports().unwrap().len(), 1);
        assert_eq!(fixture.notices.sent().len(), 1);
    }
}
