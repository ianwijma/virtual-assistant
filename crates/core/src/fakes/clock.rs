use std::sync::Mutex;

use heem_protocol::ids::Timestamp;

use crate::ports::clock::Clock;

/// A [`Clock`] the test moves by hand.
pub struct FakeClock {
    state: Mutex<(i64, u64)>,
}

impl FakeClock {
    /// A clock that starts at the given time. The monotonic clock starts at 0.
    pub fn new(start: Timestamp) -> Self {
        Self {
            state: Mutex::new((start.0, 0)),
        }
    }

    /// Set the wall-clock time. The monotonic clock does not change.
    pub fn set(&self, time: Timestamp) {
        self.state.lock().unwrap().0 = time.0;
    }

    /// Move both clocks forward.
    pub fn advance(&self, ms: u64) {
        let mut state = self.state.lock().unwrap();
        state.0 += ms as i64;
        state.1 += ms;
    }
}

impl Clock for FakeClock {
    fn now(&self) -> Timestamp {
        Timestamp(self.state.lock().unwrap().0)
    }

    fn monotonic_ms(&self) -> u64 {
        self.state.lock().unwrap().1
    }
}
