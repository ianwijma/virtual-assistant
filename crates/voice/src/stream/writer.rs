//! Another recogniser for what is said to an assistant, such as a cloud company.
//!
//! The loop's own recogniser hears everything and finds the wake word, "stop" and the end of
//! a turn. A [`RequestWriter`] only gets a turn that is for the assistant, and gives a better
//! text of it.

use std::time::Duration;

use futures::channel::mpsc;
use futures::future::BoxFuture;
use futures::{FutureExt, select_biased};
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::audio::{AudioFrame, FRAME_MS};

/// The sound of a request.
pub enum RequestSound {
    /// All of it, after it was said.
    Whole(Vec<AudioFrame>),
    /// The frames as they are said. The end of the stream is the end of the request.
    Live(Stream<'static, AudioFrame>),
}

/// The text of a request, on its way. Dropping it stops the work.
pub type WrittenRequest = BoxFuture<'static, Result<String, PortError>>;

/// Writes down what is said to an assistant.
pub trait RequestWriter: Send + Sync {
    /// Start to write it down. The work goes on without anybody waiting for the result. A
    /// writer tells of its own failures: the loop then uses its own recogniser's text.
    fn write_down(&self, language: String, sound: RequestSound) -> WrittenRequest;
}

/// How long the text may take, from the end of this many frames of sound: 2.5 seconds, and a
/// tenth of the length of the sound. On 29 December 2026 the companies took 0.6 to 1.0 seconds
/// for 2 seconds of sound, 1.4 to 2.0 for 15 and 2.0 to 3.2 for 30.
pub fn longest_wait(frame_count: usize) -> Duration {
    let sound_ms = frame_count as u64 * u64::from(FRAME_MS);
    Duration::from_millis(2_500 + sound_ms / 10)
}

/// How much longer the loop waits than a writer may take, so that the writer is the one that
/// notices.
const WRITER_NOTICES_FIRST: Duration = Duration::from_millis(200);

/// A turn that is written down while it is said.
pub(super) struct LiveWriting {
    sound: mpsc::UnboundedSender<AudioFrame>,
    text: WrittenRequest,
}

impl LiveWriting {
    /// Start with what was heard of the turn so far.
    pub(super) fn begin(writer: &dyn RequestWriter, language: &str, so_far: &[AudioFrame]) -> Self {
        let (sound, frames) = mpsc::unbounded();
        for frame in so_far {
            let _ = sound.unbounded_send(frame.clone());
        }
        let text = writer.write_down(language.to_owned(), RequestSound::Live(boxed(frames)));
        Self { sound, text }
    }

    /// The next frame. A writer that failed takes no more.
    pub(super) fn push(&self, frame: &AudioFrame) {
        let _ = self.sound.unbounded_send(frame.clone());
    }

    /// The turn is over: the sound ends here, and its text is on its way.
    pub(super) fn end(self) -> WrittenRequest {
        self.text
    }
}

/// The sound of one turn, and its text when that is on its way already.
#[derive(Default)]
pub(super) struct SpokenTurn {
    pub(super) frames: Vec<AudioFrame>,
    /// Frames are missing: it was longer than what is kept.
    pub(super) is_cut: bool,
    pub(super) text: Option<WrittenRequest>,
}

/// The text of a request that was said in these turns. `None` when one of them cannot be
/// written down, or not in time.
pub(super) async fn text_of(
    writer: &dyn RequestWriter,
    language: &str,
    turns: Vec<SpokenTurn>,
) -> Option<String> {
    if turns.is_empty()
        || turns
            .iter()
            .any(|turn| turn.is_cut || turn.frames.is_empty())
    {
        return None;
    }
    // The turns are written down beside each other, so the longest one decides.
    let longest = turns.iter().map(|turn| turn.frames.len()).max();
    let wait = longest_wait(longest.unwrap_or_default()) + WRITER_NOTICES_FIRST;
    let texts = turns.into_iter().map(|turn| {
        turn.text.unwrap_or_else(|| {
            writer.write_down(language.to_owned(), RequestSound::Whole(turn.frames))
        })
    });
    let texts = futures::future::try_join_all(texts);
    let written = select_biased! {
        texts = texts.fuse() => texts,
        () = futures_timer::Delay::new(wait).fuse() => {
            Err(PortError::unavailable("no text in time"))
        }
    };
    let text = written.ok()?.join(" ").trim().to_owned();
    (!text.is_empty()).then_some(text)
}
