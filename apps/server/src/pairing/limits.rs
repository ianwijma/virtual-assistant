//! How often sign-in codes may be asked for, and codes tried, across connections.
//!
//! Counted per place on the network (see [`Place`]), and for some things for all
//! places together. A device that is signed in, and the one-time link of the admin
//! panel, are never counted here: nobody on the network can shut those out.
//!
//! Kept in memory, forgotten on restart: a restart gives everyone a fresh
//! allowance, which nobody outside can cause. How often one code was tried in all
//! is in the database, with the code.

use std::collections::{HashMap, VecDeque};
use std::hash::Hash;
use std::net::{IpAddr, Ipv6Addr};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use heem_core::ports::clock::Clock;

const MINUTE_MS: u64 = 60 * 1000;
const HOUR_MS: u64 = 60 * MINUTE_MS;

/// Codes asked for one address from one place.
const ASKS_PER_PLACE_AND_EMAIL: Limit = Limit::new(10, HOUR_MS);

/// Codes asked for one address from everywhere together.
const ASKS_PER_EMAIL: Limit = Limit::new(30, HOUR_MS);

/// Codes asked from one place, for any address: a family behind one address fits.
const ASKS_PER_PLACE: Limit = Limit::new(40, HOUR_MS);

/// Wrong codes for one address from one place: as many as a code used to allow.
const WRONG_PER_PLACE_AND_EMAIL: Limit = Limit::new(5, 10 * MINUTE_MS);

/// Wrong codes from one place, sign-in codes and invite codes together.
const WRONG_PER_PLACE: Limit = Limit::new(10, 10 * MINUTE_MS);

/// Wrong invite codes from everywhere together. A household device can still ask
/// to join without an invite.
const WRONG_INVITES: Limit = Limit::new(100, HOUR_MS);

/// How many places or addresses one count remembers. Past it the one that was
/// quiet the longest is forgotten.
const MAX_KEYS: usize = 10_000;

/// The longest address that is told apart (the limit of an email address).
const MAX_EMAIL_LEN: usize = 254;

/// Where a connection comes from: an IPv4 address, or an IPv6 network of 64 bits,
/// since one computer has many addresses in it. Behind a proxy everyone is one
/// place: a header that names another address is not believed, as anybody can send it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Place(IpAddr);

impl Place {
    /// The place of a connection's address.
    pub fn of(address: IpAddr) -> Self {
        Self(match address.to_canonical() {
            IpAddr::V4(address) => IpAddr::V4(address),
            IpAddr::V6(address) => {
                let network = u128::from(address) & !u128::from(u64::MAX);
                IpAddr::V6(Ipv6Addr::from(network))
            }
        })
    }
}

/// So many in so much time.
#[derive(Clone, Copy)]
struct Limit {
    count: usize,
    window_ms: u64,
}

impl Limit {
    const fn new(count: usize, window_ms: u64) -> Self {
        Self { count, window_ms }
    }
}

/// When something happened, for each key, no longer ago than the limit's time.
struct Counts<K> {
    limit: Limit,
    times: HashMap<K, VecDeque<u64>>,
}

impl<K: Clone + Eq + Hash> Counts<K> {
    fn new(limit: Limit) -> Self {
        Self {
            limit,
            times: HashMap::new(),
        }
    }

    fn is_full(&self, key: &K, now: u64) -> bool {
        self.times.get(key).is_some_and(|times| {
            let recent = times
                .iter()
                .filter(|at| now.saturating_sub(**at) < self.limit.window_ms);
            recent.count() >= self.limit.count
        })
    }

    fn add(&mut self, key: K, now: u64) {
        if self.times.len() >= MAX_KEYS && !self.times.contains_key(&key) {
            self.make_room(now);
        }
        let times = self.times.entry(key).or_default();
        times.push_back(now);
        while times.len() > self.limit.count {
            times.pop_front();
        }
    }

    fn make_room(&mut self, now: u64) {
        let window_ms = self.limit.window_ms;
        self.times.retain(|_, times| {
            times
                .back()
                .is_some_and(|at| now.saturating_sub(*at) < window_ms)
        });
        if self.times.len() >= MAX_KEYS
            && let Some(quietest) = self
                .times
                .iter()
                .min_by_key(|(_, times)| times.back().copied())
                .map(|(key, _)| key.clone())
        {
            self.times.remove(&quietest);
        }
    }

    /// Take the newest one back.
    fn take_back(&mut self, key: &K) {
        if let Some(times) = self.times.get_mut(key) {
            times.pop_back();
        }
    }
}

struct Kept {
    asks_per_place_and_email: Counts<(Place, String)>,
    asks_per_email: Counts<String>,
    asks_per_place: Counts<Place>,
    wrong_per_place_and_email: Counts<(Place, String)>,
    wrong_per_place: Counts<Place>,
    wrong_invites: Counts<()>,
}

/// The limits on signing in, across connections. The addresses must already be
/// normalized. A known and an unknown address are counted alike, so a refusal
/// tells nothing about the address.
pub struct SignInLimits {
    clock: Arc<dyn Clock>,
    kept: Mutex<Kept>,
}

impl SignInLimits {
    /// Nothing was asked or tried yet.
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            clock,
            kept: Mutex::new(Kept {
                asks_per_place_and_email: Counts::new(ASKS_PER_PLACE_AND_EMAIL),
                asks_per_email: Counts::new(ASKS_PER_EMAIL),
                asks_per_place: Counts::new(ASKS_PER_PLACE),
                wrong_per_place_and_email: Counts::new(WRONG_PER_PLACE_AND_EMAIL),
                wrong_per_place: Counts::new(WRONG_PER_PLACE),
                wrong_invites: Counts::new(WRONG_INVITES),
            }),
        }
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Count one ask for a code. `false` when there were too many: then it is not
    /// counted, and no code may be sent.
    pub fn ask_code(&self, place: Place, email: &str) -> bool {
        let now = self.clock.monotonic_ms();
        let email = email_key(email);
        let mut kept = self.kept();
        let key = (place, email.clone());
        if kept.asks_per_place_and_email.is_full(&key, now)
            || kept.asks_per_email.is_full(&email, now)
            || kept.asks_per_place.is_full(&place, now)
        {
            return false;
        }
        kept.asks_per_place_and_email.add(key, now);
        kept.asks_per_email.add(email, now);
        kept.asks_per_place.add(place, now);
        true
    }

    /// Count one ask for a code of Google, together with the mailed codes of this place.
    /// There is no address yet to count.
    pub fn ask_google(&self, place: Place) -> bool {
        let now = self.clock.monotonic_ms();
        let mut kept = self.kept();
        if kept.asks_per_place.is_full(&place, now) {
            return false;
        }
        kept.asks_per_place.add(place, now);
        true
    }

    /// The code that was just asked for could not be mailed: it does not count.
    pub fn code_was_not_sent(&self, place: Place, email: &str) {
        let email = email_key(email);
        let mut kept = self.kept();
        kept.asks_per_email.take_back(&email);
        kept.asks_per_place.take_back(&place);
        kept.asks_per_place_and_email.take_back(&(place, email));
    }

    /// Whether a sign-in code for this address may be tried from this place now.
    pub fn may_try_code(&self, place: Place, email: &str) -> bool {
        let now = self.clock.monotonic_ms();
        let kept = self.kept();
        !kept.wrong_per_place.is_full(&place, now)
            && !kept
                .wrong_per_place_and_email
                .is_full(&(place, email_key(email)), now)
    }

    /// Count a wrong sign-in code.
    pub fn wrong_code(&self, place: Place, email: &str) {
        let now = self.clock.monotonic_ms();
        let mut kept = self.kept();
        kept.wrong_per_place.add(place, now);
        kept.wrong_per_place_and_email
            .add((place, email_key(email)), now);
    }

    /// Whether an invite code may be tried from this place now.
    pub fn may_try_invite(&self, place: Place) -> bool {
        let now = self.clock.monotonic_ms();
        let kept = self.kept();
        !kept.wrong_per_place.is_full(&place, now) && !kept.wrong_invites.is_full(&(), now)
    }

    /// Count a wrong invite code.
    pub fn wrong_invite(&self, place: Place) {
        let now = self.clock.monotonic_ms();
        let mut kept = self.kept();
        kept.wrong_per_place.add(place, now);
        kept.wrong_invites.add((), now);
    }
}

/// The address as it is counted. One that is too long to exist counts as any
/// other such address, so a long text is never kept.
fn email_key(email: &str) -> String {
    if email.len() > MAX_EMAIL_LEN {
        String::new()
    } else {
        email.to_string()
    }
}

#[cfg(test)]
mod tests {
    use heem_core::fakes::FakeClock;
    use heem_protocol::ids::Timestamp;

    use super::*;

    const OWNER: &str = "owner@example.org";

    fn limits() -> (Arc<FakeClock>, SignInLimits) {
        let clock = Arc::new(FakeClock::new(Timestamp(1_000)));
        (clock.clone(), SignInLimits::new(clock))
    }

    fn place(address: &str) -> Place {
        Place::of(address.parse().unwrap())
    }

    #[test]
    fn one_computer_is_one_place() {
        assert_eq!(place("::ffff:192.168.1.5"), place("192.168.1.5"));
        assert_ne!(place("192.168.1.5"), place("192.168.1.6"));
        assert_eq!(place("2001:db8:1:2::5"), place("2001:db8:1:2:ffff::9"));
        assert_ne!(place("2001:db8:1:2::5"), place("2001:db8:1:3::5"));
    }

    #[test]
    fn a_stranger_who_asks_for_codes_does_not_stop_the_owner() {
        let (clock, limits) = limits();
        let (stranger, home) = (place("192.168.1.66"), place("192.168.1.5"));
        for _ in 0..10 {
            assert!(limits.ask_code(stranger, OWNER));
        }
        assert!(!limits.ask_code(stranger, OWNER));
        assert!(limits.ask_code(home, OWNER));
        clock.advance(HOUR_MS);
        assert!(limits.ask_code(stranger, OWNER));
    }

    #[test]
    fn many_places_together_get_so_many_codes_for_one_address() {
        let (_, limits) = limits();
        for host in 0..30 {
            assert!(limits.ask_code(place(&format!("10.0.0.{host}")), OWNER));
        }
        assert!(!limits.ask_code(place("10.0.1.1"), OWNER));
        assert!(limits.ask_code(place("10.0.1.1"), "else@example.org"));
    }

    #[test]
    fn a_code_that_was_not_sent_does_not_count() {
        let (_, limits) = limits();
        let home = place("192.168.1.5");
        for _ in 0..50 {
            assert!(limits.ask_code(home, OWNER));
            limits.code_was_not_sent(home, OWNER);
        }
    }

    #[test]
    fn wrong_codes_make_only_that_place_wait() {
        let (clock, limits) = limits();
        let (stranger, home) = (place("192.168.1.66"), place("192.168.1.5"));
        for _ in 0..5 {
            assert!(limits.may_try_code(stranger, OWNER));
            limits.wrong_code(stranger, OWNER);
        }
        assert!(!limits.may_try_code(stranger, OWNER));
        assert!(limits.may_try_code(home, OWNER));
        // Another address and an invite share what is left of the ten.
        for _ in 0..5 {
            assert!(limits.may_try_invite(stranger));
            limits.wrong_invite(stranger);
        }
        assert!(!limits.may_try_invite(stranger));
        assert!(!limits.may_try_code(stranger, "else@example.org"));
        assert!(limits.may_try_invite(home));
        clock.advance(10 * MINUTE_MS);
        assert!(limits.may_try_code(stranger, OWNER));
    }

    #[test]
    fn invites_have_a_limit_for_all_places_that_leaves_codes_alone() {
        let (_, limits) = limits();
        for host in 0..100 {
            limits.wrong_invite(place(&format!("10.0.0.{host}")));
        }
        let home = place("192.168.1.5");
        assert!(!limits.may_try_invite(home));
        assert!(limits.may_try_code(home, OWNER));
    }

    #[test]
    fn a_count_forgets_the_quietest_when_it_is_full() {
        let mut counts = Counts::new(Limit::new(1, HOUR_MS));
        for key in 0..=MAX_KEYS {
            counts.add(key, key as u64);
        }
        assert_eq!(counts.times.len(), MAX_KEYS);
        assert!(!counts.is_full(&0, MAX_KEYS as u64));
        assert!(counts.is_full(&MAX_KEYS, MAX_KEYS as u64));
    }
}
