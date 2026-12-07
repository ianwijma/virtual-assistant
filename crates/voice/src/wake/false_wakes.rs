//! The log of false wakes.
//!
//! A false wake is a wake after which nothing was said, or which the person
//! cancelled. The target is fewer than one per device per day.

use std::sync::Mutex;

use heem_core::ports::wake_word::WakeDetection;
use heem_protocol::ids::{AssistantId, DeviceId, Timestamp};

/// Why a wake counts as false.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FalseWakeCause {
    /// Nothing was said after the wake.
    NothingSaid,
    /// The person cancelled it.
    Cancelled,
}

impl FalseWakeCause {
    /// A short stable name for logs and settings.
    pub fn code(&self) -> &'static str {
        match self {
            Self::NothingSaid => "nothing_said",
            Self::Cancelled => "cancelled",
        }
    }
}

/// One false wake.
#[derive(Clone, Debug, PartialEq)]
pub struct FalseWake {
    /// The device that woke.
    pub device: DeviceId,
    /// The assistant that was called.
    pub assistant: AssistantId,
    /// The phrase that was heard.
    pub phrase: String,
    /// How well it was heard, from 0 to 1.
    pub score: f32,
    /// When it woke.
    pub woke_at: Timestamp,
    /// Why it counts as false.
    pub cause: FalseWakeCause,
}

impl FalseWake {
    /// Make the entry from the detection that started the wake.
    pub fn from_detection(
        device: DeviceId,
        detection: &WakeDetection,
        woke_at: Timestamp,
        cause: FalseWakeCause,
    ) -> Self {
        Self {
            device,
            assistant: detection.assistant.clone(),
            phrase: detection.phrase.clone(),
            score: detection.score,
            woke_at,
            cause,
        }
    }
}

/// The false wakes, kept in memory. The summoning part records into it when a
/// wake ends as a false wake.
#[derive(Debug, Default)]
pub struct FalseWakeLog {
    entries: Mutex<Vec<FalseWake>>,
}

impl FalseWakeLog {
    /// Add a false wake.
    pub fn record(&self, false_wake: FalseWake) {
        self.entries
            .lock()
            .expect("the false wake log is not poisoned")
            .push(false_wake);
    }

    /// The false wakes of one device, oldest first.
    pub fn for_device(&self, device: &DeviceId) -> Vec<FalseWake> {
        self.entries
            .lock()
            .expect("the false wake log is not poisoned")
            .iter()
            .filter(|entry| &entry.device == device)
            .cloned()
            .collect()
    }

    /// How many false wakes one device had at or after `since`.
    pub fn count_since(&self, device: &DeviceId, since: Timestamp) -> usize {
        self.entries
            .lock()
            .expect("the false wake log is not poisoned")
            .iter()
            .filter(|entry| &entry.device == device && entry.woke_at >= since)
            .count()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use futures::StreamExt;
    use futures::executor::block_on;
    use futures::stream;
    use heem_core::fakes::FakeSpeechToText;
    use heem_core::ports::boxed;
    use heem_core::ports::speech_to_text::SttSettings;
    use heem_core::ports::wake_word::{WakePhrase, WakeWord};
    use heem_protocol::audio::AudioFrame;

    use super::*;
    use crate::wake::TranscriptWakeWord;

    #[test]
    fn a_false_wake_is_logged() {
        let settings = SttSettings {
            language: "en".into(),
            early_end_ms: 300,
            end_ms: 600,
        };
        let wake_word =
            TranscriptWakeWord::new(Arc::new(FakeSpeechToText::new("hey jeff", 3)), settings);
        let phrases = vec![WakePhrase {
            assistant: AssistantId("a".into()),
            spellings: vec!["hey jeff".into()],
        }];
        let detections: Vec<WakeDetection> = block_on(async {
            let output = wake_word
                .watch(
                    phrases,
                    0.8,
                    boxed(stream::iter(vec![AudioFrame::silence(); 5])),
                )
                .await
                .unwrap();
            output.collect().await
        });
        assert_eq!(detections.len(), 1);

        let kitchen = DeviceId("kitchen".into());
        let log = FalseWakeLog::default();
        log.record(FalseWake::from_detection(
            kitchen.clone(),
            &detections[0],
            Timestamp(1_000),
            FalseWakeCause::NothingSaid,
        ));

        let logged = log.for_device(&kitchen);
        assert_eq!(logged.len(), 1);
        assert_eq!(logged[0].cause.code(), "nothing_said");
        assert_eq!(log.count_since(&kitchen, Timestamp(0)), 1);
        assert_eq!(log.count_since(&DeviceId("hall".into()), Timestamp(0)), 0);
        assert_eq!(log.count_since(&kitchen, Timestamp(2_000)), 0);
    }
}
