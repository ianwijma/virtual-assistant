//! Where a person's voice recordings and voiceprint are kept: the server's
//! database, in the tables of the `10-voices` and `51-recorded-voices` migrations.

use heem_core::ports::PortError;
use heem_core::ports::speaker_match::Voiceprint;
use heem_protocol::audio::AudioFrame;
use heem_protocol::ids::{PersonId, Timestamp};
use rusqlite::{OptionalExtension, params};

use super::queue::EnrolmentQueue;
use crate::db::Database;

/// What a recording is of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordingKind {
    /// The person saying one wake word. Holds the wake word as typed.
    WakeWord(String),
    /// The person reading one enrolment sentence. Holds the sentence index.
    Sentence(u32),
}

/// One recording made while enrolling.
#[derive(Clone, Debug, PartialEq)]
pub struct EnrolmentRecording {
    /// What was said.
    pub kind: RecordingKind,
    /// The audio.
    pub audio: Vec<AudioFrame>,
}

/// What is kept of a person's voice, without the audio.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordedVoice {
    /// What each kept recording is of, in the order they are kept.
    pub kinds: Vec<RecordingKind>,
    /// Since when the voice is recorded. `None` when it is not.
    pub recorded_since: Option<Timestamp>,
}

/// Storage for voice recordings and voiceprints.
pub trait VoiceStore: Send + Sync {
    /// Start an enrolment attempt for a person, in the order the submit was
    /// received, before the voiceprint is made. Numbers only grow and are never
    /// reused, also after the row is gone. The attempt has a row until
    /// [`Self::finish_enrolment`]. A delete removes the rows of the person, which
    /// makes every attempt before it stale; a refused or a saved attempt leaves
    /// the others alone.
    fn begin_enrolment(&self, person: &PersonId) -> Result<u64, PortError>;
    /// The attempt is over, whatever the outcome: remove its row. May run late,
    /// after later attempts have begun or a delete has removed the row.
    fn finish_enrolment(&self, person: &PersonId, attempt: u64) -> Result<(), PortError>;
    /// The line of this store's enrolment submits, shared by every user of the store.
    fn enrolment_queue(&self) -> &EnrolmentQueue;
    /// Keep the recordings and the voiceprint of a person together, replacing
    /// any earlier ones, in one step, but only while `attempt` is not stale
    /// (its row is still there) and the kept recordings are still the ones
    /// the new ones were merged with (`based_on` is their enrolment version, or
    /// `None` when none were kept). Returns whether they were kept. `recorded_at`
    /// becomes the time the voice is recorded since when `restarts_date`, or
    /// when none is kept yet; otherwise the kept date stays.
    #[allow(clippy::too_many_arguments)]
    fn save_enrolment(
        &self,
        person: &PersonId,
        attempt: u64,
        based_on: Option<u64>,
        recordings: Vec<EnrolmentRecording>,
        voiceprint: Voiceprint,
        recorded_at: Timestamp,
        restarts_date: bool,
    ) -> Result<bool, PortError>;
    /// The kept recordings of a person. Empty when there are none.
    fn recordings(&self, person: &PersonId) -> Result<Vec<EnrolmentRecording>, PortError>;
    /// What is kept of a person's voice, without reading the audio, read in one
    /// step so the kinds and the date agree.
    fn recorded_voice(&self, person: &PersonId) -> Result<RecordedVoice, PortError>;
    /// The kept recordings of a person with their enrolment version. The
    /// version changes on every `save_enrolment`. `None` when there are none.
    fn recordings_with_version(
        &self,
        person: &PersonId,
    ) -> Result<Option<(u64, Vec<EnrolmentRecording>)>, PortError>;
    /// Keep the voiceprint only if the person's enrolment still has this
    /// version. Returns whether it was kept.
    fn save_voiceprint_if_enrolment(
        &self,
        version: u64,
        voiceprint: Voiceprint,
    ) -> Result<bool, PortError>;
    /// The voiceprint of a person, if there is one. None for a person who was removed,
    /// as in [`Self::voiceprints`].
    fn voiceprint(&self, person: &PersonId) -> Result<Option<Voiceprint>, PortError>;
    /// Every voiceprint of a person who has not been removed. The prints of a removed
    /// person are kept for a restore.
    fn voiceprints(&self) -> Result<Vec<Voiceprint>, PortError>;
    /// Every person who has kept recordings.
    fn people_with_recordings(&self) -> Result<Vec<PersonId>, PortError>;
    /// Remove the recordings and the voiceprint of a person.
    fn delete_person(&self, person: &PersonId) -> Result<(), PortError>;
}

/// Turn audio frames into bytes: for each frame, the sample count as a
/// little-endian `u32`, then each sample as a little-endian `i16`.
pub(crate) fn encode_frames(frames: &[AudioFrame]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for frame in frames {
        bytes.extend_from_slice(&(frame.samples.len() as u32).to_le_bytes());
        for sample in &frame.samples {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
    }
    bytes
}

/// The audio frames [`encode_frames`] made. An error when the bytes end early.
pub(crate) fn decode_frames(bytes: &[u8]) -> Result<Vec<AudioFrame>, PortError> {
    let truncated = || PortError::other("stored audio is truncated");
    let mut frames = Vec::new();
    let mut rest = bytes;
    while !rest.is_empty() {
        let (count_bytes, after_count) = rest.split_first_chunk::<4>().ok_or_else(truncated)?;
        let count = u32::from_le_bytes(*count_bytes) as usize;
        let sample_bytes_len = count.checked_mul(2).ok_or_else(truncated)?;
        if after_count.len() < sample_bytes_len {
            return Err(truncated());
        }
        let (sample_bytes, after_samples) = after_count.split_at(sample_bytes_len);
        let samples = sample_bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| i16::from_le_bytes(*pair))
            .collect();
        frames.push(AudioFrame { samples });
        rest = after_samples;
    }
    Ok(frames)
}

/// A [`VoiceStore`] in the server's database.
pub struct DatabaseVoiceStore {
    db: Database,
    queue: EnrolmentQueue,
}

impl DatabaseVoiceStore {
    /// A store over the database. It changes nothing there, so a second one may
    /// be made at any time to read. Each has its own line of submits: every
    /// submit goes through the one store of the server's state.
    pub fn new(db: Database) -> Self {
        Self {
            db,
            queue: EnrolmentQueue::default(),
        }
    }

    /// Clear the attempts left over from a run that stopped; their numbers are
    /// not reused. Only for server start-up, before any submit is received: it
    /// makes every live attempt stale. A failure is logged and does no harm.
    pub fn clear_abandoned_attempts_at_start_up(&self) {
        if let Err(error) = self
            .db
            .with(|conn| conn.execute("DELETE FROM voice_enrolment_attempts", []))
        {
            tracing::warn!("abandoned enrolment attempts could not be cleared: {error}");
        }
    }
}

impl VoiceStore for DatabaseVoiceStore {
    fn begin_enrolment(&self, person: &PersonId) -> Result<u64, PortError> {
        self.db.with(|conn| {
            conn.execute(
                "INSERT INTO voice_enrolment_attempts (person_id) VALUES (?1)",
                params![person.0],
            )?;
            Ok(conn.last_insert_rowid() as u64)
        })
    }

    fn finish_enrolment(&self, person: &PersonId, attempt: u64) -> Result<(), PortError> {
        self.db.with(|conn| {
            conn.execute(
                "DELETE FROM voice_enrolment_attempts
                 WHERE person_id = ?1 AND attempt_number = ?2",
                params![person.0, attempt as i64],
            )?;
            Ok(())
        })
    }

    fn enrolment_queue(&self) -> &EnrolmentQueue {
        &self.queue
    }

    #[allow(clippy::too_many_arguments)]
    fn save_enrolment(
        &self,
        person: &PersonId,
        attempt: u64,
        based_on: Option<u64>,
        recordings: Vec<EnrolmentRecording>,
        voiceprint: Voiceprint,
        recorded_at: Timestamp,
        restarts_date: bool,
    ) -> Result<bool, PortError> {
        let encoded: Vec<_> = recordings
            .iter()
            .map(|recording| encode_frames(&recording.audio))
            .collect();
        self.db.with(|conn| {
            let tx = conn.transaction()?;
            // A delete removes every attempt of the person, so a missing row means
            // the voice was deleted since this attempt was numbered.
            let current: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM voice_enrolment_attempts
                                WHERE person_id = ?1 AND attempt_number = ?2)",
                params![person.0, attempt as i64],
                |row| row.get(0),
            )?;
            if !current {
                return Ok(false);
            }
            // The kept recordings must still be the ones the new ones were merged with.
            let kept_version: Option<i64> = tx.query_row(
                "SELECT MAX(attempt_number) FROM voice_recordings WHERE person_id = ?1",
                params![person.0],
                |row| row.get(0),
            )?;
            if kept_version != based_on.map(|version| version as i64) {
                return Ok(false);
            }
            tx.execute(
                "DELETE FROM voice_recordings WHERE person_id = ?1",
                params![person.0],
            )?;
            for (position, (recording, audio_frames)) in recordings.iter().zip(&encoded).enumerate()
            {
                let (wake_word, sentence_id) = match &recording.kind {
                    RecordingKind::WakeWord(word) => (Some(word.as_str()), None),
                    RecordingKind::Sentence(id) => (None, Some(*id as i64)),
                };
                tx.execute(
                    "INSERT INTO voice_recordings
                        (person_id, recording_position, attempt_number, wake_word, sentence_id, audio_frames)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        person.0,
                        position as i64,
                        attempt as i64,
                        wake_word,
                        sentence_id,
                        audio_frames
                    ],
                )?;
            }
            tx.execute(
                "INSERT OR REPLACE INTO voiceprints (person_id, voiceprint_bytes) VALUES (?1, ?2)",
                params![person.0, voiceprint.data],
            )?;
            let write_date = if restarts_date {
                "INSERT OR REPLACE INTO recorded_voices (person_id, recorded_since) VALUES (?1, ?2)"
            } else {
                "INSERT OR IGNORE INTO recorded_voices (person_id, recorded_since) VALUES (?1, ?2)"
            };
            tx.execute(write_date, params![person.0, recorded_at.0])?;
            tx.commit()?;
            Ok(true)
        })
    }

    fn recordings(&self, person: &PersonId) -> Result<Vec<EnrolmentRecording>, PortError> {
        Ok(self
            .recordings_with_version(person)?
            .map(|(_, recordings)| recordings)
            .unwrap_or_default())
    }

    fn recorded_voice(&self, person: &PersonId) -> Result<RecordedVoice, PortError> {
        type Row = (Option<String>, Option<i64>);
        let (rows, recorded_since): (Vec<Row>, Option<i64>) = self.db.with(|conn| {
            let tx = conn.transaction()?;
            let rows = {
                let mut statement = tx.prepare(
                    "SELECT wake_word, sentence_id
                     FROM voice_recordings WHERE person_id = ?1 ORDER BY recording_position",
                )?;
                statement
                    .query_map(params![person.0], |row| Ok((row.get(0)?, row.get(1)?)))?
                    .collect::<rusqlite::Result<Vec<Row>>>()?
            };
            let recorded_since = tx
                .query_row(
                    "SELECT recorded_since FROM recorded_voices WHERE person_id = ?1",
                    params![person.0],
                    |row| row.get::<_, i64>(0),
                )
                .optional()?;
            Ok((rows, recorded_since))
        })?;
        let kinds = rows
            .into_iter()
            .map(|row| match row {
                (Some(word), _) => Ok(RecordingKind::WakeWord(word)),
                (None, Some(id)) => Ok(RecordingKind::Sentence(id as u32)),
                (None, None) => Err(PortError::other("stored recording has no kind")),
            })
            .collect::<Result<_, PortError>>()?;
        Ok(RecordedVoice {
            kinds,
            recorded_since: recorded_since.map(Timestamp),
        })
    }

    fn recordings_with_version(
        &self,
        person: &PersonId,
    ) -> Result<Option<(u64, Vec<EnrolmentRecording>)>, PortError> {
        type Row = (i64, Option<String>, Option<i64>, Vec<u8>);
        let rows: Vec<Row> = self.db.with(|conn| {
            let mut statement = conn.prepare(
                "SELECT attempt_number, wake_word, sentence_id, audio_frames
                 FROM voice_recordings WHERE person_id = ?1 ORDER BY recording_position",
            )?;
            statement
                .query_map(params![person.0], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
                })?
                .collect()
        })?;
        let Some(version) = rows.first().map(|row| row.0 as u64) else {
            return Ok(None);
        };
        let mut recordings = Vec::with_capacity(rows.len());
        for (_, wake_word, sentence_id, audio_frames) in rows {
            let kind = match (wake_word, sentence_id) {
                (Some(word), _) => RecordingKind::WakeWord(word),
                (None, Some(id)) => RecordingKind::Sentence(id as u32),
                (None, None) => return Err(PortError::other("stored recording has no kind")),
            };
            recordings.push(EnrolmentRecording {
                kind,
                audio: decode_frames(&audio_frames)?,
            });
        }
        Ok(Some((version, recordings)))
    }

    fn save_voiceprint_if_enrolment(
        &self,
        version: u64,
        voiceprint: Voiceprint,
    ) -> Result<bool, PortError> {
        self.db.with(|conn| {
            let tx = conn.transaction()?;
            let current: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM voice_recordings
                                WHERE person_id = ?1 AND attempt_number = ?2)",
                params![voiceprint.person.0, version as i64],
                |row| row.get(0),
            )?;
            if !current {
                return Ok(false);
            }
            tx.execute(
                "INSERT OR REPLACE INTO voiceprints (person_id, voiceprint_bytes) VALUES (?1, ?2)",
                params![voiceprint.person.0, voiceprint.data],
            )?;
            tx.commit()?;
            Ok(true)
        })
    }

    fn voiceprint(&self, person: &PersonId) -> Result<Option<Voiceprint>, PortError> {
        self.db.with(|conn| {
            conn.query_row(
                "SELECT voiceprint_bytes FROM voiceprints
                 WHERE person_id = ?1 AND NOT EXISTS (
                     SELECT 1 FROM people p
                     WHERE p.person_id = voiceprints.person_id AND p.removed_at IS NOT NULL
                 )",
                params![person.0],
                |row| row.get::<_, Vec<u8>>(0),
            )
            .optional()
            .map(|bytes| {
                bytes.map(|data| Voiceprint {
                    person: person.clone(),
                    data,
                })
            })
        })
    }

    fn voiceprints(&self) -> Result<Vec<Voiceprint>, PortError> {
        self.db.with(|conn| {
            let mut statement = conn.prepare(
                "SELECT person_id, voiceprint_bytes FROM voiceprints
                 WHERE NOT EXISTS (
                     SELECT 1 FROM people p
                     WHERE p.person_id = voiceprints.person_id AND p.removed_at IS NOT NULL
                 )
                 ORDER BY person_id",
            )?;
            statement
                .query_map([], |row| {
                    Ok(Voiceprint {
                        person: PersonId(row.get(0)?),
                        data: row.get(1)?,
                    })
                })?
                .collect()
        })
    }

    fn people_with_recordings(&self) -> Result<Vec<PersonId>, PortError> {
        self.db.with(|conn| {
            let mut statement =
                conn.prepare("SELECT DISTINCT person_id FROM voice_recordings ORDER BY person_id")?;
            statement
                .query_map([], |row| Ok(PersonId(row.get(0)?)))?
                .collect()
        })
    }

    fn delete_person(&self, person: &PersonId) -> Result<(), PortError> {
        self.db.with(|conn| {
            let tx = conn.transaction()?;
            for table in [
                "voice_recordings",
                "voiceprints",
                "voice_enrolment_attempts",
                "recorded_voices",
            ] {
                tx.execute(
                    &format!("DELETE FROM {table} WHERE person_id = ?1"),
                    params![person.0],
                )?;
            }
            tx.commit()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_round_trip_and_truncated_bytes_fail() {
        let frames = vec![
            AudioFrame {
                samples: vec![1, -2, 300],
            },
            AudioFrame {
                samples: vec![-32768],
            },
        ];
        let bytes = encode_frames(&frames);
        assert_eq!(decode_frames(&bytes).unwrap(), frames);
        assert!(decode_frames(&bytes[..bytes.len() - 1]).is_err());
    }

    #[test]
    fn a_removed_persons_voiceprint_is_not_returned_but_is_kept() {
        let database = Database::open_in_memory().unwrap();
        database
            .with(|conn| {
                for (person, removed_at) in [("ana", None), ("bo", Some(5_i64))] {
                    conn.execute(
                        "INSERT INTO people (person_id, email, role, invited_at, removed_at)
                         VALUES (?1, ?2, 'member', 1, ?3)",
                        params![person, format!("{person}@example.test"), removed_at],
                    )?;
                    conn.execute(
                        "INSERT INTO voiceprints (person_id, voiceprint_bytes) VALUES (?1, x'01')",
                        params![person],
                    )?;
                }
                Ok(())
            })
            .unwrap();
        let store = DatabaseVoiceStore::new(database.clone());
        let bo = PersonId("bo".into());
        let prints = store.voiceprints().unwrap();
        assert_eq!(prints.len(), 1);
        assert_eq!(prints[0].person, PersonId("ana".into()));
        // Also not on its own: the person may be removed while their voice is matched.
        assert!(store.voiceprint(&bo).unwrap().is_none());
        // The stored print works again after a restore.
        database
            .with(|conn| conn.execute("UPDATE people SET removed_at = NULL", []))
            .unwrap();
        assert_eq!(store.voiceprints().unwrap().len(), 2);
        assert!(store.voiceprint(&bo).unwrap().is_some());
    }
}
