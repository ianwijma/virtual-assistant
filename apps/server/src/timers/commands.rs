//! The timer commands a client sends: pause, resume, add time, cancel and restart.
//!
//! The server builds the event a device would have pushed, with the times from
//! its own book and clock, and hands it to `device_change`. The answer is the
//! event in the sync; a refused command writes nothing.

use heem_core::ports::event_log::{Appended, NewEvent};
use heem_core::ports::permission::Actor;
use heem_core::timers::{Timer, TimerId, TimerState, timer_key};
use heem_protocol::Envelope;
use heem_protocol::ids::{DeviceId, LogId, Timestamp};
use heem_protocol::timer_commands::{
    TimerCancel, TimerExtend, TimerPause, TimerRestart, TimerResume,
};
use heem_protocol::timers::{
    TIMER_CANCELLED, TIMER_EXTENDED, TIMER_PAUSED, TIMER_RESTARTED, TIMER_RESUMED, TimerCancelled,
    TimerExtended, TimerPaused, TimerRestarted, TimerResumed,
};
use serde::Serialize;

use super::service::TimerService;

/// The event kind and payload a command asks for, from the timer as the
/// server holds it. None when the timer cannot give one.
fn payload(kind: &str, timer: &Timer, now: Timestamp, added_ms: u64) -> Option<serde_json::Value> {
    let timer_id = heem_protocol::ids::TimerId(timer.id.0.clone());
    let after = |ms: i64| now.0.checked_add(ms).map(Timestamp);
    match kind {
        TIMER_PAUSED => {
            let left = match timer.next_due_at {
                Some(due) => due.0.checked_sub(now.0)?.max(0),
                None => 0,
            };
            to_json(&TimerPaused {
                timer_id,
                remaining_ms: u64::try_from(left).ok()?,
                made_on: None,
            })
        }
        TIMER_RESUMED => to_json(&TimerResumed {
            timer_id,
            next_due_at: after(i64::try_from(timer.remaining_ms.unwrap_or(0)).ok()?)?,
            made_on: None,
        }),
        TIMER_EXTENDED => {
            if added_ms == 0 {
                return None;
            }
            let added = i64::try_from(added_ms).ok()?;
            let (next_due_at, remaining_ms) = match timer.state {
                TimerState::Running => (
                    Some(Timestamp(timer.next_due_at?.0.checked_add(added)?)),
                    None,
                ),
                TimerState::Paused => (None, Some(timer.remaining_ms?.checked_add(added_ms)?)),
                TimerState::Ringing | TimerState::Done => (Some(after(added)?), None),
            };
            to_json(&TimerExtended {
                timer_id,
                added_ms,
                next_due_at,
                remaining_ms,
                made_on: None,
            })
        }
        TIMER_RESTARTED => to_json(&TimerRestarted {
            timer_id,
            next_due_at: after(i64::try_from(timer.duration_ms?).ok()?)?,
            made_on: None,
        }),
        TIMER_CANCELLED => to_json(&TimerCancelled { timer_id }),
        _ => None,
    }
}

fn to_json(payload: &impl Serialize) -> Option<serde_json::Value> {
    serde_json::to_value(payload).ok()
}

impl TimerService {
    /// A timer command from a client. None when the message is not one. Some
    /// with whether the event was stored: a refused command writes nothing.
    pub fn command(&self, actor: &Actor, device: &DeviceId, envelope: &Envelope) -> Option<bool> {
        let (kind, timer_id, added_ms) = if let Some(Ok(c)) = envelope.decode::<TimerPause>() {
            (TIMER_PAUSED, c.timer_id, 0)
        } else if let Some(Ok(c)) = envelope.decode::<TimerResume>() {
            (TIMER_RESUMED, c.timer_id, 0)
        } else if let Some(Ok(c)) = envelope.decode::<TimerExtend>() {
            (TIMER_EXTENDED, c.timer_id, c.added_ms)
        } else if let Some(Ok(c)) = envelope.decode::<TimerCancel>() {
            (TIMER_CANCELLED, c.timer_id, 0)
        } else if let Some(Ok(c)) = envelope.decode::<TimerRestart>() {
            (TIMER_RESTARTED, c.timer_id, 0)
        } else {
            return None;
        };
        let id = TimerId(timer_id.0);
        let (timer, version, now) = match self.book_timer_and_version(&id) {
            Ok(Some(read)) => read,
            Ok(None) => return Some(false),
            Err(error) => {
                tracing::warn!("timer command: the record state could not be read: {error}");
                return Some(false);
            }
        };
        let log = timer.log();
        // A person's log, such as a private reminder, is changed only by that
        // person, as the sync allows a push only to a log the device may write.
        if let LogId::Person(owner) = &log
            && actor.person.as_ref() != Some(owner)
        {
            return Some(false);
        }
        let record_key = timer_key(&id);
        let Some(data) = payload(kind, &timer, now, added_ms) else {
            return Some(false);
        };
        let event = NewEvent {
            change: None,
            kind: kind.to_owned(),
            record_key: Some(record_key),
            based_on: Some(version),
            creates_record: false,
            by: actor.person.clone(),
            data,
        };
        match self.device_change(device, &log, event) {
            Ok(appended) => Some(matches!(appended, Appended::Stored(_))),
            Err(error) => {
                tracing::warn!("timer command could not be stored: {error}");
                Some(false)
            }
        }
    }
}
