use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use heem_bridge::relay::{DeviceCopyHost, DeviceCopyReply, SessionEvent, SessionId, SessionSender};
use heem_core::fakes::{FakeNetwork, ServerEnd};
use heem_core::notifications::schedule::FixedOffsetCalendar;
use heem_core::ports::network::{Frame, Network};
use heem_core::ports::storage::{KeptSignIn, OutboxStore, SignInStore};
use heem_protocol::device_copy::{DeviceTimerRingsRead, DeviceTimerSaved, DeviceTimersSounding};
use heem_protocol::ids::{Credential, LogId, PersonId, Seq, TimerId as WireTimerId};
use heem_protocol::sync::{Events, LogEvent};
use heem_protocol::timers::{
    TIMER_RANG, TIMER_RANG_AFTER_SNOOZE, TIMER_RANG_ON_DEVICE, TIMER_SET, TIMER_SNOOZED_ON_DEVICE,
    TIMER_STOPPED,
};
use heem_protocol::{Message, MessageId};
use serde_json::{Value, json};

use super::held_back::{GRACE_MS, HELD_AT_MOST_MS};
use super::*;
use crate::host::{HomeFiles, Host, Task};
use crate::storage::DeviceStore;

const CAL: FixedOffsetCalendar = FixedOffsetCalendar { offset_minutes: 0 };
const DAY: i64 = 86_400_000;
const HOUR: i64 = 3_600_000;
/// 7 December 2026, 07:00 UTC.
const MONDAY: i64 = 1_796_626_800_000;

/// A browser. The bool: this tab has the saved copy.
struct Browser(AtomicBool);

#[async_trait::async_trait]
impl Host for Browser {
    fn start_task(&self, task: Task) {
        tokio::spawn(task);
    }

    fn home_files(&self) -> Result<Option<Arc<dyn HomeFiles>>, PortError> {
        Ok(None)
    }

    fn recent_log_lines(&self) -> Vec<String> {
        Vec::new()
    }

    fn platform(&self) -> String {
        "test".to_owned()
    }

    fn confirms_notifications(&self) -> bool {
        true
    }

    fn copy_folds_timers(&self) -> bool {
        true
    }

    fn copy_rings_timers(&self) -> bool {
        true
    }

    async fn has_the_copy(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }

    async fn answer_system_clipboard(
        &self,
        _store: &DeviceStore,
        _message: &Envelope,
    ) -> Option<Result<Option<DeviceCopyReply>, PortError>> {
        None
    }
}

struct WebApp {
    _dir: tempfile::TempDir,
    store: Arc<DeviceStore>,
    browser: Arc<Browser>,
    copy: Arc<DeviceCopy>,
    /// Every list the page was told.
    told: Arc<Mutex<Vec<DeviceTimerRings>>>,
}

impl WebApp {
    /// Signed in as `d1`, with this timer or alarm set to ring on it.
    async fn with(timer: Value) -> Self {
        Self::on_a_place(timer, false).await
    }

    /// The same. In a full place each save is refused, and nothing is undone.
    async fn on_a_place(timer: Value, is_full: bool) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let mut store = DeviceStore::open(dir.path().join("device.sqlite")).unwrap();
        let sign_in = KeptSignIn {
            address: "wss://home.local:8443/connection".into(),
            server_key_fingerprint: None,
            credential: Credential("credential".into()),
        };
        store.keep_person_with_sign_in(Some(&PersonId("p1".into())));
        SignInStore::keep(&store, sign_in).await.unwrap();
        store
            .keep_signed_in_device(&DeviceId("d1".into()), 0)
            .unwrap();
        if is_full {
            store.refuse_saves();
        }
        let store = Arc::new(store);
        let browser = Arc::new(Browser(AtomicBool::new(true)));
        let copy = Arc::new(DeviceCopy::new(store.clone(), browser.clone()));
        let told: Arc<Mutex<Vec<DeviceTimerRings>>> = Arc::default();
        copy.timer_rings_notice().set({
            let told = told.clone();
            move |rings| told.lock().unwrap().push(rings)
        });
        let web_app = Self {
            _dir: dir,
            store,
            browser,
            copy,
            told,
        };
        let saved = web_app.save_event(1, TIMER_SET, timer).await;
        if is_full {
            // The events are written, and the position is not reached.
            let _ = ReadPositionStore::set(&*web_app.store, &LogId::Household, Seq(1)).await;
        } else {
            saved.unwrap();
        }
        web_app
    }

    async fn server_says(&self, seq: u64, kind: &str, data: Value) {
        self.save_event(seq, kind, data).await.unwrap();
    }

    async fn save_event(&self, seq: u64, kind: &str, data: Value) -> Result<(), PortError> {
        let event = LogEvent {
            seq: Seq(seq),
            kind: kind.into(),
            record_key: Some("timer:a".into()),
            by: None,
            at: Timestamp(0),
            data,
        };
        let events = Events {
            log: LogId::Household,
            events: vec![event],
        };
        self.copy.sync.on_events(events).await.map(drop)
    }

    /// Home signs the web app in on a new connection. Its end at home.
    async fn connect(&self) -> ServerEnd {
        let network = FakeNetwork::new();
        let connection = network.connect("wss://home.local").await.unwrap();
        let sender = SessionSender::for_test(Arc::from(connection));
        let session = sender.session();
        self.copy.on_session_event(&SessionEvent::Started(sender));
        self.copy.on_session_event(&SessionEvent::SignedIn(session));
        self.copy.sign_in_connected().await;
        network.take_server_end().unwrap()
    }

    /// Home answers this ping.
    fn home_answers(&self, ping: MessageId) {
        let mut pong = Envelope::new(MessageId(1), &Pong {}).unwrap();
        pong.re = Some(ping);
        self.copy.on_server_text(&pong.to_json().unwrap());
    }

    /// The page says that the occurrence of `a` sounds since this moment.
    async fn sounds(&self, due_at: i64, since: i64) {
        let sounding = DeviceTimersSounding {
            sounding_rings: vec![DeviceSoundingRing {
                timer_id: WireTimerId("a".into()),
                due_at: Timestamp(due_at),
                sounding_since: Timestamp(since),
            }],
        };
        assert!(self.ask(&sounding).await.is_none());
    }

    async fn ask<M: Message>(&self, message: &M) -> Option<DeviceCopyReply> {
        let message = Envelope::new(MessageId(1), message).unwrap();
        self.copy.answer(&message).await
    }

    /// One step, and the state and occurrence of the ring after it, if any.
    async fn step(&self, now: i64) -> Option<(DeviceTimerRingState, i64)> {
        self.copy.step_timer_rings(Timestamp(now), &CAL).await;
        let rings = self.copy.timer_rings_at(Timestamp(now), &CAL).unwrap();
        let rings = rings.rings;
        assert!(rings.len() < 2);
        rings.first().map(|ring| (ring.ring_state, ring.due_at.0))
    }

    /// The kinds of the changes that wait for the server, in their order.
    async fn waiting(&self) -> Vec<String> {
        let waiting = OutboxStore::waiting(&*self.store).await.unwrap();
        waiting.into_iter().map(|change| change.kind).collect()
    }

    fn next_due_at(&self) -> Option<i64> {
        self.store.load_timers().unwrap()[0]
            .next_due_at
            .map(|due| due.0)
    }
}

/// A timer due at 60 000.
fn eggs() -> Value {
    json!({
        "timer_id": "a", "kind": "timer", "label": "eggs", "set_on": "d1",
        "duration_ms": 60_000, "started_at": 0,
    })
}

/// An alarm at 07:00 every day, from [`MONDAY`] on.
fn work() -> Value {
    json!({
        "timer_id": "a", "kind": "alarm", "label": "work", "set_on": "d1", "minute_of_day": 420,
        "repeat_days": [
            "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday",
        ],
        "next_due_at": MONDAY,
    })
}

fn rang(due_at: i64, next_due_at: Option<i64>) -> Value {
    json!({
        "timer_id": "a", "due_at": due_at, "notification_id": "n1",
        "rang_at": due_at + REPORT_WAIT_MS, "next_due_at": next_due_at, "in_place_of": "d1",
    })
}

#[tokio::test]
async fn what_is_not_heard_writes_nothing_and_is_missed_after_the_wait() {
    let web_app = WebApp::with(eggs()).await;
    assert_eq!(web_app.step(59_999).await, None);
    assert_eq!(
        web_app.step(60_000).await,
        Some((DeviceTimerRingState::Due, 60_000))
    );
    // It sounded before it was due: that was another ring.
    web_app.sounds(60_000, 59_999).await;
    let last_due = 60_000 + MISSED_AFTER_MS;
    assert_eq!(
        web_app.step(last_due).await,
        Some((DeviceTimerRingState::Due, 60_000))
    );
    assert_eq!(
        web_app.step(last_due + 1).await,
        Some((DeviceTimerRingState::Missed, 60_000))
    );
    assert!(web_app.waiting().await.is_empty());

    // Told on a change only: that it is set, due and missed.
    let told = web_app.told.lock().unwrap().clone();
    assert_eq!(told.len(), 3);
    assert!(told.iter().all(|told| told.has_timer_to_ring));
    let ring = &told[1].rings[0];
    assert_eq!((ring.due_since, ring.rang_at), (Timestamp(60_000), None));
}

#[tokio::test]
async fn what_is_heard_is_rung_and_reported_once() {
    let web_app = WebApp::with(eggs()).await;
    web_app.step(60_000).await;
    web_app.sounds(60_000, 60_100).await;
    for now in [60_200, 61_200, 90_000] {
        assert_eq!(
            web_app.step(now).await,
            Some((DeviceTimerRingState::Ringing, 60_000))
        );
        assert_eq!(web_app.waiting().await, [TIMER_RANG_ON_DEVICE]);
    }
    let told = web_app.told.lock().unwrap().last().unwrap().clone();
    assert_eq!(told.rings[0].rang_at, Some(Timestamp(60_200)));
    assert!(!told.has_timer_to_ring);
    // The page can read the same.
    let reply = web_app.ask(&DeviceTimerRingsRead {}).await.unwrap();
    assert_eq!(reply.kind, DeviceTimerRings::TYPE);
    assert_eq!(reply.body, serde_json::to_value(&told).unwrap());
}

#[tokio::test]
async fn what_another_device_rang_leaves_the_list_and_never_rings_here() {
    let web_app = WebApp::with(eggs()).await;
    web_app.step(60_000).await;
    web_app.server_says(2, TIMER_RANG, rang(60_000, None)).await;
    assert_eq!(web_app.step(70_100).await, None);
    assert!(
        web_app
            .told
            .lock()
            .unwrap()
            .last()
            .unwrap()
            .rings
            .is_empty()
    );
    web_app.sounds(60_000, 71_000).await;
    assert_eq!(web_app.step(71_100).await, None);
    assert!(web_app.waiting().await.is_empty());
}

#[tokio::test]
async fn a_daily_alarm_that_was_missed_rings_once_and_then_at_its_next_time() {
    let web_app = WebApp::with(work()).await;
    web_app.step(MONDAY).await;
    // A day on it is due anew, and Monday is over.
    let tuesday = MONDAY + DAY;
    web_app.step(tuesday - 60_000).await;
    assert_eq!(
        web_app.step(tuesday).await,
        Some((DeviceTimerRingState::Due, tuesday))
    );
    // The clock is moved to 15:00. Without home it is held back for a while.
    let moved = tuesday + 8 * HOUR;
    assert_eq!(web_app.step(moved).await, None);
    let afternoon = moved + GRACE_MS;
    assert_eq!(
        web_app.step(afternoon).await,
        Some((DeviceTimerRingState::Missed, tuesday))
    );
    // The sound of Monday is not that of Tuesday.
    web_app.sounds(MONDAY, afternoon + 50).await;
    web_app.step(afternoon + 60).await;
    assert!(web_app.waiting().await.is_empty());
    web_app.sounds(tuesday, afternoon + 100).await;
    for now in [afternoon + 200, afternoon + 1_200] {
        assert_eq!(
            web_app.step(now).await,
            Some((DeviceTimerRingState::Ringing, tuesday))
        );
        assert_eq!(web_app.waiting().await, [TIMER_RANG_ON_DEVICE]);
    }
    let waiting = OutboxStore::waiting(&*web_app.store).await.unwrap();
    assert_eq!(waiting[0].data["due_at"], tuesday);
    let wednesday = MONDAY + 2 * DAY;
    assert_eq!(web_app.next_due_at(), Some(wednesday));
    // The sound of the one before is not that of the next.
    assert_eq!(
        web_app.step(wednesday).await,
        Some((DeviceTimerRingState::Due, wednesday))
    );
    // Rung elsewhere, the one before does not come back either.
    let thursday = Some(wednesday + DAY);
    web_app
        .server_says(2, TIMER_RANG, rang(wednesday, thursday))
        .await;
    assert_eq!(web_app.step(wednesday + 11_000).await, None);
}

/// The id of the next ping home gets. None: it gets nothing more.
async fn next_ping(home: &mut ServerEnd) -> Option<MessageId> {
    loop {
        let next = tokio::time::timeout(Duration::from_secs(5), home.recv());
        let Frame::Text(text) = next.await.expect("home hears something")? else {
            continue;
        };
        let message = Envelope::from_json(&text).unwrap();
        if message.is::<Ping>() {
            return Some(message.id);
        }
    }
}

#[tokio::test]
async fn what_fell_due_during_a_sleep_waits_until_the_copy_caught_up() {
    let morning = 2 * HOUR;
    for rang_elsewhere in [true, false] {
        let web_app = WebApp::with(eggs()).await;
        web_app.step(1_000).await;
        let mut home = web_app.connect().await;
        // It slept over the ring, and the connection looks open.
        web_app.sounds(60_000, morning).await;
        assert_eq!(web_app.step(morning).await, None);
        let ping = next_ping(&mut home).await.unwrap();
        // An answer to somebody else says nothing.
        web_app.home_answers(MessageId(ping.0 + 1));
        assert_eq!(web_app.step(morning + 100).await, None);
        if rang_elsewhere {
            web_app.server_says(2, TIMER_RANG, rang(60_000, None)).await;
        }
        web_app.home_answers(ping);
        let ring = web_app.step(morning + 200).await;
        if rang_elsewhere {
            assert_eq!(ring, None);
            assert!(web_app.waiting().await.is_empty());
            let told = web_app.told.lock().unwrap().clone();
            assert!(told.iter().all(|told| told.rings.is_empty()));
        } else {
            assert_eq!(ring, Some((DeviceTimerRingState::Ringing, 60_000)));
        }
    }
}

#[tokio::test]
async fn a_slow_home_keeps_its_connection_and_the_ring_waits_for_it() {
    let morning = 2 * HOUR;
    let web_app = WebApp::with(eggs()).await;
    web_app.step(1_000).await;
    let mut home = web_app.connect().await;
    web_app.step(morning).await;
    let ping = next_ping(&mut home).await.unwrap();
    // The backlog takes longer than the grace.
    for now in (morning..morning + HELD_AT_MOST_MS).step_by(3_000) {
        assert_eq!(web_app.step(now).await, None);
    }
    // It is asked once, and its connection is not ended, also not in a call.
    assert!(home.try_recv().is_none());
    assert!(
        lock(&web_app.copy.session)
            .as_ref()
            .is_some_and(SessionSender::is_open)
    );
    web_app.server_says(2, TIMER_RANG, rang(60_000, None)).await;
    web_app.home_answers(ping);
    assert_eq!(web_app.step(morning + HELD_AT_MOST_MS).await, None);

    // Without an answer the ring does not wait for minutes, and nobody is asked
    // for it any more.
    let web_app = WebApp::with(eggs()).await;
    let _home = web_app.connect().await;
    web_app.step(morning).await;
    let end = morning + HELD_AT_MOST_MS;
    assert_eq!(web_app.step(end - 1).await, None);
    let missed = Some((DeviceTimerRingState::Missed, 60_000));
    assert_eq!(web_app.step(end).await, missed);
    let mut held_back = lock(&web_app.copy.timer_rings.held_back);
    held_back.follow_sent(SessionId(2));
    assert_eq!(held_back.to_ask(SessionId(2), Timestamp(end)), None);
}

#[tokio::test]
async fn a_dead_connection_that_ended_leaves_time_for_the_next_one() {
    let morning = 2 * HOUR;
    let web_app = WebApp::with(eggs()).await;
    let _home = web_app.connect().await;
    web_app.step(morning).await;
    // The keep-alive found out.
    assert_eq!(web_app.step(morning + 20_000).await, None);
    let ended = SessionEvent::Ended(SessionId(1));
    web_app.copy.on_session_event(&ended);
    let end = morning + 20_000 + GRACE_MS;
    assert_eq!(web_app.step(end - 1).await, None);
    {
        // On the next one it is asked once the follow has gone out.
        let mut held_back = lock(&web_app.copy.timer_rings.held_back);
        let (next, now) = (SessionId(2), Timestamp(end - 1));
        assert_eq!(held_back.to_ask(next, now), None);
        held_back.follow_sent(next);
        assert!(held_back.to_ask(next, now).is_some());
    }
    let missed = Some((DeviceTimerRingState::Missed, 60_000));
    assert_eq!(web_app.step(end).await, missed);
    // Home that comes later does not take it back.
    let _home = web_app.connect().await;
    assert_eq!(web_app.step(end + 1_000).await, missed);
}

#[tokio::test]
async fn home_is_tried_at_once_while_a_ring_is_held_back_without_it() {
    let web_app = WebApp::with(eggs()).await;
    let tries = Arc::new(AtomicUsize::new(0));
    web_app.copy.home_wanted_notice().set({
        let tries = tries.clone();
        move |()| {
            tries.fetch_add(1, Ordering::SeqCst);
        }
    });
    // Nothing is due, then it slept, and the first try fails.
    for (now, wanted) in [(1_000, 0), (HOUR, 1), (HOUR + 3_000, 2)] {
        web_app.step(now).await;
        assert_eq!(tries.load(Ordering::SeqCst), wanted);
    }
    // Not while home is connected, nor once the ring is told.
    let _home = web_app.connect().await;
    web_app.step(HOUR + 4_000).await;
    let ended = SessionEvent::Ended(SessionId(1));
    web_app.copy.on_session_event(&ended);
    web_app.step(HOUR + 4_000 + GRACE_MS).await;
    assert_eq!(tries.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn without_home_it_rings_after_the_grace_and_a_slow_page_does_not_wait() {
    // The page was opened after it was due.
    let web_app = WebApp::with(eggs()).await;
    assert_eq!(web_app.step(HOUR).await, None);
    assert_eq!(web_app.step(HOUR + GRACE_MS - 1).await, None);
    web_app.sounds(60_000, HOUR).await;
    assert_eq!(
        web_app.step(HOUR + GRACE_MS).await,
        Some((DeviceTimerRingState::Ringing, 60_000))
    );

    // The browser lets it look once a minute: it does not wait for a minute more.
    let web_app = WebApp::with(eggs()).await;
    web_app.step(40_000).await;
    assert_eq!(
        web_app.step(100_000).await,
        Some((DeviceTimerRingState::Missed, 60_000))
    );

    // The same, on a connection that does not answer: the grace is not begun anew.
    let web_app = WebApp::with(eggs()).await;
    web_app.step(40_000).await;
    let _home = web_app.connect().await;
    assert_eq!(web_app.step(100_000).await, None);
    assert_eq!(
        web_app.step(160_000).await,
        Some((DeviceTimerRingState::Missed, 60_000))
    );
}

#[tokio::test]
async fn a_failed_save_holds_up_only_the_writes() {
    let web_app = WebApp::on_a_place(eggs(), true).await;
    // The fold is not stored.
    web_app.step(50_000).await;
    assert!(web_app.copy.timer_rings.writes_nothing(Timestamp(50_001)));
    web_app.step(60_000).await;
    let told = web_app.told.lock().unwrap().last().unwrap().clone();
    assert_eq!(told.rings[0].ring_state, DeviceTimerRingState::Due);
    // What the page says is written at once, and the next time not before the end.
    web_app.sounds(60_000, 60_100).await;
    web_app.step(60_200).await;
    assert!(web_app.copy.timer_rings.writes_nothing(Timestamp(90_199)));
    assert!(!web_app.copy.timer_rings.writes_nothing(Timestamp(90_200)));
}

#[tokio::test]
async fn an_event_that_changes_no_timer_is_a_write_too() {
    let mut web_app = WebApp::on_a_place(eggs(), true).await;
    web_app.step(1_000).await;
    *lock(&web_app.copy.timer_rings.save_failed_at) = None;
    web_app.step(2_000).await;
    // Nothing to fold: nothing is written.
    assert!(!web_app.copy.timer_rings.writes_nothing(Timestamp(2_000)));
    let _ = web_app.save_event(2, "note.made", json!({})).await;
    let _ = ReadPositionStore::set(&*web_app.store, &LogId::Household, Seq(2)).await;
    web_app.told = Arc::default();
    web_app.step(3_000).await;
    assert!(web_app.copy.timer_rings.writes_nothing(Timestamp(3_000)));
}

#[tokio::test]
async fn the_loop_wakes_for_a_ring_and_for_the_page_and_ends_with_the_store() {
    async fn until(web_app: &WebApp, state: DeviceTimerRingState) -> DeviceTimerRing {
        // Less than the longest wait: it does not come by chance.
        let told = tokio::time::timeout(Duration::from_millis(1_500), async {
            loop {
                let told = web_app.told.lock().unwrap().last().cloned();
                let ring = told.and_then(|told| told.rings.first().cloned());
                if let Some(ring) = ring.filter(|ring| ring.ring_state == state) {
                    return ring;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        });
        told.await.expect("the page is told in time")
    }

    let mut timer = eggs();
    timer["started_at"] = now().0.into();
    timer["duration_ms"] = 500.into();
    let web_app = WebApp::with(timer).await;
    let copy = web_app.copy.clone();
    let ringing = tokio::spawn(async move { copy.keep_ringing_timers().await });
    let due = until(&web_app, DeviceTimerRingState::Due).await;
    web_app.sounds(due.due_at.0, now().0).await;
    until(&web_app, DeviceTimerRingState::Ringing).await;

    web_app.store.close();
    web_app.copy.look_at_timer_rings();
    let ended = tokio::time::timeout(Duration::from_millis(1_500), ringing);
    ended.await.expect("the loop ends").unwrap();
}

#[tokio::test]
async fn a_daily_alarm_that_was_heard_rings_the_next_day() {
    let web_app = WebApp::with(work()).await;
    web_app.sounds(MONDAY, MONDAY + 100).await;
    web_app.step(MONDAY + 200).await;
    let tuesday = MONDAY + DAY;
    assert_eq!(web_app.next_due_at(), Some(tuesday));
    web_app.sounds(tuesday, tuesday + 100).await;
    assert_eq!(
        web_app.step(tuesday + 200).await,
        Some((DeviceTimerRingState::Ringing, tuesday))
    );
    assert_eq!(web_app.waiting().await.len(), 2);
}

#[tokio::test]
async fn the_end_of_a_snooze_is_written_and_reported_once_it_is_heard() {
    let web_app = WebApp::with(eggs()).await;
    web_app.sounds(60_000, 60_100).await;
    web_app.step(60_200).await;
    let (id, due_at) = (TimerId("a".into()), Timestamp(60_000));
    assert!(crate::snooze_timer(&web_app.store, &id, due_at, Timestamp(61_000)).unwrap());
    let end = 61_000 + SNOOZE_MS;
    assert_eq!(web_app.step(end - 1).await, None);
    let told = web_app.told.lock().unwrap().last().unwrap().clone();
    assert!(told.has_timer_to_ring);

    // The page still names the sound of before the snooze.
    assert_eq!(
        web_app.step(end).await,
        Some((DeviceTimerRingState::Due, 60_000))
    );
    assert_eq!(web_app.waiting().await.len(), 2);
    assert!(web_app.store.load_timers().unwrap()[0].snoozed.is_some());

    web_app.sounds(60_000, end + 100).await;
    for now in [end + 200, end + 1_200] {
        assert_eq!(
            web_app.step(now).await,
            Some((DeviceTimerRingState::Ringing, 60_000))
        );
    }
    assert_eq!(
        web_app.waiting().await,
        [
            TIMER_RANG_ON_DEVICE,
            TIMER_SNOOZED_ON_DEVICE,
            TIMER_RANG_AFTER_SNOOZE
        ]
    );
    let told = web_app.told.lock().unwrap().last().unwrap().clone();
    assert_eq!(told.rings[0].due_since, Timestamp(end));
}

#[tokio::test]
async fn a_press_on_what_was_not_heard_reports_the_ring_first() {
    let stop = DeviceTimerStop {
        timer_id: WireTimerId("a".into()),
        due_at: Timestamp(60_000),
    };
    let snooze = DeviceTimerSnooze {
        timer_id: WireTimerId("a".into()),
        due_at: Timestamp(60_000),
    };
    let saved = |reply: Option<DeviceCopyReply>| {
        let saved: DeviceTimerSaved = serde_json::from_value(reply.unwrap().body).unwrap();
        saved.saved
    };

    let web_app = WebApp::with(eggs()).await;
    web_app.step(70_000).await;
    assert!(saved(web_app.ask(&stop).await));
    assert_eq!(
        web_app.waiting().await,
        [TIMER_RANG_ON_DEVICE, TIMER_STOPPED]
    );
    assert_eq!(web_app.step(71_000).await, None);

    let web_app = WebApp::with(eggs()).await;
    web_app.step(70_000).await;
    assert!(saved(web_app.ask(&snooze).await));
    assert_eq!(
        web_app.waiting().await,
        [TIMER_RANG_ON_DEVICE, TIMER_SNOOZED_ON_DEVICE]
    );

    // Another tab has the copy: nothing is written.
    let web_app = WebApp::with(eggs()).await;
    web_app.step(70_000).await;
    web_app.browser.0.store(false, Ordering::SeqCst);
    assert!(!saved(web_app.ask(&stop).await));
    assert!(web_app.waiting().await.is_empty());
}

#[tokio::test]
async fn nothing_rings_once_home_removed_it_or_another_tab_has_the_copy() {
    let web_app = WebApp::with(eggs()).await;
    web_app.step(60_000).await;
    web_app.sounds(60_000, 60_100).await;
    web_app.store.mark_home_removed_device().unwrap();
    assert_eq!(web_app.step(60_200).await, None);
    // The page is told that nothing rings.
    assert_eq!(
        web_app.told.lock().unwrap().last(),
        Some(&DeviceTimerRings::default())
    );
    assert!(web_app.waiting().await.is_empty());

    let web_app = WebApp::with(eggs()).await;
    web_app.step(60_000).await;
    web_app.sounds(60_000, 60_100).await;
    let told = web_app.told.lock().unwrap().len();
    web_app.browser.0.store(false, Ordering::SeqCst);
    let end = web_app.copy.step_timer_rings(Timestamp(60_200), &CAL).await;
    assert_eq!(end, StepEnd::Over);
    assert!(web_app.waiting().await.is_empty());
    assert_eq!(web_app.told.lock().unwrap().len(), told);

    // A closed store, as when another person signs in.
    web_app.store.close();
    let end = web_app.copy.step_timer_rings(Timestamp(60_300), &CAL).await;
    assert_eq!(end, StepEnd::Over);
}
