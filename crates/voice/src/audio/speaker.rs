//! What a speaker plays, how much of it was heard, and the loop that keeps a
//! stream to the output device open. Apart from `device`, so that its tests
//! run without a sound library.
//!
//! While there is no speaker, what is queued passes in silence at the speed at
//! which it would play. An answer then ends as always and its text is in the
//! chat, nobody waits for it, and nothing old is heard when a speaker comes.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use heem_core::ports::PortError;
use heem_protocol::audio::SAMPLE_RATE;

/// Told whether there is no speaker, at each change.
pub type SpeakerWatcher = Arc<dyn Fn(bool) + Send + Sync>;

/// A stretch of samples handed to the device in one callback.
pub struct Handed {
    /// When the device starts to play the first of them.
    pub starts_at: Instant,
    /// How long the device takes to play them.
    pub length: Duration,
    /// How many 16 kHz samples of the queue they used up.
    pub samples: u64,
}

/// What has been handed to the device, and when it is really heard.
#[derive(Default)]
pub struct Timeline {
    /// Samples fully played already.
    pub heard_before: u64,
    /// What was handed over and may still be playing.
    pub handed: VecDeque<Handed>,
}

impl Timeline {
    /// Fold the stretches that are done at `now` into `heard_before`.
    pub fn settle(&mut self, now: Instant) {
        while let Some(front) = self.handed.front() {
            if front.starts_at + front.length > now {
                break;
            }
            self.heard_before += front.samples;
            self.handed.pop_front();
        }
    }

    /// The samples heard at `now`: a stretch counts for the part of its
    /// duration that has passed since it started to play.
    pub fn heard_at(&mut self, now: Instant) -> u64 {
        self.settle(now);
        let partial: f64 = self
            .handed
            .iter()
            .filter(|handed| handed.starts_at < now)
            .map(|handed| {
                let passed = now.duration_since(handed.starts_at).as_secs_f64();
                handed.samples as f64 * (passed / handed.length.as_secs_f64()).min(1.0)
            })
            .sum();
        self.heard_before + partial as u64
    }
}

/// Whether there is no speaker, and who hears of it.
#[derive(Default)]
struct Missing {
    now: bool,
    watcher: Option<SpeakerWatcher>,
}

/// What the speaker's thread, the device's callback and the callers share.
#[derive(Default)]
pub struct SpeakerShared {
    /// 16 kHz samples waiting to be played.
    pub queue: Mutex<VecDeque<i16>>,
    /// The samples handed to the device since the last stop, with the time
    /// each is heard.
    pub timeline: Mutex<Timeline>,
    /// Set when the speaker is dropped.
    pub finished: AtomicBool,
    /// Something was queued since the last try to open a stream.
    asked: AtomicBool,
    /// When the device last asked for samples. It does so all the time, also
    /// when there is nothing to play.
    device_asked_at: Mutex<Option<Instant>>,
    missing: Mutex<Missing>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

impl SpeakerShared {
    pub fn queue_samples(&self, samples: impl IntoIterator<Item = i16>) {
        lock(&self.queue).extend(samples);
        self.asked.store(true, Ordering::Relaxed);
    }

    /// The device's callback runs: the stream works.
    pub fn device_asks(&self) {
        *lock(&self.device_asked_at) = Some(Instant::now());
    }

    /// Tell `watcher` whether there is no speaker, now and at each change.
    pub fn watch(&self, watcher: SpeakerWatcher) {
        let mut missing = lock(&self.missing);
        watcher(missing.now);
        missing.watcher = Some(watcher);
    }

    /// Whether the device asked for samples less than `within` ago.
    #[cfg(feature = "device-sound")]
    pub fn works(&self, within: Duration) -> bool {
        lock(&self.device_asked_at).is_some_and(|asked_at| asked_at.elapsed() < within)
    }

    fn set_missing(&self, now: bool, error: Option<&PortError>) {
        let mut missing = lock(&self.missing);
        if missing.now == now {
            return;
        }
        missing.now = now;
        match (now, error) {
            (true, Some(error)) => eprintln!("heem: no speaker, trying again: {error}"),
            (true, None) => eprintln!("heem: no speaker, trying again"),
            (false, _) => eprintln!("heem: the speaker is back"),
        }
        if let Some(watcher) = &missing.watcher {
            watcher(now);
        }
    }

    /// `passed` went by without a speaker: as much of the queue is over.
    fn pass_in_silence(&self, passed: Duration) {
        let mut queue = lock(&self.queue);
        let samples = (passed.as_secs_f64() * f64::from(SAMPLE_RATE)) as usize;
        let samples = samples.min(queue.len());
        queue.drain(..samples);
        lock(&self.timeline).heard_before += samples as u64;
    }
}

/// The waits of [`keep_open`].
pub struct Pace {
    /// How often it looks at the stream.
    pub look: Duration,
    /// A device that asks for no samples for this long is gone.
    pub stalled: Duration,
    /// For this long what is queued waits for the stream to come back.
    pub hold: Duration,
    /// Between two tries when something new was queued meanwhile.
    pub asked: Duration,
    /// The first wait between two tries. It doubles up to `longest`.
    pub first: Duration,
    pub longest: Duration,
    /// A new stream that works for this long is back for good.
    pub steady: Duration,
}

#[cfg(feature = "device-sound")]
impl Pace {
    pub const DEVICE: Self = Self {
        look: Duration::from_millis(50),
        stalled: Duration::from_secs(2),
        hold: Duration::from_secs(2),
        asked: Duration::from_secs(1),
        first: Duration::from_millis(250),
        longest: Duration::from_secs(8),
        steady: Duration::from_secs(2),
    };
}

/// Keep a stream open until the speaker is dropped. `open` makes one, which
/// lives as long as what it gives, and sets the flag it gets when the stream
/// fails. A stream that fails, stalls or cannot be made is made again.
pub fn keep_open<S>(
    shared: &SpeakerShared,
    pace: &Pace,
    mut open: impl FnMut(Arc<AtomicBool>) -> Result<S, PortError>,
) {
    let mut lost_since = None;
    let mut wait = pace.first;
    // Goes on while a stream is opened: that takes time too.
    let mut looked_at = Instant::now();
    loop {
        let failed = Arc::new(AtomicBool::new(false));
        shared.asked.store(false, Ordering::Relaxed);
        *lock(&shared.device_asked_at) = None;
        let (mut stream, error) = match open(failed.clone()) {
            Ok(stream) => (Some(stream), None),
            Err(error) => (None, Some(error)),
        };
        let opened_at = Instant::now();
        let retry_at = opened_at + wait;
        wait = (wait * 2).min(pace.longest);
        loop {
            std::thread::sleep(pace.look);
            if shared.finished.load(Ordering::Relaxed) {
                return;
            }
            let now = Instant::now();
            let passed = now.duration_since(looked_at);
            looked_at = now;
            if failed.load(Ordering::Relaxed) {
                stream = None;
            }
            let asked_at = *lock(&shared.device_asked_at);
            let moves = now.saturating_duration_since(asked_at.unwrap_or(opened_at)) < pace.stalled;
            if stream.is_some() && moves && asked_at.is_some() {
                // One that soon fails again was not back.
                if now.duration_since(opened_at) >= pace.steady {
                    lost_since = None;
                    wait = pace.first;
                    shared.set_missing(false, None);
                }
                continue;
            }
            if now.duration_since(*lost_since.get_or_insert(now)) >= pace.hold {
                shared.set_missing(true, error.as_ref());
                shared.pass_in_silence(passed);
            }
            // A new stream gets the time to start.
            if stream.is_some() && moves {
                continue;
            }
            let asked = shared.asked.load(Ordering::Relaxed) && now >= opened_at + pace.asked;
            if asked || now >= retry_at {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use super::*;

    const PACE: Pace = Pace {
        look: Duration::from_millis(2),
        stalled: Duration::from_millis(100),
        hold: Duration::from_millis(60),
        asked: Duration::from_millis(20),
        first: Duration::from_millis(10),
        longest: Duration::from_millis(40),
        steady: Duration::from_millis(50),
    };

    fn wait_until(reached: impl Fn() -> bool) {
        for _ in 0..1000 {
            if reached() {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("it did not come");
    }

    #[test]
    fn a_speaker_that_goes_away_is_told_and_found_again() {
        let shared = Arc::new(SpeakerShared::default());
        let told: Arc<Mutex<Vec<bool>>> = Arc::default();
        let hears = told.clone();
        shared.watch(Arc::new(move |missing| hears.lock().unwrap().push(missing)));
        // There is a device, and the flag of the stream on it.
        let plugged_in = Arc::new(AtomicBool::new(true));
        let stream_failed: Arc<Mutex<Option<Arc<AtomicBool>>>> = Arc::default();
        let opens = Arc::new(AtomicUsize::new(0));

        let keeper = {
            let (shared, plugged_in) = (shared.clone(), plugged_in.clone());
            let (stream_failed, opens) = (stream_failed.clone(), opens.clone());
            std::thread::spawn(move || {
                keep_open(&shared.clone(), &PACE, |failed| {
                    opens.fetch_add(1, Ordering::SeqCst);
                    if !plugged_in.load(Ordering::SeqCst) {
                        return Err(PortError::unavailable("no speaker"));
                    }
                    *stream_failed.lock().unwrap() = Some(failed.clone());
                    // The device asks for samples until the stream fails.
                    let shared = shared.clone();
                    std::thread::spawn(move || {
                        while !failed.load(Ordering::SeqCst)
                            && !shared.finished.load(Ordering::SeqCst)
                        {
                            shared.device_asks();
                            std::thread::sleep(Duration::from_millis(2));
                        }
                    });
                    Ok(())
                });
            })
        };
        wait_until(|| opens.load(Ordering::SeqCst) == 1);
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(*told.lock().unwrap(), [false], "it works");

        plugged_in.store(false, Ordering::SeqCst);
        let failed = stream_failed.lock().unwrap().take().unwrap();
        failed.store(true, Ordering::SeqCst);
        wait_until(|| *told.lock().unwrap() == [false, true]);
        // An answer passes in silence, so nobody waits for its end.
        shared.queue_samples(vec![1; 1600]);
        wait_until(|| shared.queue.lock().unwrap().is_empty());
        let heard = shared.timeline.lock().unwrap().heard_at(Instant::now());
        assert_eq!(heard, 1600);

        plugged_in.store(true, Ordering::SeqCst);
        wait_until(|| *told.lock().unwrap() == [false, true, false]);
        shared.finished.store(true, Ordering::SeqCst);
        keeper.join().unwrap();
    }

    #[test]
    fn a_speaker_that_fails_at_once_every_time_is_no_speaker() {
        let shared = Arc::new(SpeakerShared::default());
        let keeper = {
            let shared = shared.clone();
            std::thread::spawn(move || {
                keep_open(&shared, &PACE, |failed| {
                    // It asks once, and fails a little later.
                    shared.device_asks();
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(10));
                        failed.store(true, Ordering::SeqCst);
                    });
                    Ok(())
                });
            })
        };
        wait_until(|| lock(&shared.missing).now);
        std::thread::sleep(Duration::from_millis(100));
        assert!(lock(&shared.missing).now, "it does not come and go");
        shared.finished.store(true, Ordering::SeqCst);
        keeper.join().unwrap();
    }

    #[test]
    fn a_stream_that_never_starts_is_no_speaker() {
        let shared = Arc::new(SpeakerShared::default());
        let opens = Arc::new(AtomicUsize::new(0));
        let keeper = {
            let (shared, opens) = (shared.clone(), opens.clone());
            std::thread::spawn(move || {
                keep_open(&shared, &PACE, |_| {
                    opens.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                });
            })
        };
        wait_until(|| opens.load(Ordering::SeqCst) >= 2);
        assert!(lock(&shared.missing).now);
        shared.finished.store(true, Ordering::SeqCst);
        keeper.join().unwrap();
    }
}
