//! The timings of the requests the server answered, over all connections,
//! kept in the `request_timelines` and `request_timeline_steps` tables.

use std::sync::Arc;

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_protocol::ids::{DeviceId, PersonId, Timestamp};
use heem_voice::stream::{RequestTimeline, TimelineMark, TimelineStep};
use rusqlite::params;
use rusqlite::types::Type;

use crate::db::Database;

/// A finished request's timeline, as the database holds it.
#[derive(Clone, Debug, PartialEq)]
pub struct KeptTimeline {
    /// The timeline's id.
    pub request_timeline_id: i64,
    /// When the request finished.
    pub finished_at: Timestamp,
    /// The steps and their times.
    pub timeline: RequestTimeline,
}

/// The timelines of the whole server. Cloning gives another handle to the
/// same tables, so a timeline outlives the connection it came from.
#[derive(Clone)]
pub struct VoiceTimelines {
    db: Database,
    clock: Arc<dyn Clock>,
    origin: Option<TimelineOrigin>,
    screens: Option<Arc<dyn RequestScreens>>,
}

/// A card an assistant showed in a voice request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequestScreen {
    /// The id of the request it was shown in.
    pub request_id: String,
    /// How many times the model wrote it before it checked out.
    pub rounds_needed: u32,
    /// When it was shown, on the clock that times the request.
    pub shown_monotonic_ms: u64,
}

/// Who knows the cards shown in the requests.
pub trait RequestScreens: Send + Sync {
    /// The cards shown on a device in one request, taken once.
    fn take(&self, device: &DeviceId, request_id: &str) -> Vec<RequestScreen>;
}

/// Where the timelines a handle keeps came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineOrigin {
    /// The device the requests came from.
    pub device: DeviceId,
    /// The person who made them, when one was recognised.
    pub person: Option<PersonId>,
}

impl VoiceTimelines {
    /// A store over the database. The clock gives the finish time.
    pub fn new(db: Database, clock: Arc<dyn Clock>) -> Self {
        Self {
            db,
            clock,
            origin: None,
            screens: None,
        }
    }

    /// The same store, keeping a row for each card shown in a request, in the
    /// save of its timeline. It needs the origin to know the device.
    pub fn with_screens(mut self, screens: Arc<dyn RequestScreens>) -> Self {
        self.screens = Some(screens);
        self
    }

    /// The same store, noting the device and person on every timeline it keeps.
    ///
    /// No code outside the tests builds a timeline store yet. The voice path
    /// that will build the `VoiceParts` must call this with the connection's
    /// device and person, or the logs show timelines without an origin.
    pub fn with_origin(mut self, device: DeviceId, person: Option<PersonId>) -> Self {
        self.origin = Some(TimelineOrigin { device, person });
        self
    }

    /// Keep a finished request's timeline. A failure is logged and the request goes on.
    pub fn push(&self, timeline: RequestTimeline) {
        if let Err(error) = self.record(&timeline) {
            tracing::warn!(%error, "a request timeline was not kept");
        }
    }

    /// Store a timeline with its steps. Returns its id.
    pub fn record(&self, timeline: &RequestTimeline) -> Result<i64, PortError> {
        let finished_at = self.clock.now().0;
        let device_id = self.origin.as_ref().map(|origin| origin.device.0.as_str());
        let person_id = self
            .origin
            .as_ref()
            .and_then(|origin| origin.person.as_ref())
            .map(|person| person.0.as_str());
        let first_ms = timeline.first_monotonic_ms();
        // By the request's id and not by time: a request can end before what
        // it showed, when speech fails to start.
        let shown = match (&self.screens, &self.origin, &timeline.request_id) {
            (Some(screens), Some(origin), Some(request_id)) => {
                screens.take(&origin.device, request_id)
            }
            _ => Vec::new(),
        };
        self.db.with(|connection| {
            let transaction = connection.transaction()?;
            transaction.execute(
                "INSERT INTO request_timelines (finished_at, device_id, person_id) \
                 VALUES (?1, ?2, ?3)",
                params![finished_at, device_id, person_id],
            )?;
            let id = transaction.last_insert_rowid();
            {
                let mut insert = transaction.prepare(
                    "INSERT INTO request_timeline_steps \
                     (request_timeline_id, step_position, step_kind, at_ms) \
                     VALUES (?1, ?2, ?3, ?4)",
                )?;
                for (position, mark) in timeline.marks.iter().enumerate() {
                    insert.execute(params![
                        id,
                        position as i64,
                        step_kind(mark.step),
                        mark.at_ms as i64
                    ])?;
                }
            }
            for (number, card) in (1i64..).zip(&shown) {
                transaction.execute(
                    "INSERT INTO request_timeline_screens \
                     (request_timeline_id, screen_number, rounds_needed, shown_at_ms) \
                     VALUES (?1, ?2, ?3, ?4)",
                    params![
                        id,
                        number,
                        card.rounds_needed,
                        card.shown_monotonic_ms
                            .saturating_sub(first_ms.unwrap_or_default())
                            as i64
                    ],
                )?;
            }
            transaction.commit()?;
            Ok(id)
        })
    }

    /// Remove at most `most_rows` timelines that finished before `limit`, each with its
    /// steps and screens (cascade; foreign keys are on). Returns how many timelines went.
    pub fn remove_older_than(
        &self,
        limit: Timestamp,
        most_rows: usize,
    ) -> Result<usize, PortError> {
        self.db.with(|connection| {
            connection.execute(
                "DELETE FROM request_timelines WHERE request_timeline_id IN \
                 (SELECT request_timeline_id FROM request_timelines \
                  WHERE finished_at < ?1 LIMIT ?2)",
                params![limit.0, most_rows as i64],
            )
        })
    }

    /// The newest `count` timelines, oldest first, each with its steps in order.
    pub fn latest(&self, count: usize) -> Result<Vec<KeptTimeline>, PortError> {
        let count = i64::try_from(count).unwrap_or(i64::MAX);
        self.db.with(|connection| {
            let mut kept: Vec<KeptTimeline> = {
                let mut select = connection.prepare(
                    "SELECT request_timeline_id, finished_at FROM request_timelines \
                     ORDER BY request_timeline_id DESC LIMIT ?1",
                )?;
                let rows = select.query_map(params![count], |row| {
                    Ok(KeptTimeline {
                        request_timeline_id: row.get(0)?,
                        finished_at: Timestamp(row.get(1)?),
                        timeline: RequestTimeline::new(),
                    })
                })?;
                rows.collect::<rusqlite::Result<_>>()?
            };
            kept.reverse();
            let mut steps = connection.prepare(
                "SELECT step_kind, at_ms FROM request_timeline_steps \
                 WHERE request_timeline_id = ?1 ORDER BY step_position",
            )?;
            for entry in &mut kept {
                let marks = steps.query_map(params![entry.request_timeline_id], |row| {
                    let kind: String = row.get(0)?;
                    let step = step_from_kind(&kind).ok_or_else(|| {
                        rusqlite::Error::FromSqlConversionFailure(
                            0,
                            Type::Text,
                            format!("unknown timeline step {kind}").into(),
                        )
                    })?;
                    Ok(TimelineMark {
                        step,
                        at_ms: row.get::<_, i64>(1)? as u64,
                    })
                })?;
                entry.timeline.marks = marks.collect::<rusqlite::Result<_>>()?;
            }
            Ok(kept)
        })
    }
}

fn step_kind(step: TimelineStep) -> &'static str {
    match step {
        TimelineStep::SpeechStarted => "speech_started",
        TimelineStep::SpeechStopped => "speech_stopped",
        TimelineStep::AssistantAsked => "assistant_asked",
        TimelineStep::AssistantFirstText => "assistant_first_text",
        TimelineStep::VoiceAsked => "voice_asked",
        TimelineStep::VoiceFirstAudio => "voice_first_audio",
        TimelineStep::FirstSoundSent => "first_sound_sent",
        TimelineStep::FirstSoundPlayed => "first_sound_played",
        TimelineStep::Paused => "paused",
        TimelineStep::Resumed => "resumed",
        TimelineStep::Interrupted => "interrupted",
        TimelineStep::Finished => "finished",
        TimelineStep::KeptTurnDropped => "kept_turn_dropped",
    }
}

fn step_from_kind(kind: &str) -> Option<TimelineStep> {
    Some(match kind {
        "speech_started" => TimelineStep::SpeechStarted,
        "speech_stopped" => TimelineStep::SpeechStopped,
        "assistant_asked" => TimelineStep::AssistantAsked,
        "assistant_first_text" => TimelineStep::AssistantFirstText,
        "voice_asked" => TimelineStep::VoiceAsked,
        "voice_first_audio" => TimelineStep::VoiceFirstAudio,
        "first_sound_sent" => TimelineStep::FirstSoundSent,
        "first_sound_played" => TimelineStep::FirstSoundPlayed,
        "paused" => TimelineStep::Paused,
        "resumed" => TimelineStep::Resumed,
        "interrupted" => TimelineStep::Interrupted,
        "finished" => TimelineStep::Finished,
        "kept_turn_dropped" => TimelineStep::KeptTurnDropped,
        _ => return None,
    })
}
