//! What the page asks of the device's own copy of the household's data
//! (`device_copy.*`), answered from the device store, also while offline.
//!
//! - Settings are read from `device_setting_values`, which the store fills as
//!   it saves synced `setting.changed` events. The latest event of a record is
//!   the value, and its `seq` is the record's version. A save is a
//!   batch of `setting.changed` changes in the outbox, each with its own change
//!   id. A change stays in the outbox until the server settles it. The save
//!   waits up to 15 s for the server's push results, which the relay hands over
//!   once its sync has settled the outbox (`sync_handled`); a change not
//!   settled by then is `Waiting`, and when a later push result settles it the
//!   page gets `device_copy.settings_changed`, also for a refused change of an
//!   earlier run (its owner and key come from the refused pair of the relay).
//!   Saved events that touch settings give the page a notice too, once they are
//!   readable. The settings read also returns the changes still in the outbox.
//! - Lists are folded from the saved list events into the device's list tables
//!   (after a sync, and before a read), and read from there.
//! - Timers are read from the device's timer tables. What rings the timers fills
//!   them; in a web app the copy does so itself, after a sync, at the start and
//!   before a read, and rings them too (`timer_rings`). A read the store cannot
//!   answer gets `device_copy.read_failed`.
//! - People: on every sign-in, and on every read while connected, the core asks
//!   the server for the household's people (`people.household_read`) and keeps
//!   the answer in memory; only the answer to the read that waits wakes it.
//!   Until then the list is the device's own person alone. Forgetting the
//!   sign-in drops the list.
//! - A photo is kept in `person_photos` (the image is a private file in the
//!   data folder). Offline it is answered from there at once. Connected, it is
//!   fetched from the server; a kept photo waits for that only a short while,
//!   and a 404 removes the kept one. A fetch of a sign-in that ended meanwhile
//!   is dropped. A store error is `device_copy.read_failed`.
//! - Identity: the device, the person and the assistant it kept from its last
//!   sign-in, answered offline.
//! - Notices to the page (timers, settings, a stored figure package) are set
//!   late by the host, once the page's way in exists.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use futures::FutureExt;
use futures::channel::oneshot;
use futures::future::{Either, select};
use futures_timer::Delay;
use heem_bridge::relay::{DeviceCopyHost, DeviceCopyReply, SessionEvent, SessionSender};
use heem_core::figures::port::{AssistantFigureStore, FigurePackageStore};
use heem_core::layouts::Layouts;
use heem_core::lists::events::{LIST_EVENT_PREFIX, LIST_MOVED_OUT};
use heem_core::notifications::schedule::LocalCalendar;
use heem_core::ports::storage::{OutboxStore, ReadPositionStore};
use heem_core::ports::{PortError, SendOutsideWasm, SyncOutsideWasm};
use heem_core::settings::{self, SETTING_CHANGED, SettingChanged};
use heem_core::sync::SyncClient;
use heem_core::timers::device::{DeviceTimer, DeviceTimerStore};
use heem_protocol::admin::SettingOwner;
use heem_protocol::clipboard::{
    CLIPBOARD_EVENT_PREFIX, CLIPBOARD_SENT, ClipboardItemId, ClipboardSent,
};
use heem_protocol::device_copy::{
    DeviceCopyReadFailed, DeviceEndedSharesSeen, DeviceFigurePackage, DeviceFigurePackageRead,
    DeviceIdentity, DeviceIdentityRead, DeviceLayout, DeviceLayoutRead, DeviceListsRead,
    DeviceNotifications, DeviceNotificationsRead, DevicePeople, DevicePeopleRead, DevicePerson,
    DevicePersonPhoto, DevicePersonPhotoRead, DeviceRefusedChangeDismiss,
    DeviceRefusedChangeSettled, DeviceRefusedChangeUseMine, DeviceRoomLightReadingSave,
    DeviceRoomLightReadings, DeviceRoomLightReadingsRead, DeviceSettingChange, DeviceSettingResult,
    DeviceSettingSaveOutcome, DeviceSettingValue, DeviceSettings, DeviceSettingsRead,
    DeviceSettingsSave, DeviceSettingsSaved, DeviceSyncState, DeviceSyncStateRead,
    DeviceTimerRings, DeviceTimerRingsRead, DeviceTimers, DeviceTimersRead, DeviceTimersSounding,
    DeviceWaitingChange, DeviceWallpaper, DeviceWallpaperPictureBytes, DeviceWallpaperPictureRead,
    DeviceWallpaperRead,
};
use heem_protocol::feedback::DeviceFeedbackFile;
use heem_protocol::ids::{
    AssistantId, ChangeId, DeviceId, LogId, PersonId, PictureId, Seq, Timestamp, Version,
};
use heem_protocol::layouts::LayoutUpdate;
use heem_protocol::notifications::{
    DeliveryId, NotificationChanged, NotificationDelivered, NotificationRemoved,
    NotificationsConfirmed, NotificationsReceived,
};
use heem_protocol::people::{HouseholdMember, HouseholdPeople, HouseholdPeopleRead};
use heem_protocol::session::Welcome;
use heem_protocol::signin::Granted;
use heem_protocol::sync::{
    Change, Events, Followed, LogEvent, NOT_ALLOWED, PushResult, RefusedChange, SHARE_ENDED,
    SHARE_EVENT_PREFIX,
};
use heem_protocol::timers::{HouseholdTimer, TimerSet};
use heem_protocol::{Envelope, Message, MessageId};

use crate::clipboard;
use crate::device_list_writes;
use crate::device_lists;
use crate::device_refused_changes;
use crate::device_timer_writes;
use crate::host::{Host, Task};
use crate::once_stored;
use crate::storage::signed_in_device::SignedInGeneration;
use crate::storage::{DeviceStore, now};
use crate::system_calendar::household_calendar;
use crate::timer_fold::fold_timer_events;

/// The cards about the voice that were closed.
mod closed_cards;
/// Filing a bug report or a suggestion.
mod feedback;
/// The answers of a device that home removed.
mod home_removed;
/// When the copy was last up to date.
mod last_up_to_date;
use last_up_to_date::LastUpToDate;
/// What a web app rings, from what its page says is heard.
mod timer_rings;
/// The registration of a household device that waits for an admin.
mod waiting_registration;

/// The wallpaper gallery assigned to this device.
mod wallpaper;
/// When a web app hears the wake word.
mod web_app_listening;
use wallpaper as device_wallpaper;

/// How long a save waits for the server's answer. After it the change is
/// `Waiting`: it stays in the outbox and is sent when the server can be reached.
const SAVE_WAIT: Duration = Duration::from_secs(15);

/// How often the time of the saved copy is kept while it follows home.
const UP_TO_DATE_KEEP_EVERY: Duration = Duration::from_secs(60);

/// An item sent to this device is announced only when it was sent this recently, in
/// milliseconds.
const ARRIVAL_FRESH_MS: i64 = 120_000;

/// How long a read of the people waits for the server's answer.
const PEOPLE_WAIT: Duration = Duration::from_secs(3);

/// How long a read of a photo that is kept waits for the server's fresh one.
const PHOTO_REFRESH_WAIT: Duration = Duration::from_secs(3);

/// How many answers about the people are remembered, so an answer that came
/// before its read began to wait still wakes it.
const PEOPLE_REPLIES_KEPT: usize = 16;

/// The reads of the people that wait for their answer, and the answers that
/// came, each by the id of the request it answers.
#[derive(Default)]
struct PeopleWaiting {
    waiters: Vec<(MessageId, oneshot::Sender<()>)>,
    replied: VecDeque<MessageId>,
}

/// What a change id of a setting starts with.
pub(crate) const SETTING_CHANGE_PREFIX: &str = "setting-";

/// What the host does on a [`TimersNotice`].
pub trait TellTimers: Fn() + SendOutsideWasm + SyncOutsideWasm + 'static {}
impl<F: Fn() + SendOutsideWasm + SyncOutsideWasm + 'static> TellTimers for F {}

/// What the host does on a [`Notice`].
pub trait Tell<T>: Fn(T) + SendOutsideWasm + SyncOutsideWasm + 'static {}
impl<T, F: Fn(T) + SendOutsideWasm + SyncOutsideWasm + 'static> Tell<T> for F {}

/// Tells the page that the timers changed. The host sets what it does once the
/// page's way in exists; until then a notice goes nowhere.
#[derive(Default)]
pub struct TimersNotice(Mutex<Option<Arc<dyn TellTimers>>>);

impl TimersNotice {
    /// What to do on a notice.
    pub fn set(&self, tell: impl TellTimers) {
        *lock(&self.0) = Some(Arc::new(tell));
    }

    /// Tell the page, when it can be told.
    pub fn fire(&self) {
        let tell = lock(&self.0).clone();
        if let Some(tell) = tell {
            tell();
        }
    }
}

/// Tells the page something that carries a value. Set late, like
/// [`TimersNotice`].
pub struct Notice<T>(Mutex<Option<Arc<dyn Tell<T>>>>);

impl<T> Default for Notice<T> {
    fn default() -> Self {
        Self(Mutex::new(None))
    }
}

impl<T> Notice<T> {
    /// What to do on a notice.
    pub fn set(&self, tell: impl Tell<T>) {
        *lock(&self.0) = Some(Arc::new(tell));
    }

    /// Tell the page, when it can be told.
    pub fn fire(&self, value: T) {
        let tell = lock(&self.0).clone();
        if let Some(tell) = tell {
            tell(value);
        }
    }
}

/// A setting change that has not been settled by the server yet.
struct WaitingChange {
    owner: SettingOwner,
    setting_key: String,
    /// Where a save that still waits is told. Taken when the save stops waiting.
    answer: Option<oneshot::Sender<DeviceSettingSaveOutcome>>,
}

fn lock<T>(state: &Mutex<T>) -> MutexGuard<'_, T> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

/// The sign-in and the assigned gallery the background picture work is for,
/// with the pictures being fetched. A download is kept only while it still
/// matches this.
#[derive(Default)]
struct WallpaperWanted {
    generation: Option<SignedInGeneration>,
    gallery_id: String,
    picture_ids: Vec<String>,
    /// The pictures a background download is working on.
    fetching: Vec<String>,
    /// Counts the authenticated connections. A download started on an earlier
    /// connection is stale: its mark does not hold back a retry.
    connection: u64,
}

impl WallpaperWanted {
    fn wants(&self, generation: Option<&SignedInGeneration>, gallery_id: &str, id: &str) -> bool {
        self.generation.as_ref() == generation
            && self.gallery_id == gallery_id
            && self.picture_ids.iter().any(|wanted| wanted == id)
    }
}

/// The pictures a reconcile found missing, and what they are fetched for.
struct WallpaperFetchPlan {
    generation: Option<SignedInGeneration>,
    gallery_id: String,
    missing: Vec<String>,
    /// The connection the downloads belong to.
    connection: u64,
}

/// The device's copy as the page reads it.
pub struct DeviceCopy {
    store: Arc<DeviceStore>,
    sync: SyncClient,
    host: Arc<dyn Host>,
    /// Setting changes the server has not settled, by their change id.
    waiting: Mutex<HashMap<ChangeId, WaitingChange>>,
    /// The person this device belongs to, once the server has said so.
    own_person: Mutex<Option<PersonId>>,
    /// The people of the household, once the server has told them.
    household: Mutex<Option<Vec<HouseholdMember>>>,
    /// Page reads that wait for the household's answer.
    people_waiting: Mutex<PeopleWaiting>,
    /// The ready connection, to ask the server for the people on.
    session: Mutex<Option<SessionSender>>,
    /// How long a save waits for the server; [`SAVE_WAIT`] but in tests.
    save_wait: Duration,
    /// The sender of the waiting reports, and the page's waits for an answer.
    feedback: Arc<Mutex<feedback::Feedback>>,
    timers_notice: Arc<TimersNotice>,
    settings_notice: Arc<Notice<Vec<DeviceSettingResult>>>,
    figure_notice: Arc<Notice<AssistantId>>,
    /// The layouts of our screens: bundled, and newer ones from the server
    /// (kept in the device store).
    layouts: Layouts,
    layouts_notice: Arc<Notice<String>>,
    lists_notice: Arc<Notice<()>>,
    /// The people of the household changed.
    people_notice: Arc<Notice<()>>,
    /// The outbox got or lost a change, or the connection ended.
    sync_state_notice: Arc<Notice<()>>,
    /// When the copy was last up to date.
    last_up_to_date: Mutex<LastUpToDate>,
    /// The assigned wallpaper gallery, or a picture of it, changed.
    wallpaper_notice: Arc<Notice<()>>,
    /// The gallery the background picture work is for.
    wallpaper_wanted: Arc<Mutex<WallpaperWanted>>,
    /// An item another device sent here: the item, and the device it came from.
    clipboard_notice: Arc<Notice<(ClipboardItemId, DeviceId)>>,
    /// Home said that it does not know this device any more.
    home_removed_notice: Arc<Notice<()>>,
    /// The same, before the store keeps it.
    removal_ahead_notice: Arc<Notice<()>>,
    /// Home signed this device in, and that is kept.
    signed_in_notice: Arc<Notice<()>>,
    /// Held while the person's choice for a refused change is carried out.
    refused_choice: futures::lock::Mutex<()>,
    /// Held while the copy folds the timers: two folds at once would take the
    /// same events in.
    timer_fold: futures::lock::Mutex<()>,
    /// The rings of a host whose copy rings the timers.
    timer_rings: timer_rings::TimerRings,
    /// What rings on this device changed.
    timer_rings_notice: Arc<Notice<DeviceTimerRings>>,
    /// Home is needed now, and there is no connection.
    home_wanted_notice: Arc<Notice<()>>,
    /// Whether failed saves made the pages read again just now.
    read_again: Mutex<ReadAgain>,
    /// [`READ_AGAIN_WAIT`] but in tests.
    read_again_wait: Duration,
}

/// How long after a notice to read again the next one goes at the soonest.
const READ_AGAIN_WAIT: Duration = Duration::from_secs(5);

/// Where [`DeviceCopy::tell_to_read_again`] is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ReadAgain {
    /// The next failed save is told at once.
    Quiet,
    /// The pages were told less than [`READ_AGAIN_WAIT`] ago.
    Told,
    /// The same, and a save failed since: that is told at the end of the wait.
    FailedSince,
    /// That was told less than [`READ_AGAIN_WAIT`] ago. A save that fails now
    /// is not told.
    ToldLate,
}

impl DeviceCopy {
    pub fn new(store: Arc<DeviceStore>, host: Arc<dyn Host>) -> Self {
        let layouts = Layouts::new(store.clone());
        let sync_state_notice = Arc::new(Notice::default());
        store.observe_outbox({
            let notice: Arc<Notice<()>> = sync_state_notice.clone();
            move || notice.fire(())
        });
        Self {
            sync_state_notice,
            last_up_to_date: Mutex::default(),
            sync: SyncClient::new(store.sync_stores()),
            store,
            host,
            waiting: Mutex::new(HashMap::new()),
            own_person: Mutex::new(None),
            household: Mutex::new(None),
            people_waiting: Mutex::new(PeopleWaiting::default()),
            session: Mutex::new(None),
            save_wait: SAVE_WAIT,
            feedback: Arc::default(),
            timers_notice: Arc::new(TimersNotice::default()),
            settings_notice: Arc::new(Notice::default()),
            figure_notice: Arc::new(Notice::default()),
            layouts,
            layouts_notice: Arc::new(Notice::default()),
            lists_notice: Arc::new(Notice::default()),
            people_notice: Arc::new(Notice::default()),
            wallpaper_notice: Arc::new(Notice::default()),
            wallpaper_wanted: Arc::default(),
            clipboard_notice: Arc::new(Notice::default()),
            home_removed_notice: Arc::new(Notice::default()),
            removal_ahead_notice: Arc::new(Notice::default()),
            signed_in_notice: Arc::new(Notice::default()),
            refused_choice: futures::lock::Mutex::new(()),
            timer_fold: futures::lock::Mutex::new(()),
            timer_rings: timer_rings::TimerRings::default(),
            timer_rings_notice: Arc::new(Notice::default()),
            home_wanted_notice: Arc::new(Notice::default()),
            read_again: Mutex::new(ReadAgain::Quiet),
            read_again_wait: READ_AGAIN_WAIT,
        }
    }

    /// A save failed and what it wrote is undone, but the pages may have read
    /// it already: tell them to read everything again. Failures within
    /// [`READ_AGAIN_WAIT`] after that are told together at the end of it.
    ///
    /// A read can write, so in a full place each notice makes new failures. It
    /// ends because those after the late notice are not told: one failure
    /// from outside gives two notices at most.
    pub fn tell_to_read_again(self: &Arc<Self>) {
        {
            let mut read_again = lock(&self.read_again);
            match *read_again {
                ReadAgain::Quiet => *read_again = ReadAgain::Told,
                ReadAgain::Told => {
                    *read_again = ReadAgain::FailedSince;
                    return;
                }
                ReadAgain::FailedSince | ReadAgain::ToldLate => return,
            }
        }
        self.fire_all_notices();
        let copy = self.clone();
        self.host.start_task(Box::pin(async move {
            Delay::new(copy.read_again_wait).await;
            let failed_since = {
                let mut read_again = lock(&copy.read_again);
                let failed_since = *read_again == ReadAgain::FailedSince;
                *read_again = if failed_since {
                    ReadAgain::ToldLate
                } else {
                    ReadAgain::Quiet
                };
                failed_since
            };
            if failed_since {
                copy.fire_all_notices();
                Delay::new(copy.read_again_wait).await;
                *lock(&copy.read_again) = ReadAgain::Quiet;
            }
        }));
    }

    /// Make the pages read everything again.
    fn fire_all_notices(&self) {
        self.lists_notice.fire(());
        self.timers_notice.fire();
        self.settings_notice.fire(Vec::new());
        self.sync_state_notice.fire(());
        self.people_notice.fire(());
        self.wallpaper_notice.fire(());
        for layout in self.layouts.held_message().layouts {
            self.layouts_notice.fire(layout.screen);
        }
        for figure in self.store.assistant_figures() {
            self.figure_notice.fire(figure.assistant_id);
        }
    }

    /// Run `then` once everything written so far is really stored, or could not
    /// be. On a disk it runs before this returns.
    fn once_saved(&self, then: impl FnOnce(Result<(), PortError>) + SendOutsideWasm + 'static) {
        let store = self.store.clone();
        self.run(Box::pin(async move { then(store.saved().await) }));
    }

    /// Run this task: before this returns when it has nothing to wait for, as
    /// on a disk, and else on its own.
    fn run(&self, mut task: Task) {
        if (&mut task).now_or_never().is_none() {
            self.host.start_task(task);
        }
    }

    /// Fire `notice` once what was written before it is really stored. It goes
    /// also when that failed: the page then reads what stands.
    fn tell_once_saved<T: SendOutsideWasm + 'static>(&self, notice: &Arc<Notice<T>>, value: T) {
        let notice = notice.clone();
        self.once_saved(move |saved| {
            if let Err(error) = saved {
                eprintln!("heem: what the page is told of was not kept: {error}");
            }
            notice.fire(value);
        });
    }

    /// The notice fired when another device sent a clipboard item to this one.
    pub fn clipboard_notice(&self) -> Arc<Notice<(ClipboardItemId, DeviceId)>> {
        self.clipboard_notice.clone()
    }

    /// The notice fired once when home does not know this device any more.
    pub fn home_removed_notice(&self) -> Arc<Notice<()>> {
        self.home_removed_notice.clone()
    }

    /// The notice fired just before the store keeps that. The process may end
    /// in between: home then says the same again at the next connection.
    pub fn removal_ahead_notice(&self) -> Arc<Notice<()>> {
        self.removal_ahead_notice.clone()
    }

    /// The notice fired on each connection that home signed this device in on,
    /// once the sign-in is kept with its device and person.
    pub fn signed_in_notice(&self) -> Arc<Notice<()>> {
        self.signed_in_notice.clone()
    }

    /// The notice fired when the assigned wallpaper gallery changed.
    pub fn wallpaper_notice(&self) -> Arc<Notice<()>> {
        self.wallpaper_notice.clone()
    }

    /// The notice fired after a sync changed the lists.
    pub fn lists_notice(&self) -> Arc<Notice<()>> {
        self.lists_notice.clone()
    }

    /// The notice fired when the server tells that the people changed.
    pub fn people_notice(&self) -> Arc<Notice<()>> {
        self.people_notice.clone()
    }

    /// The notice fired when the sync state changed.
    pub fn sync_state_notice(&self) -> Arc<Notice<()>> {
        self.sync_state_notice.clone()
    }

    /// The notice fired, with the screen, when a newer layout was kept.
    pub fn layouts_notice(&self) -> Arc<Notice<String>> {
        self.layouts_notice.clone()
    }

    /// Tell the server which layouts this device holds, on the ready connection.
    fn send_layouts_held(&self) {
        let Some(sender) = lock(&self.session).clone() else {
            return;
        };
        let held = self.layouts.held_message();
        self.host.start_task(Box::pin(async move {
            sender.send_message(&held).await;
        }));
    }

    /// The notice the timers runner fires after it changed the timers.
    pub fn timers_notice(&self) -> Arc<TimersNotice> {
        self.timers_notice.clone()
    }

    /// The notice fired when waiting setting changes were settled.
    pub fn settings_notice(&self) -> Arc<Notice<Vec<DeviceSettingResult>>> {
        self.settings_notice.clone()
    }

    /// The notice fired when a figure package for an assistant was stored.
    pub fn figure_notice(&self) -> Arc<Notice<AssistantId>> {
        self.figure_notice.clone()
    }

    /// Keep the connection the people are asked on, and since when the copy
    /// may be behind.
    pub fn on_session_event(&self, event: &SessionEvent) {
        match event {
            SessionEvent::Started(sender) => *lock(&self.session) = Some(sender.clone()),
            SessionEvent::Ended(session) => {
                *lock(&self.session) = None;
                self.feedback_connection_ended(*session);
                let (was_signed_in, was_up_to_date) = {
                    let mut last = lock(&self.last_up_to_date);
                    let was_up_to_date = last.is_up_to_date();
                    let was_signed_in = last.ended(*session);
                    (was_signed_in, was_signed_in && was_up_to_date)
                };
                if was_signed_in {
                    eprintln!("heem: the connection to home ended");
                }
                if was_up_to_date {
                    self.keep_up_to_date_time();
                }
                self.tell_once_saved(&self.sync_state_notice, ());
                // The end may have cut off the work on events that are saved
                // already, and home does not send those again. The read of an
                // open page takes them in.
                if self.host.copy_folds_timers() {
                    self.timers_notice.fire();
                    self.lists_notice.fire(());
                }
            }
            SessionEvent::SignedIn(session) => {
                eprintln!("heem: connected to home");
                lock(&self.last_up_to_date).signed_in(*session);
            }
        }
    }

    /// Keep now as the time the copy was last up to date.
    fn keep_up_to_date_time(&self) {
        if let Err(error) = self.store.keep_up_to_date_at(now()) {
            eprintln!("heem: could not keep the time of the saved copy: {error}");
        }
    }

    /// Keep that time once a minute while the copy is up to date, for an app
    /// that is killed.
    pub async fn keep_up_to_date_time_each_minute(&self) {
        loop {
            Delay::new(UP_TO_DATE_KEEP_EVERY).await;
            let is_up_to_date = lock(&self.last_up_to_date).is_up_to_date();
            if is_up_to_date {
                self.keep_up_to_date_time();
            }
        }
    }

    /// When the copy was last up to date, and every change that waits.
    async fn sync_state(&self) -> Result<DeviceSyncState, PortError> {
        let mut waiting_changes: Vec<_> = self
            .sync
            .waiting()
            .await?
            .into_iter()
            .map(|waiting| DeviceWaitingChange {
                change_id: waiting.change,
                event_kind: waiting.kind,
                record_key: waiting.record_key,
            })
            .collect();
        waiting_changes.extend(self.waiting_feedback_changes()?);
        let is_up_to_date = lock(&self.last_up_to_date).is_up_to_date();
        let copy_up_to_date_at = if is_up_to_date {
            Some(now())
        } else {
            self.store.up_to_date_at()?
        };
        Ok(DeviceSyncState {
            copy_up_to_date_at,
            waiting_changes,
            refused_changes: device_refused_changes::read(&self.store)?,
        })
    }

    /// The person chose their own value of a refused change (`use_mine`), or the one
    /// that stands. The pages read what changed again. One choice at a time: a second
    /// press finds the card gone, and does nothing.
    async fn settle_refused(
        &self,
        change_id: &ChangeId,
        use_mine: bool,
    ) -> Option<DeviceCopyReply> {
        let _choice = self.refused_choice.lock().await;
        let settled = if use_mine {
            let person = self.person_now();
            device_refused_changes::use_mine(&self.store, &self.sync, person, change_id).await
        } else {
            self.store.forget_refused_change(change_id).map(|()| true)
        };
        let settled = once_stored(&self.store, settled).await;
        let settled = settled.unwrap_or_else(|error| {
            eprintln!("heem: could not settle a refused change: {error}");
            false
        });
        if settled && use_mine {
            self.lists_notice.fire(());
            self.timers_notice.fire();
            self.settings_notice.fire(Vec::new());
        }
        self.sync_state_notice.fire(());
        DeviceCopyReply::of(&DeviceRefusedChangeSettled { settled })
    }

    /// Look at a message from the server: a sign-in sets the own person, and
    /// the household's people are kept. (Push results and saved events come
    /// through [`DeviceCopyHost::sync_handled`], once sync has handled them.)
    ///
    /// Returns false only for a delivery, a change or a removal of a
    /// notification that could not be written: the phone then does not
    /// confirm it either, so the server sends it again. A delivery still
    /// alerts on the phone. In a browser what was written may still be undone:
    /// a host that confirms by itself waits for `DeviceStore::saved`.
    pub fn on_server_text(&self, text: &str) -> bool {
        if let Ok(envelope) = Envelope::from_json(text)
            && envelope.kind.starts_with("notifications.")
        {
            return self.keep_notification(text);
        }
        self.on_other_text(text);
        true
    }

    /// A message from the server that is not about a notification.
    fn on_other_text(&self, text: &str) {
        self.note_pong(text);
        if text.contains("feedback.")
            && let Ok(envelope) = Envelope::from_json(text)
        {
            self.feedback_answered(&envelope);
            self.describe_for_report(&envelope);
        }
        let wanted = ["session.welcome", "signin.granted"]
            .iter()
            .chain(&[HouseholdPeople::TYPE, LayoutUpdate::TYPE])
            .any(|kind| text.contains(kind));
        if !wanted {
            return;
        }
        let Ok(envelope) = Envelope::from_json(text) else {
            return;
        };
        if let Some(Ok(update)) = envelope.decode::<LayoutUpdate>() {
            let screen = update.screen.clone();
            if self.layouts.on_update(update) {
                self.tell_once_saved(&self.layouts_notice, screen);
            }
            return;
        }
        // The layouts are told as soon as the device is signed in. On a
        // connection that still pairs the relay sends nothing of it.
        if text.contains("signin.granted") && envelope.is::<Granted>() {
            self.send_layouts_held();
        }
        if let Some(Ok(welcome)) = envelope.decode::<Welcome>() {
            self.send_layouts_held();
            // Receipts are of a signed-in device: home may have removed this one.
            if welcome.device.is_some() {
                self.send_receipts_again();
            }
        }
        if let Some(Ok(people)) = envelope.decode::<HouseholdPeople>() {
            // An answer after the sign-in was forgotten is not kept.
            if !self.is_signed_in() {
                return;
            }
            *lock(&self.household) = Some(people.people);
            self.keep_person();
            if let Some(re) = envelope.re {
                let mut waiting = lock(&self.people_waiting);
                if waiting.replied.len() == PEOPLE_REPLIES_KEPT {
                    waiting.replied.pop_front();
                }
                waiting.replied.push_back(re);
                // Only the read this answers is woken.
                if let Some(at) = waiting.waiters.iter().position(|(id, _)| *id == re) {
                    let (_, waiter) = waiting.waiters.remove(at);
                    let _ = waiter.send(());
                }
            } else {
                // Not an answer: the people changed.
                self.tell_once_saved(&self.people_notice, ());
            }
            return;
        }
        // The person of this device, for the people list (kept in memory: the
        // device store has no place for it). A sign-in without a person
        // clears it, and what was cached of the household goes with it.
        match (envelope.decode::<Welcome>(), envelope.decode::<Granted>()) {
            // A welcome that does not know the device (before sign-in, or
            // after its removal): no person is kept, and nothing says that
            // the device is the household's.
            (Some(Ok(welcome)), _) if welcome.device.is_none() => self.forget_person(),
            (Some(Ok(welcome)), _) => {
                self.signed_in_as(welcome.person);
                self.keep_person();
                self.ask_for_people();
            }
            // The relay keeps the new sign-in right after this. The store
            // writes all three together, or none of them.
            (_, Some(Ok(granted))) => {
                self.store.keep_device_with_sign_in(&granted.device);
                self.store.keep_person_with_sign_in(granted.person.as_ref());
                self.signed_in_as(granted.person);
                self.ask_for_people();
            }
            _ => {}
        }
    }

    /// Home told whose device this is.
    fn signed_in_as(&self, person: Option<PersonId>) {
        *lock(&self.own_person) = person;
        *lock(&self.household) = None;
    }

    /// Keep a delivered, changed or removed notification of the server in the
    /// device store. Any other message is ignored. Returns false for a
    /// message that was not written: on Android the phone then does not
    /// confirm it, so the device store never misses what the server has let
    /// go. A delivery's alert is not held back: the alert matters more than
    /// the copy, and the copy comes with the resend.
    fn keep_notification(&self, text: &str) -> bool {
        let Ok(envelope) = Envelope::from_json(text) else {
            return true;
        };
        // A late message after the sign-in was forgotten is not kept: the
        // store checks the sign-in in the same statement as the write.
        // The page still gets the live message; a failed write only means the
        // copy lacks it until the next change.
        if let Some(Ok(delivered)) = envelope.decode::<NotificationDelivered>() {
            // Written: the server may count the delivery as done. Not written
            // (an error, or the sign-in was forgotten), it stays unconfirmed
            // and comes again, on this connection or the next; the store
            // keeps it once. On Android the voice bridge confirms instead,
            // once the system notification is posted, or the person switched
            // notifications off, and only when it was written.
            let kept = self
                .store
                .keep_delivered_notification(&delivered.notification);
            let written = matches!(kept, Ok(true));
            if written {
                self.confirm_received(delivered.delivery_id);
            }
            written
        } else if let Some(Ok(changed)) = envelope.decode::<NotificationChanged>() {
            // Changes and removals are confirmed the same way: unconfirmed,
            // the server sends the latest state again at the next connection.
            let kept = self
                .store
                .keep_delivered_notification(&changed.notification);
            let written = matches!(kept, Ok(true));
            if written {
                self.confirm_received(changed.delivery_id);
            }
            written
        } else if let Some(Ok(confirmed)) = envelope.decode::<NotificationsConfirmed>() {
            // Saved on the server: these receipts are not sent again.
            if let Err(error) = self
                .store
                .forget_confirmed_receipts(&confirmed.delivery_ids)
            {
                eprintln!("heem: confirmed receipts were not forgotten: {error}");
            }
            true
        } else if let Some(Ok(removed)) = envelope.decode::<NotificationRemoved>() {
            let written = self
                .store
                .remove_delivered_notification(&removed.notification_id)
                .is_ok();
            if written {
                self.confirm_received(removed.delivery_id);
            }
            written
        } else {
            true
        }
    }

    /// Tell the server the device took a delivery, change or removal in, once
    /// that is really stored, when the host leaves that to the saved copy. Kept
    /// until the confirmation comes, so a confirmation lost with a connection
    /// comes again: only what the store wrote is kept, so a receipt sent again
    /// never confirms what the store lacks.
    fn confirm_received(&self, delivery_id: DeliveryId) {
        if !self.host.confirms_notifications() {
            return;
        }
        let (store, host) = (self.store.clone(), self.host.clone());
        let sender = lock(&self.session).clone();
        self.once_saved(move |saved| {
            if let Err(error) = saved {
                eprintln!("heem: a notification was not kept, so it comes again: {error}");
                return;
            }
            if let Err(error) = store.keep_unconfirmed_receipt(&delivery_id) {
                eprintln!("heem: a receipt was not kept until its confirmation: {error}");
            }
            send_receipts(&*host, sender, vec![delivery_id]);
        });
    }

    /// A new connection: the receipts whose confirmation never came go again,
    /// and the server answers each.
    fn send_receipts_again(&self) {
        match self.store.unconfirmed_receipts() {
            Ok(delivery_ids) if !delivery_ids.is_empty() => {
                send_receipts(&*self.host, lock(&self.session).clone(), delivery_ids);
            }
            Ok(_) => {}
            Err(error) => eprintln!("heem: the unconfirmed receipts were not read: {error}"),
        }
    }

    /// Whether the device holds a sign-in that home has not removed.
    fn is_signed_in(&self) -> bool {
        self.store.kept_now().ok().flatten().is_some()
    }

    /// Keep the own person of a welcome in the store, so it is known offline
    /// after a restart. Without a kept sign-in the person waits, and the store
    /// writes both together. On a device that home had removed this ends the
    /// removal.
    fn keep_person(&self) {
        let person = lock(&self.own_person).clone();
        let holds_sign_in = self.store.last_kept_sign_in().ok().flatten().is_some();
        if !holds_sign_in {
            self.store.keep_person_with_sign_in(person.as_ref());
            return;
        }
        if let Err(error) = self.store.keep_signed_in_person(person.as_ref()) {
            eprintln!("heem: could not keep the person: {error}");
        }
    }

    /// Home does not know this device: drop the own person and what was cached
    /// of the household, and mark the kept row.
    fn forget_person(&self) {
        *lock(&self.own_person) = None;
        *lock(&self.household) = None;
        // A store that cannot be read does not hold this back.
        let is_news = !matches!(self.store.last_person_id(), Ok(None))
            && !matches!(self.store.home_removed_device(), Ok(true));
        if is_news {
            self.removal_ahead_notice.fire(());
        }
        match self.store.mark_home_removed_device() {
            Ok(true) => {
                let store = self.store.clone();
                let notice = self.home_removed_notice.clone();
                self.run(Box::pin(async move {
                    match store.store_home_removal().await {
                        Ok(true) => notice.fire(()),
                        Ok(false) => {}
                        Err(error) => removal_not_noted(&error.into()),
                    }
                }));
            }
            Ok(false) => {}
            Err(error) => removal_not_noted(&error),
        }
    }

    /// Ask the server for the household's people, on the ready connection.
    fn ask_for_people(&self) {
        let Some(sender) = lock(&self.session).clone() else {
            return;
        };
        self.host.start_task(Box::pin(async move {
            sender.send_message(&HouseholdPeopleRead {}).await;
        }));
    }

    /// A push result, after the outbox is settled: tell the saves that wait,
    /// and the page about changes that were waiting after their save stopped.
    /// `refused` holds the refused changes as they were in the outbox, so a
    /// change of an earlier run still has its owner and key.
    fn settle(&self, result: PushResult, refused: &[(Change, RefusedChange)]) {
        let mut late = Vec::new();
        let mut unknown_setting = false;
        {
            let mut waiting = lock(&self.waiting);
            let accepted = result.accepted.iter().map(|accepted| {
                let outcome = DeviceSettingSaveOutcome::Applied {
                    version: Version(accepted.seq.0),
                };
                (&accepted.change, outcome, None)
            });
            let refused = result.refused.iter().map(|refusal| {
                let earlier = refused
                    .iter()
                    .find(|(change, _)| change.change == refusal.change)
                    .and_then(|(change, _)| setting_of(change));
                (&refusal.change, refusal_outcome(refusal), earlier)
            });
            for (change, outcome, earlier) in accepted.chain(refused) {
                let Some(entry) = waiting.remove(change) else {
                    match earlier {
                        Some((owner, setting_key)) => late.push(DeviceSettingResult {
                            owner,
                            setting_key,
                            outcome,
                        }),
                        None => unknown_setting |= change.0.starts_with(SETTING_CHANGE_PREFIX),
                    }
                    continue;
                };
                match entry.answer {
                    Some(answer) => {
                        let _ = answer.send(outcome);
                    }
                    None => late.push(DeviceSettingResult {
                        owner: entry.owner,
                        setting_key: entry.setting_key,
                        outcome,
                    }),
                }
            }
        }
        // A change of an earlier run settled: the page reads again.
        if !late.is_empty() || unknown_setting {
            self.settings_notice.fire(late);
        }
    }

    /// Every setting in the saved events, with the log it came from. Only for
    /// finding the log of a device's setting (`log_of`): the table has no log.
    async fn folded_settings(&self) -> Result<Vec<(LogId, DeviceSettingValue)>, PortError> {
        let mut found = Vec::new();
        for position in ReadPositionStore::all(&*self.store).await? {
            let events = self.sync.events(&position.log, Seq(0)).await?;
            // Oldest first, so the last event of a record wins.
            let mut latest: HashMap<String, &LogEvent> = HashMap::new();
            for event in events.iter().filter(|e| e.kind == SETTING_CHANGED) {
                if let Some(key) = &event.record_key {
                    latest.insert(key.clone(), event);
                }
            }
            for event in latest.into_values() {
                let Ok(changed) = serde_json::from_value::<SettingChanged>(event.data.clone())
                else {
                    continue;
                };
                found.push((
                    position.log.clone(),
                    DeviceSettingValue {
                        owner: owner_for_page(&changed.owner),
                        setting_key: changed.setting_key,
                        value: changed.value,
                        version: Version(event.seq.0),
                    },
                ));
            }
        }
        found.sort_by(|a, b| {
            (format!("{:?}", a.1.owner), &a.1.setting_key)
                .cmp(&(format!("{:?}", b.1.owner), &b.1.setting_key))
        });
        Ok(found)
    }

    /// Every setting value in the device's table, in a fixed order.
    fn held_settings(&self) -> Result<Vec<DeviceSettingValue>, PortError> {
        let mut found: Vec<DeviceSettingValue> = self
            .store
            .setting_values()?
            .into_iter()
            .map(|stored| DeviceSettingValue {
                owner: owner_for_page(&stored.owner),
                setting_key: stored.setting_key,
                value: stored.value,
                version: Version(stored.version),
            })
            .collect();
        found.sort_by(|a, b| {
            (format!("{:?}", a.owner), &a.setting_key)
                .cmp(&(format!("{:?}", b.owner), &b.setting_key))
        });
        Ok(found)
    }

    async fn settings(&self) -> Result<DeviceSettings, PortError> {
        Ok(DeviceSettings {
            settings: self.held_settings()?,
            waiting_changes: OutboxStore::waiting(&*self.store)
                .await?
                .iter()
                .filter(|change| change.kind == SETTING_CHANGED)
                .filter_map(|change| {
                    let changed =
                        serde_json::from_value::<SettingChanged>(change.data.clone()).ok()?;
                    Some(DeviceSettingChange {
                        owner: owner_for_page(&changed.owner),
                        setting_key: changed.setting_key,
                        value: changed.value,
                        based_on_version: change.based_on,
                    })
                })
                .collect(),
        })
    }

    /// The log a setting of this owner is kept in. A household device's value
    /// is in the household log, a personal device's in its person's log; the
    /// device does not know which, so it takes the log that holds the owner's
    /// settings, and the household log when none is held yet.
    async fn log_of(&self, owner: &SettingOwner) -> Result<LogId, PortError> {
        Ok(match owner {
            SettingOwner::Household => LogId::Household,
            SettingOwner::Person { person } => LogId::Person(person.clone()),
            SettingOwner::Device { .. } => self
                .folded_settings()
                .await?
                .into_iter()
                .find(|(_, setting)| setting.owner == *owner)
                .map_or(LogId::Household, |(log, _)| log),
        })
    }

    /// Put every change in the outbox, then wait for the server's results, all
    /// together, up to [`SAVE_WAIT`]. A change not settled by then is `Waiting`:
    /// it stays in the outbox with its change id, so a resend is the same change.
    async fn save(&self, save: DeviceSettingsSave) -> DeviceSettingsSaved {
        let results = save.changes.into_iter().map(|change| async move {
            let outcome = match self.queue(&change).await {
                Ok((id, answer)) => self.wait_for(&id, answer).await,
                Err(error) => DeviceSettingSaveOutcome::Invalid {
                    reason: format!("not saved: {error}"),
                },
            };
            DeviceSettingResult {
                owner: change.owner,
                setting_key: change.setting_key,
                outcome,
            }
        });
        let results = futures::future::join_all(results).await;
        // The reply goes to the window that saved. The other windows read a
        // change that waits only when they are told.
        if results
            .iter()
            .any(|result| result.outcome == DeviceSettingSaveOutcome::Waiting)
        {
            self.settings_notice.fire(Vec::new());
        }
        DeviceSettingsSaved { results }
    }

    /// Put one change in the outbox and note it as waiting.
    async fn queue(
        &self,
        save: &DeviceSettingChange,
    ) -> Result<(ChangeId, oneshot::Receiver<DeviceSettingSaveOutcome>), PortError> {
        let owner = owner_for_core(&save.owner);
        let data = SettingChanged {
            owner: owner.clone(),
            setting_key: save.setting_key.clone(),
            value: save.value.clone(),
        };
        // A random id per queued change; a resend of the outbox row keeps it.
        let change = ChangeId(format!("{SETTING_CHANGE_PREFIX}{}", uuid::Uuid::new_v4()));
        let change_record = Change {
            change: change.clone(),
            log: self.log_of(&save.owner).await?,
            record_key: Some(settings::record_key(&owner, &save.setting_key)),
            based_on: save.based_on_version,
            creates_record: false,
            kind: SETTING_CHANGED.to_owned(),
            data: serde_json::to_value(&data)
                .map_err(|e| PortError::other(format!("setting data: {e}")))?,
        };
        let (sender, answer) = oneshot::channel();
        lock(&self.waiting).insert(
            change.clone(),
            WaitingChange {
                owner: save.owner.clone(),
                setting_key: save.setting_key.clone(),
                answer: Some(sender),
            },
        );
        // The relay pushes the outbox about once a second while connected.
        if let Err(error) = self.sync.change(change_record).await {
            lock(&self.waiting).remove(&change);
            return Err(error);
        }
        Ok((change, answer))
    }

    /// The outcome of a queued change: the server's result, or `Waiting` when it
    /// did not come in time. The change stays noted, so a later result is told
    /// to the page as a notice.
    async fn wait_for(
        &self,
        change: &ChangeId,
        answer: oneshot::Receiver<DeviceSettingSaveOutcome>,
    ) -> DeviceSettingSaveOutcome {
        // With no connection nothing can answer: the change waits at once.
        let wait = if lock(&self.session).is_some() {
            self.save_wait
        } else {
            Duration::ZERO
        };
        let mut answer = match select(answer, Delay::new(wait)).await {
            Either::Left((Ok(outcome), _)) => return outcome,
            Either::Left((Err(_), _)) => return DeviceSettingSaveOutcome::Waiting,
            Either::Right((_, answer)) => answer,
        };
        // Stop waiting. A result that came just now was sent under the same
        // lock that removes the entry, so it is in the channel.
        let still_waiting = lock(&self.waiting)
            .get_mut(change)
            .map(|entry| entry.answer = None)
            .is_some();
        match (still_waiting, answer.try_recv()) {
            (false, Ok(Some(outcome))) => outcome,
            _ => DeviceSettingSaveOutcome::Waiting,
        }
    }

    /// The person this device is signed in as: the one the server told, else
    /// the one kept from the last sign-in, which is known offline after a restart.
    pub fn person_now(&self) -> Option<PersonId> {
        lock(&self.own_person)
            .clone()
            .or_else(|| self.store.signed_in_person().ok().flatten())
    }

    fn timers(&self) -> Result<DeviceTimers, PortError> {
        Ok(DeviceTimers {
            timers: self
                .store
                .load_timers()?
                .iter()
                .filter_map(household_timer)
                .collect(),
        })
    }

    /// Take the timer events that sync has saved into the timer tables, and tell
    /// the page when a timer changed, once that is stored. Only for a host whose
    /// copy folds the timers: it calls this once before the relay runs, for
    /// events that an earlier run saved and did not take in.
    pub async fn fold_saved_timers(&self) {
        if self.fold_timers().await {
            let notice = self.timers_notice.clone();
            self.once_saved(move |saved| {
                if let Err(error) = saved {
                    eprintln!("heem: the timers were not kept: {error}");
                }
                notice.fire();
            });
            self.look_at_timer_rings();
        }
    }

    /// True when a timer the person sees changed. A failure is logged.
    async fn fold_timers(&self) -> bool {
        self.fold_timers_at(now(), &household_calendar(&self.store))
            .await
    }

    async fn fold_timers_at(&self, now: Timestamp, calendar: &dyn LocalCalendar) -> bool {
        let _one_at_a_time = self.timer_fold.lock().await;
        let folded = self.try_fold_timers(now, calendar).await;
        folded.unwrap_or_else(|error| {
            eprintln!("heem: could not fold the timers: {error}");
            false
        })
    }

    async fn try_fold_timers(
        &self,
        now: Timestamp,
        calendar: &dyn LocalCalendar,
    ) -> Result<bool, PortError> {
        let Some(generation) = self.store.signed_in_generation()? else {
            return Ok(false);
        };
        let before = self.store.load_timers()?;
        let folded =
            fold_timer_events(&self.store, &self.sync, &generation, now, calendar, None).await;
        // A log that failed leaves what the logs before it changed.
        if let Err(error) = folded {
            eprintln!("heem: could not fold all the timers: {error}");
        }
        Ok(self.store.load_timers()? != before)
    }

    /// The people of the household as the server last told them. Before any
    /// answer, only this device's own person: no name, no photo, and the accent
    /// of the settings fold.
    /// With a connection kept, every read asks again and waits up to
    /// [`PEOPLE_WAIT`] for the answer, so a photo or a name that came after the
    /// sign-in shows; when no answer comes, the cached one is used.
    async fn people(&self) -> DevicePeople {
        let sender = lock(&self.session).clone();
        if let Some(sender) = sender
            && let Some(request) = sender.send_message_with_id(&HouseholdPeopleRead {}).await
        {
            let (told, answered) = oneshot::channel();
            {
                let mut waiting = lock(&self.people_waiting);
                // The answer may have come before the wait began.
                if !waiting.replied.contains(&request) {
                    waiting.waiters.push((request, told));
                }
            }
            let _ = select(answered, Delay::new(PEOPLE_WAIT)).await;
            // Timed out (or answered): this read no longer waits.
            lock(&self.people_waiting)
                .waiters
                .retain(|(id, _)| *id != request);
        }
        self.people_now().await
    }

    async fn people_now(&self) -> DevicePeople {
        if let Some(members) = lock(&self.household).clone() {
            return DevicePeople {
                people: members
                    .into_iter()
                    .map(|member| DevicePerson {
                        person_id: member.person,
                        name: member.name,
                        accent: member.accent,
                        has_photo: member.has_photo,
                    })
                    .collect(),
            };
        }
        // The person told this run, or else the one kept from the last sign-in
        // (offline after a restart).
        let told = lock(&self.own_person).clone();
        let own = match told {
            Some(person) => Some(person),
            None if self.is_signed_in() => self.store.signed_in_person().ok().flatten(),
            None => None,
        };
        let Some(person_id) = own else {
            return DevicePeople { people: Vec::new() };
        };
        // The person's own `accent` setting, as the settings fold holds it.
        let accent = self
            .held_settings()
            .unwrap_or_default()
            .into_iter()
            .find(|setting| {
                setting.setting_key == "accent"
                    && matches!(&setting.owner, SettingOwner::Person { person } if *person == person_id)
            })
            .map(|setting| setting.value);
        let has_photo = self.store.has_kept_person_photo(&person_id.0);
        DevicePeople {
            people: vec![DevicePerson {
                person_id,
                name: None,
                accent,
                has_photo,
            }],
        }
    }

    /// The photo of a person. Not connected: the kept one at once. Connected:
    /// the server's, which a kept photo waits for only [`PHOTO_REFRESH_WAIT`].
    /// An error when the store cannot be read, or when the sign-in ended while
    /// the photo was fetched (it is then not kept, nor answered).
    async fn photo(&self, person_id: PersonId) -> Result<DevicePersonPhoto, PortError> {
        // The sign-in this read belongs to: a write after a forget or a switch
        // is refused by the store itself.
        let generation = self.store.signed_in_generation()?;
        let kept = self.store.kept_person_photo(&person_id.0).await?;
        let files = if lock(&self.session).is_some() {
            self.host.home_files().ok().flatten()
        } else {
            None
        };
        let Some(files) = files else {
            return Ok(photo_answer(person_id, kept));
        };
        let fetch = async { files.person_photo(&person_id.0).await.ok() };
        // None: the fetch failed, or the kept photo did not wait for it.
        let fetched = if kept.is_some() {
            match select(Box::pin(fetch), Delay::new(PHOTO_REFRESH_WAIT)).await {
                Either::Left((fetched, _)) => fetched,
                Either::Right(_) => None,
            }
        } else {
            fetch.await
        };
        let same_sign_in =
            files.is_same_sign_in() && self.store.signed_in_generation()? == generation;
        if !same_sign_in {
            return Err(PortError::other("the sign-in changed"));
        }
        let kept = match fetched {
            // Fetched: keep it, unless the sign-in ended meanwhile (the store
            // checks that in the transaction of the write).
            Some(Some((content_type, bytes))) => {
                let written = self.store.keep_person_photo(
                    generation.as_ref(),
                    &person_id.0,
                    &content_type,
                    &bytes,
                );
                match written.await {
                    Ok(true) => {}
                    Ok(false) => return Err(PortError::other("the sign-in changed")),
                    Err(error) => eprintln!("heem: person photo {}: {error}", person_id.0),
                }
                Some((content_type, bytes))
            }
            // The server has none: forget the kept one.
            Some(None) => {
                self.store.remove_person_photo(&person_id.0).await;
                None
            }
            // The fetch failed or was cut short: the kept one.
            None => kept,
        };
        Ok(photo_answer(person_id, kept))
    }

    /// The gallery assigned to this device, folded from the saved events.
    async fn assigned_wallpaper(&self) -> Result<DeviceWallpaper, PortError> {
        let own_device = self.store.signed_in_generation().ok().flatten();
        let settings = self.held_settings()?;
        device_wallpaper::read(
            &self.sync,
            &settings,
            own_device.as_ref().map(|kept| &kept.device),
        )
        .await
    }

    /// Drop the kept pictures that are no longer in the assigned gallery, and
    /// fetch the ones not kept yet in the background.
    async fn keep_wallpaper_pictures(&self) {
        let Some(plan) = self.plan_wallpaper_fetch().await else {
            return;
        };
        let store = self.store.clone();
        let host = self.host.clone();
        let wanted_state = self.wallpaper_wanted.clone();
        self.host.start_task(Box::pin(async move {
            let files = host.home_files().ok().flatten();
            if let Some(files) = &files {
                fetch_wallpaper_pictures(
                    &store,
                    &wanted_state,
                    plan.generation.as_ref(),
                    &plan.gallery_id,
                    plan.missing.clone(),
                    |picture_id| async move { files.wallpaper_picture(&picture_id).await },
                )
                .await;
            }
            let mut state = lock(&wanted_state);
            // A newer connection has taken over the marks.
            if state.connection == plan.connection {
                state.fetching.retain(|id| !plan.missing.contains(id));
            }
        }));
    }

    /// An authenticated connection starts: marks left by downloads of an
    /// earlier connection are stale and are cleared.
    fn wallpaper_connection_started(&self) {
        let mut state = lock(&self.wallpaper_wanted);
        state.connection += 1;
        state.fetching.clear();
    }

    /// Reconcile the kept pictures with the assigned gallery: drop the ones
    /// that left it and mark the ones not kept yet as being fetched. None when
    /// there is nothing to fetch.
    async fn plan_wallpaper_fetch(&self) -> Option<WallpaperFetchPlan> {
        let assigned = match self.assigned_wallpaper().await {
            Ok(assigned) => assigned,
            Err(error) => {
                eprintln!("heem: could not read the wallpaper gallery: {error}");
                return None;
            }
        };
        let generation = self.store.signed_in_generation().ok().flatten();
        let (gallery_id, wanted): (String, Vec<String>) = match assigned.gallery {
            Some(gallery) => (
                gallery.gallery_id.0,
                gallery
                    .pictures
                    .into_iter()
                    .map(|picture| picture.picture_id.0)
                    .collect(),
            ),
            None => (String::new(), Vec::new()),
        };
        // The new assignment is set before the old pictures are dropped, so a
        // download of the old gallery that lands later is refused.
        {
            let mut state = lock(&self.wallpaper_wanted);
            state.generation = generation.clone();
            state.gallery_id = gallery_id.clone();
            state.picture_ids = wanted.clone();
        }
        if let Err(error) = self.store.drop_wallpaper_pictures_except(&wanted).await {
            eprintln!("heem: could not drop wallpaper pictures: {error}");
        }
        let kept = self.store.kept_wallpaper_picture_ids().ok()?;
        let (missing, connection) = {
            let mut state = lock(&self.wallpaper_wanted);
            let missing: Vec<String> = wanted
                .into_iter()
                .filter(|id| !kept.contains(id) && !state.fetching.contains(id))
                .collect();
            state.fetching.extend(missing.iter().cloned());
            (missing, state.connection)
        };
        if missing.is_empty() {
            return None;
        }
        Some(WallpaperFetchPlan {
            generation,
            gallery_id,
            missing,
            connection,
        })
    }

    /// One wallpaper picture: the kept one when there is one, else fetched
    /// from the server with the device credential, and kept when it is in the
    /// assigned gallery. Not connected, or not found: the answer has no bytes.
    async fn wallpaper_picture(
        &self,
        picture_id: PictureId,
    ) -> Result<DeviceWallpaperPictureBytes, PortError> {
        let generation = self.store.signed_in_generation()?;
        let assigned = match self.assigned_wallpaper().await {
            Ok(DeviceWallpaper {
                gallery: Some(gallery),
            }) if gallery
                .pictures
                .iter()
                .any(|picture| picture.picture_id == picture_id) =>
            {
                Some(gallery)
            }
            _ => None,
        };
        // A picture that is not in the assigned gallery is not served.
        let Some(gallery) = assigned else {
            return Ok(DeviceWallpaperPictureBytes {
                picture_id,
                media_type: None,
                picture_base64: None,
            });
        };
        let kept = self.store.kept_wallpaper_picture(&picture_id.0).await?;
        if let Some((media_type, bytes)) = kept {
            return Ok(DeviceWallpaperPictureBytes {
                picture_id,
                media_type,
                picture_base64: Some(STANDARD.encode(bytes)),
            });
        }
        let fetched = match self.host.home_files()? {
            Some(files) => files.wallpaper_picture(&picture_id.0).await?,
            None => None,
        };
        // Served and kept only if the sign-in and the assignment did not change
        // while it was fetched, and the picture is still in the gallery.
        let still_assigned = fetched.is_some()
            && self.store.signed_in_generation()? == generation
            && matches!(
                self.assigned_wallpaper().await,
                Ok(DeviceWallpaper { gallery: Some(now) })
                    if now.gallery_id == gallery.gallery_id
                        && now.pictures.iter().any(|picture| picture.picture_id == picture_id)
            );
        let fetched = fetched.filter(|_| still_assigned);
        if let Some((media_type, bytes)) = &fetched {
            let gallery_id = &gallery.gallery_id.0;
            let written = self.store.keep_wallpaper_picture(
                generation.as_ref(),
                gallery_id,
                &picture_id.0,
                media_type,
                bytes,
                || {
                    let state = lock(&self.wallpaper_wanted);
                    state.generation.as_ref() == generation.as_ref()
                        && state.gallery_id == *gallery_id
                        && state.picture_ids.contains(&picture_id.0)
                },
            );
            if let Err(error) = written.await {
                eprintln!(
                    "heem: could not keep wallpaper picture {}: {error}",
                    picture_id.0
                );
            }
        }
        Ok(match fetched {
            Some((media_type, bytes)) => DeviceWallpaperPictureBytes {
                picture_id,
                media_type: Some(media_type),
                picture_base64: Some(STANDARD.encode(bytes)),
            },
            None => DeviceWallpaperPictureBytes {
                picture_id,
                media_type: None,
                picture_base64: None,
            },
        })
    }

    /// The identity the device kept from its last sign-in: the device, the
    /// person and the assistant of the kept assignments. Each is absent when not
    /// kept, so a device that is not signed in answers none.
    fn identity(&self) -> Result<DeviceIdentity, PortError> {
        if self.store.kept_now()?.is_none() {
            // Not signed in: nothing of an earlier sign-in is told.
            return Ok(DeviceIdentity {
                device_id: None,
                person_id: None,
                assistant_id: None,
                household: None,
            });
        }
        let device_id = self.store.signed_in_generation()?.map(|kept| kept.device);
        let person_id = match lock(&self.own_person).clone() {
            Some(person) => Some(person),
            None => self.store.signed_in_person()?,
        };
        let assistant_id = self
            .store
            .assistant_figures()
            .into_iter()
            .next()
            .map(|figure| figure.assistant_id);
        let household = (person_id.is_none() && self.store.signed_in_household()?).then_some(true);
        Ok(DeviceIdentity {
            device_id,
            person_id,
            assistant_id,
            household,
        })
    }
}

fn removal_not_noted(error: &PortError) {
    eprintln!("heem: could not note that home removed this device: {error}");
}

/// Send these receipts on the connection of `sender`, when there is one.
fn send_receipts(host: &dyn Host, sender: Option<SessionSender>, delivery_ids: Vec<DeliveryId>) {
    let Some(sender) = sender else {
        return;
    };
    host.start_task(Box::pin(async move {
        sender
            .send_message(&NotificationsReceived { delivery_ids })
            .await;
    }));
}

/// Fetch and keep the pictures not kept yet. A picture that fails is left for
/// the next reconcile, and the others are still fetched.
/// A picture is kept only while the sign-in and the assigned gallery are still
/// the ones the work started for.
async fn fetch_wallpaper_pictures<F, Fut>(
    store: &DeviceStore,
    wanted: &Mutex<WallpaperWanted>,
    generation: Option<&SignedInGeneration>,
    gallery_id: &str,
    missing: Vec<String>,
    fetch: F,
) where
    F: Fn(String) -> Fut,
    Fut: std::future::Future<Output = Result<Option<(String, Vec<u8>)>, PortError>>,
{
    for picture_id in missing {
        match fetch(picture_id.clone()).await {
            Ok(Some((media_type, bytes))) => {
                // The store checks it again under its lock, before publishing.
                if !lock(wanted).wants(generation, gallery_id, &picture_id) {
                    continue;
                }
                let written = store.keep_wallpaper_picture(
                    generation,
                    gallery_id,
                    &picture_id,
                    &media_type,
                    &bytes,
                    || lock(wanted).wants(generation, gallery_id, &picture_id),
                );
                if let Err(error) = written.await {
                    eprintln!("heem: could not keep wallpaper picture {picture_id}: {error}");
                }
            }
            Ok(None) => {}
            Err(error) => {
                eprintln!("heem: could not fetch wallpaper picture {picture_id}: {error}");
            }
        }
    }
}

fn photo_answer(person_id: PersonId, kept: Option<(String, Vec<u8>)>) -> DevicePersonPhoto {
    match kept {
        Some((content_type, bytes)) => DevicePersonPhoto {
            person_id,
            content_type: Some(content_type),
            photo_base64: Some(STANDARD.encode(bytes)),
        },
        None => DevicePersonPhoto {
            person_id,
            content_type: None,
            photo_base64: None,
        },
    }
}

impl DeviceCopy {
    /// The answer from what the store holds.
    async fn answer_from_store(&self, message: &Envelope) -> Option<DeviceCopyReply> {
        if message.is::<DeviceSettingsRead>() {
            return match self.settings().await {
                Ok(settings) => DeviceCopyReply::of(&settings),
                Err(error) => read_failed(&error),
            };
        }
        if let Some(Ok(save)) = message.decode::<DeviceSettingsSave>() {
            return DeviceCopyReply::of(&self.save(save).await);
        }
        if let Some(Ok(file)) = message.decode::<DeviceFeedbackFile>() {
            return DeviceCopyReply::of(&self.file_feedback(file).await);
        }
        if message.is::<DeviceTimersRead>() {
            // Events that were saved and not taken in, such as when the
            // connection ended in between, are folded in before the read.
            if self.host.copy_folds_timers() && self.fold_timers().await {
                let notice = self.timers_notice.clone();
                // The other pages. Not when it was refused: each read they do
                // would fold, fail and tell them again.
                self.once_saved(move |saved| {
                    if saved.is_ok() {
                        notice.fire();
                    }
                });
            }
            return match self.timers() {
                Ok(timers) => DeviceCopyReply::of(&timers),
                Err(error) => read_failed(&error),
            };
        }
        let ended_shares_seen = message.decode::<DeviceEndedSharesSeen>();
        if ended_shares_seen.is_some() || message.is::<DeviceListsRead>() {
            if let Some(Ok(seen)) = ended_shares_seen {
                let forgotten = self.store.forget_ended_list_shares(&seen.list_ids);
                if let Err(error) = once_stored(&self.store, forgotten).await {
                    eprintln!("heem: could not forget the ended shares: {error}");
                }
            }
            // Events saved by an earlier run are folded in before the read. When
            // that fails, the rows that stand are answered.
            if let Err(error) = device_lists::fold_saved(&self.store, &self.sync).await {
                eprintln!("heem: could not take in the saved list events: {error}");
            }
            let person = self.person_now();
            return match device_lists::read(&self.store, person.as_ref()) {
                Ok(lists) => DeviceCopyReply::of(&lists),
                Err(error) => read_failed(&error),
            };
        }
        if message.is::<DeviceSyncStateRead>() {
            return match self.sync_state().await {
                Ok(sync_state) => DeviceCopyReply::of(&sync_state),
                Err(error) => read_failed(&error),
            };
        }
        if let Some(Ok(choice)) = message.decode::<DeviceRefusedChangeUseMine>() {
            return self.settle_refused(&choice.change_id, true).await;
        }
        if let Some(Ok(choice)) = message.decode::<DeviceRefusedChangeDismiss>() {
            return self.settle_refused(&choice.change_id, false).await;
        }
        if let Some(reply) = closed_cards::answer(&self.store, message).await {
            return reply;
        }
        if let Some(reply) = web_app_listening::answer(&self.store, message).await {
            return reply;
        }
        if message.is::<DeviceRoomLightReadingsRead>() {
            return room_light_answer(&self.store, None).await;
        }
        if let Some(Ok(save)) = message.decode::<DeviceRoomLightReadingSave>() {
            return room_light_answer(&self.store, Some(save.lux)).await;
        }
        if message.is::<DeviceTimerRingsRead>() {
            let rings = self.timer_rings_at(now(), &household_calendar(&self.store));
            self.look_at_timer_rings();
            return match rings {
                Ok(rings) => DeviceCopyReply::of(&rings),
                Err(error) => read_failed(&error),
            };
        }
        if let Some(Ok(sounding)) = message.decode::<DeviceTimersSounding>() {
            self.timer_rings.set_sounding(sounding.sounding_rings);
            self.look_at_timer_rings();
            return None;
        }
        if message.kind.starts_with("device_copy.timer_") {
            // Nothing is waited for between this and the write.
            self.count_press_as_heard(message).await;
            let person = self.person_now();
            if let Some(reply) =
                device_timer_writes::answer(&self.store, person, &self.timers_notice, message).await
            {
                self.look_at_timer_rings();
                return Some(reply);
            }
        }
        if message.kind.starts_with("device_copy.list_") {
            let person = self.person_now();
            if let Some(reply) = device_list_writes::answer(
                &self.store,
                &self.sync,
                person,
                &self.lists_notice,
                message,
            )
            .await
            {
                return Some(reply);
            }
        }
        if let Some(done) = clipboard::answer(&self.store, &self.sync, &*self.host, message).await {
            return match done {
                Ok(reply) => reply,
                Err(error) => read_failed(&error),
            };
        }
        if let Some(Ok(read)) = message.decode::<DeviceLayoutRead>() {
            return match self.layouts.current(&read.screen) {
                Some(layout) => DeviceCopyReply::of(&DeviceLayout {
                    screen: layout.screen,
                    layout_version: layout.layout_version,
                    a2ui_layout: layout.a2ui_layout,
                }),
                None => DeviceCopyReply::of(&DeviceCopyReadFailed {
                    reason: format!("no layout for the screen {}", read.screen),
                }),
            };
        }
        if message.is::<DeviceNotificationsRead>() {
            return match self.store.delivered_notifications() {
                Ok(notifications) => DeviceCopyReply::of(&DeviceNotifications { notifications }),
                Err(error) => read_failed(&error),
            };
        }
        if message.is::<DevicePeopleRead>() {
            return DeviceCopyReply::of(&self.people().await);
        }
        if let Some(Ok(read)) = message.decode::<DevicePersonPhotoRead>() {
            return match self.photo(read.person_id).await {
                Ok(photo) => DeviceCopyReply::of(&photo),
                Err(error) => read_failed(&error),
            };
        }
        if let Some(Ok(read)) = message.decode::<DeviceFigurePackageRead>() {
            return DeviceCopyReply::of(&self.figure_package(read.assistant_id).await);
        }
        if message.is::<DeviceWallpaperRead>() {
            let own_device = self.store.signed_in_generation().ok().flatten();
            let answer = match self.held_settings() {
                Ok(settings) => {
                    device_wallpaper::read(
                        &self.sync,
                        &settings,
                        own_device.as_ref().map(|kept| &kept.device),
                    )
                    .await
                }
                Err(error) => Err(error),
            };
            return match answer {
                Ok(wallpaper) => DeviceCopyReply::of(&wallpaper),
                Err(error) => read_failed(&error),
            };
        }
        if let Some(Ok(read)) = message.decode::<DeviceWallpaperPictureRead>() {
            return match self.wallpaper_picture(read.picture_id).await {
                Ok(picture) => DeviceCopyReply::of(&picture),
                Err(error) => read_failed(&error),
            };
        }
        if message.is::<DeviceIdentityRead>() {
            return match self.identity() {
                Ok(identity) => DeviceCopyReply::of(&identity),
                Err(error) => read_failed(&error),
            };
        }
        None
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl DeviceCopyHost for DeviceCopy {
    async fn answer(&self, message: &Envelope) -> Option<DeviceCopyReply> {
        // The layouts of our own screens are nobody's.
        if message.is::<DeviceLayoutRead>() {
            return self.answer_from_store(message).await;
        }
        // It is about a device that is not signed in, so no sign-in hides it.
        if let Some(reply) = waiting_registration::answer(&self.store, message).await {
            return reply;
        }
        match self.store.home_removed_device() {
            Ok(false) => {}
            Ok(true) => return home_removed::answer(message),
            Err(error) => return read_failed(&error),
        }
        let reply = self.answer_from_store(message).await;
        // Home may have removed the device while this was read.
        match self.store.home_removed_device() {
            Ok(false) => reply,
            Ok(true) => home_removed::answer(message),
            Err(error) => read_failed(&error),
        }
    }

    fn sign_in_kept(&self) {
        let notice = self.signed_in_notice.clone();
        self.once_saved(move |saved| match saved {
            Ok(()) => notice.fire(()),
            Err(error) => eprintln!("heem: the sign-in was not kept: {error}"),
        });
    }

    async fn sign_in_connected(&self) {
        // A reconnect with no new events sends no page: reconcile here, and
        // retry the downloads the previous connection left marked.
        self.wallpaper_connection_started();
        self.start_feedback_sender();
        self.ask_home_on_new_connection().await;
        self.keep_wallpaper_pictures().await;
    }

    async fn sign_in_forgotten(&self) {
        self.stop_feedback_sender();
        *lock(&self.own_person) = None;
        *lock(&self.household) = None;
        lock(&self.last_up_to_date).forget();
    }

    fn events_missed(&self) {
        // The kept time is not touched: the last good one stands.
        lock(&self.last_up_to_date).missed();
        self.tell_once_saved(&self.sync_state_notice, ());
    }

    async fn sync_handled(&self, message: &Envelope, refused: &[(Change, RefusedChange)]) {
        if message.is::<Followed>() {
            lock(&self.last_up_to_date).followed();
            // Kept at once, for an app that is killed within the minute.
            self.keep_up_to_date_time();
            self.tell_once_saved(&self.sync_state_notice, ());
            return;
        }
        if let Some(Ok(mut result)) = message.decode::<PushResult>() {
            // A newer value of the person's own that is sent again is not refused.
            if !result.refused.is_empty()
                && let Ok(waiting) = self.sync.waiting().await
            {
                result
                    .refused
                    .retain(|answer| waiting.iter().all(|change| change.change != answer.change));
            }
            // A timer cancelled here that the server refused came back when its cancel
            // left the outbox (one transaction); the pages are told.
            if !result.refused.is_empty() {
                self.timers_notice.fire();
            }
            self.settle(result, refused);
            // A refused list change left the outbox: the lists are folded from
            // the saved events again, so a deleted list, a removed line or a
            // moved list the server did not take stands again as the server has it.
            if refused
                .iter()
                .any(|(change, _)| change.kind.starts_with(LIST_EVENT_PREFIX))
            {
                match device_lists::fold_saved(&self.store, &self.sync).await {
                    Ok(true) => self.lists_notice.fire(()),
                    Ok(false) => {}
                    Err(error) => eprintln!("heem: could not fold the lists: {error}"),
                }
            }
        } else if let Some(Ok(saved)) = message.decode::<Events>() {
            if saved
                .events
                .iter()
                .any(|event| event.kind == SETTING_CHANGED)
            {
                // Saved events touch settings, and are readable now.
                self.settings_notice.fire(Vec::new());
            }
            if self.host.copy_folds_timers() {
                self.fold_saved_timers().await;
            }
            // Every sync that brings events reconciles the kept pictures, so a
            // picture that failed earlier is fetched again after a reconnect.
            self.keep_wallpaper_pictures().await;
            if saved.events.iter().any(|event| {
                device_wallpaper::is_gallery_event(event)
                    || (event.kind == SETTING_CHANGED
                        && event.data.get("setting_key").and_then(|key| key.as_str())
                            == Some(device_wallpaper::WALLPAPER_SETTING_KEY))
            }) {
                self.wallpaper_notice.fire(());
            }
            if saved
                .events
                .iter()
                // A share says who has a list. Its end dropped the events of the list,
                // so a shared list goes too.
                .any(|event| {
                    event.kind.starts_with(LIST_EVENT_PREFIX)
                        || event.kind.starts_with(SHARE_EVENT_PREFIX)
                })
            {
                match device_lists::fold_saved(&self.store, &self.sync).await {
                    Ok(true) => self.lists_notice.fire(()),
                    Ok(false) => {}
                    Err(error) => eprintln!("heem: could not fold the lists: {error}"),
                }
            }
            if saved
                .events
                .iter()
                .any(|event| event.kind.starts_with(CLIPBOARD_EVENT_PREFIX))
                && let Err(error) = clipboard::fold_saved(&self.store, &self.sync).await
            {
                eprintln!("heem: could not fold the clipboard: {error}");
            }
            self.tell_arrivals(&saved.events);
            // A list that was made private, or is not shared any more, takes its values
            // off the cards.
            if saved
                .events
                .iter()
                .any(|event| event.kind == LIST_MOVED_OUT || event.kind == SHARE_ENDED)
            {
                let withdrawn = self.store.withdraw_values_out_of_sight();
                if let Err(error) = once_stored(&self.store, withdrawn).await {
                    eprintln!("heem: could not take a value off a refused change: {error}");
                }
            }
            // The event that stands tells who was first: a refused change shows it.
            if self.store.has_refused_changes().unwrap_or(false) {
                self.sync_state_notice.fire(());
            }
        }
    }
}

impl DeviceCopy {
    /// Tell the pages about clipboard items another device sent here just now. Items
    /// sent a while ago, such as those a sync brings after the device was away, are
    /// in the history but are not announced again.
    fn tell_arrivals(&self, events: &[LogEvent]) {
        let sent: Vec<ClipboardSent> = events
            .iter()
            .filter(|event| event.kind == CLIPBOARD_SENT)
            .filter_map(|event| serde_json::from_value(event.data.clone()).ok())
            .collect();
        if sent.is_empty() {
            return;
        }
        let Ok(Some(own)) = self.store.signed_in_generation() else {
            return;
        };
        let now = now();
        for sent in sent {
            if sent.to_device_id.0 != own.device.0 || now.0 - sent.sent_at.0 >= ARRIVAL_FRESH_MS {
                continue;
            }
            if let Some(sending_device_id) = sent.sending_device_id {
                self.clipboard_notice
                    .fire((sent.clipboard_item_id, sending_device_id));
            }
        }
    }

    /// The figure package kept for an assistant: the figure the assistant is
    /// told to show, with the choices made, and the zip kept under its hash.
    /// Both are absent when the assistant shows the sound wave or its package is
    /// not kept.
    async fn figure_package(&self, assistant_id: AssistantId) -> DeviceFigurePackage {
        let shown = self
            .store
            .assistant_figures()
            .into_iter()
            .find(|figure| figure.assistant_id == assistant_id)
            .and_then(|figure| figure.figure);
        let package_bytes = match &shown {
            Some(figure) => self.store.stored(&figure.package_hash).await,
            None => None,
        };
        let (figure, package_base64) = shown
            .zip(package_bytes.map(|bytes| STANDARD.encode(bytes)))
            .unzip();
        DeviceFigurePackage {
            assistant_id,
            figure,
            package_base64,
        }
    }
}

/// Keep a room light reading (when given), and answer with the hourly readings.
async fn room_light_answer(store: &DeviceStore, lux: Option<f64>) -> Option<DeviceCopyReply> {
    let mut result = store.lock().and_then(|connection| {
        let now_ms = now().0;
        if let Some(lux) = lux {
            crate::storage::room_light_readings::save_room_light_reading(&connection, lux, now_ms)?;
        }
        crate::storage::room_light_readings::room_light_readings(&connection, now_ms)
    });
    if lux.is_some() {
        result = once_stored(store, result).await;
    }
    match result {
        Ok(readings) => DeviceCopyReply::of(&DeviceRoomLightReadings { readings }),
        Err(error) => read_failed(&error),
    }
}

/// The answer to a read the device store could not answer.
fn read_failed(error: &PortError) -> Option<DeviceCopyReply> {
    DeviceCopyReply::of(&DeviceCopyReadFailed {
        reason: error.to_string(),
    })
}

/// How the server refused a setting change.
fn refusal_outcome(refused: &RefusedChange) -> DeviceSettingSaveOutcome {
    match refused.reason.as_deref() {
        Some(NOT_ALLOWED) => DeviceSettingSaveOutcome::Denied {
            reason: NOT_ALLOWED.to_owned(),
        },
        Some(reason) => DeviceSettingSaveOutcome::Invalid {
            reason: reason.to_owned(),
        },
        // The server's current event: its data holds the value.
        None => DeviceSettingSaveOutcome::Stale {
            current_value: refused
                .current
                .get("value")
                .cloned()
                .unwrap_or(serde_json::Value::Null),
            current_version: refused.version,
        },
    }
}

/// Whose setting a change of the outbox is, and its key.
fn setting_of(change: &Change) -> Option<(SettingOwner, String)> {
    if change.kind != SETTING_CHANGED {
        return None;
    }
    let changed = serde_json::from_value::<SettingChanged>(change.data.clone()).ok()?;
    Some((owner_for_page(&changed.owner), changed.setting_key))
}

pub(crate) fn owner_for_page(owner: &settings::SettingOwner) -> SettingOwner {
    match owner {
        settings::SettingOwner::Household => SettingOwner::Household,
        settings::SettingOwner::Person(person) => SettingOwner::Person {
            person: person.clone(),
        },
        settings::SettingOwner::Device(device) => SettingOwner::Device {
            device: device.clone(),
        },
    }
}

fn owner_for_core(owner: &SettingOwner) -> settings::SettingOwner {
    match owner {
        SettingOwner::Household => settings::SettingOwner::Household,
        SettingOwner::Person { person } => settings::SettingOwner::Person(person.clone()),
        SettingOwner::Device { device } => settings::SettingOwner::Device(device.clone()),
    }
}

/// A timer of the device's table as the page reads it. The kinds and states
/// have one spelling on both sides.
fn household_timer(timer: &DeviceTimer) -> Option<HouseholdTimer> {
    let name = |text: &str| serde_json::Value::String(text.to_owned());
    let ringing = timer.ringing.filter(|_| {
        timer.snoozed.is_none() && timer.timer_state != heem_core::timers::TimerState::Paused
    });
    // A one-shot another device rang and nobody stopped shows ringing here too,
    // so the page offers Stop. This device does not ring it aloud: only the
    // page reads this.
    let rung_elsewhere = match (ringing, timer.last_rang_due_at) {
        (None, Some(due_at))
            if timer.timer_state == heem_core::timers::TimerState::Done
                && timer.finished_by_device_ring
                && timer.snoozed.is_none() =>
        {
            Some(due_at)
        }
        _ => None,
    };
    // An alarm that rang once and is over shows as off: it does not ring again.
    // Its switch turns it on for the next time of day.
    let over = timer.timer_state == heem_core::timers::TimerState::Done
        && ringing.is_none()
        && rung_elsewhere.is_none()
        && timer.snoozed.is_none();
    Some(HouseholdTimer {
        timer: TimerSet {
            timer_id: heem_protocol::ids::TimerId(timer.timer_id.0.clone()),
            kind: serde_json::from_value(name(timer.timer_kind.as_str())).ok()?,
            label: timer.label.clone(),
            set_by: timer.set_by_person_id.clone(),
            set_on: timer.set_on_device_id.clone(),
            ring_on: timer.ring_on_device_id.clone(),
            duration_ms: timer.duration_ms,
            minute_of_day: timer.minute_of_day,
            due_date: timer.due_date,
            repeat_days: timer
                .repeat_days
                .iter()
                .filter_map(|day| serde_json::from_value(serde_json::to_value(day).ok()?).ok())
                .collect(),
            started_at: timer.started_at,
            next_due_at: timer.next_due_at,
        },
        // A device row never holds "ringing": the page reads it from the ring
        // this device keeps. A snoozed occurrence does not ring until it returns.
        state: if ringing.is_some() || rung_elsewhere.is_some() {
            serde_json::from_value(name("ringing")).ok()?
        } else {
            serde_json::from_value(name(timer.timer_state.as_str())).ok()?
        },
        remaining_ms: timer.remaining_ms,
        rang_due_at: ringing.map(|ring| ring.due_at).or(rung_elsewhere),
        snoozed_until: timer.snoozed.map(|snooze| snooze.snoozed_until),
        switched_on: timer.switched_on
            && !(over && timer.timer_kind == heem_core::timers::TimerKind::Alarm),
    })
}

/// The tests that need the real server or the app's timers runner are the
/// app's (`apps/client/src-tauri/src/device_copy_host/tests.rs`).
#[cfg(test)]
mod tests {
    use std::sync::LazyLock;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use heem_bridge::relay::SessionId;
    use heem_protocol::Message;
    use heem_protocol::device_copy::DeviceLists;
    use heem_protocol::ids::{DeviceId, PersonId};
    use serde_json::json;
    use tokio::runtime::Runtime;

    use super::*;
    use crate::host::HomeFiles;

    mod home_removed;

    /// Where the tasks run, as in the app: not on the thread of a test, which
    /// may hold a lock and sleep.
    static TASKS: LazyLock<Runtime> = LazyLock::new(|| Runtime::new().unwrap());

    /// The host of a device that cannot reach home.
    pub(super) struct OfflineHost;

    #[async_trait::async_trait]
    impl Host for OfflineHost {
        fn start_task(&self, task: Task) {
            TASKS.spawn(task);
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
            false
        }

        async fn has_the_copy(&self) -> bool {
            true
        }

        async fn answer_system_clipboard(
            &self,
            _store: &DeviceStore,
            _message: &Envelope,
        ) -> Option<Result<Option<DeviceCopyReply>, PortError>> {
            None
        }
    }

    #[tokio::test]
    async fn the_kept_figure_package_of_an_assistant_is_answered() {
        use heem_core::figures::port::StoredFigurePackage;
        use heem_protocol::MessageIds;
        use heem_protocol::figure_files::{AssistantFigure, FigurePackageRef};

        let (copy, store, _dir) = offline_copy();
        let hash = "ab12".to_owned();
        let record = StoredFigurePackage {
            package_hash: hash.clone(),
            figure_id: "axolotl".into(),
            figure_version: "1".into(),
        };
        store.keep(record, vec![0, 1, 2]).await;
        store.replace_assistant_figures(&[
            AssistantFigure {
                assistant_id: AssistantId("a1".into()),
                figure: Some(FigurePackageRef {
                    figure_id: "axolotl".into(),
                    figure_version: "1".into(),
                    package_hash: hash.clone(),
                    choices: [("colour".to_owned(), "gold".to_owned())].into(),
                }),
            },
            AssistantFigure {
                assistant_id: AssistantId("a2".into()),
                figure: None,
            },
        ]);
        let mut ids = MessageIds::new();
        for (assistant, found) in [("a1", true), ("a2", false), ("a3", false)] {
            let read = DeviceFigurePackageRead {
                assistant_id: AssistantId(assistant.into()),
            };
            let envelope = Envelope::new(ids.next(), &read).unwrap();
            let reply = copy.answer(&envelope).await.unwrap();
            assert_eq!(reply.kind, "device_copy.figure_package");
            let package: DeviceFigurePackage = serde_json::from_value(reply.body).unwrap();
            assert_eq!(package.figure.is_some(), found);
            if let Some(figure) = package.figure {
                assert_eq!(figure.package_hash, "ab12");
                assert_eq!(figure.choices["colour"], "gold");
                assert_eq!(package.package_base64.as_deref(), Some("AAEC"));
            } else {
                assert_eq!(package.package_base64, None);
            }
        }
    }

    /// The device keeps a sign-in.
    fn sign_in(store: &DeviceStore, credential: &str) {
        use heem_core::ports::storage::{KeptSignIn, SignInStore};
        futures::executor::block_on(SignInStore::keep(
            store,
            KeptSignIn {
                address: "wss://home.local:8443/connection".into(),
                server_key_fingerprint: Some("ab12".into()),
                credential: heem_protocol::ids::Credential(credential.into()),
            },
        ))
        .unwrap();
    }

    fn offline_copy() -> (Arc<DeviceCopy>, Arc<DeviceStore>, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let store = Arc::new(DeviceStore::open(dir.path().join("device.sqlite")).unwrap());
        store.keep_person_with_sign_in(Some(&PersonId("p1".into())));
        sign_in(&store, "credential");
        let mut copy = DeviceCopy::new(store.clone(), Arc::new(OfflineHost));
        copy.save_wait = Duration::from_secs(60);
        (Arc::new(copy), store, dir)
    }

    fn text_of<M: Message>(message: &M) -> String {
        Envelope::new(heem_protocol::MessageId(1), message)
            .unwrap()
            .to_json()
            .unwrap()
    }

    /// The copy of a host that rings nothing: a synced timer is there to read,
    /// also one that an earlier run saved and did not take in. Nothing is told
    /// to home of an occurrence that passed.
    #[tokio::test]
    async fn a_copy_that_folds_the_timers_takes_them_in_and_tells_the_page() {
        use heem_protocol::ids::Timestamp;
        use heem_protocol::timers::{TIMER_SET, TimerKind};

        let (copy, store, _dir) = offline_copy();
        store
            .keep_signed_in_device(&DeviceId("d1".into()), 0)
            .unwrap();
        let told = Arc::new(AtomicUsize::new(0));
        copy.timers_notice().set({
            let told = told.clone();
            move || {
                told.fetch_add(1, Ordering::SeqCst);
            }
        });
        let set = |seq: u64, id: &str| Events {
            log: LogId::Household,
            events: vec![LogEvent {
                seq: Seq(seq),
                kind: TIMER_SET.into(),
                record_key: Some(format!("timer:{id}")),
                by: None,
                at: Timestamp(0),
                data: serde_json::to_value(TimerSet {
                    timer_id: heem_protocol::ids::TimerId(id.into()),
                    kind: TimerKind::Timer,
                    label: id.into(),
                    set_by: None,
                    // On this device, and long past: a runner would ring it.
                    set_on: DeviceId("d1".into()),
                    ring_on: None,
                    duration_ms: Some(60_000),
                    minute_of_day: None,
                    due_date: None,
                    repeat_days: Vec::new(),
                    started_at: Some(Timestamp(0)),
                    next_due_at: None,
                })
                .unwrap(),
            }],
        };
        let labels = || {
            let timers = copy.timers().unwrap().timers;
            let labels = timers.into_iter().map(|timer| timer.timer.label);
            labels.collect::<Vec<_>>()
        };

        // Saved by an earlier run.
        copy.sync.on_events(set(1, "eggs")).await.unwrap();
        assert!(labels().is_empty());
        copy.fold_saved_timers().await;
        assert_eq!(labels(), ["eggs"]);
        assert_eq!(told.load(Ordering::SeqCst), 1);

        let synced = set(2, "tea");
        copy.sync.on_events(synced.clone()).await.unwrap();
        copy.sync_handled(&Envelope::new(MessageId(1), &synced).unwrap(), &[])
            .await;
        assert_eq!(labels(), ["eggs", "tea"]);
        assert_eq!(told.load(Ordering::SeqCst), 2);

        copy.fold_saved_timers().await;
        assert_eq!(told.load(Ordering::SeqCst), 2);

        // The connection ended before `sync_handled`: an open page is told to
        // read, the read takes it in, and only the first one tells the others.
        let read = Envelope::new(MessageId(2), &DeviceTimersRead {}).unwrap();
        copy.sync.on_events(set(3, "rice")).await.unwrap();
        copy.on_session_event(&SessionEvent::Ended(SessionId(1)));
        assert_eq!(told.load(Ordering::SeqCst), 3);
        for _ in 0..2 {
            let reply = copy.answer(&read).await.unwrap();
            let timers: DeviceTimers = serde_json::from_value(reply.body).unwrap();
            assert_eq!(timers.timers.len(), 3);
            assert_eq!(told.load(Ordering::SeqCst), 4);
        }
        assert!(OutboxStore::waiting(&*store).await.unwrap().is_empty());

        // In a full place the read tells nobody: they would read, and so fold,
        // again without end.
        let (full, store, _dir) = full_copy();
        store
            .keep_signed_in_device(&DeviceId("d1".into()), 0)
            .unwrap();
        full.timers_notice()
            .set(|| panic!("told of a refused fold"));
        // Written, and refused: this place undoes nothing.
        let _ = full.sync.on_events(set(1, "eggs")).await;
        let _ = ReadPositionStore::set(&*store, &LogId::Household, Seq(1)).await;
        let reply = full.answer(&read).await.unwrap();
        let timers: DeviceTimers = serde_json::from_value(reply.body).unwrap();
        assert_eq!(timers.timers.len(), 1);
    }

    /// Here each read that a notice asks for writes, and that save is refused
    /// too, as in a browser that stays full.
    #[tokio::test]
    async fn a_second_failed_save_is_told_once_and_later() {
        let (copy, store, _dir) = full_copy();
        let told = Arc::new(AtomicUsize::new(0));
        copy.lists_notice().set({
            let told = told.clone();
            let copy = Arc::downgrade(&copy);
            move |()| {
                told.fetch_add(1, Ordering::SeqCst);
                if store.saved().now_or_never().unwrap().is_err() {
                    copy.upgrade().unwrap().tell_to_read_again();
                }
            }
        });
        copy.tell_to_read_again();
        copy.tell_to_read_again();
        assert_eq!(told.load(Ordering::SeqCst), 1);

        // Long enough for several waits: it is told once more, and it ends.
        tokio::time::sleep(copy.read_again_wait * 6).await;
        assert_eq!(told.load(Ordering::SeqCst), 2);

        // A later failure is told at once again.
        copy.tell_to_read_again();
        assert_eq!(told.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn a_change_the_server_did_not_answer_waits_and_a_later_result_is_told() {
        use heem_protocol::sync::Accepted;

        let (copy, store, _dir) = offline_copy();
        let told = Arc::new(Mutex::new(Vec::new()));
        copy.settings_notice().set({
            let told = told.clone();
            move |results| told.lock().unwrap().push(results)
        });
        // Offline (no session): answered `Waiting` at once, not after the wait.
        let saved = tokio::time::timeout(
            Duration::from_secs(5),
            copy.save(DeviceSettingsSave {
                changes: vec![DeviceSettingChange {
                    owner: SettingOwner::Household,
                    setting_key: "interface_language".into(),
                    value: json!("en"),
                    based_on_version: None,
                }],
            }),
        )
        .await
        .expect("an offline save does not wait");
        assert_eq!(saved.results[0].outcome, DeviceSettingSaveOutcome::Waiting);
        // The change is kept, and the page reads it back as waiting.
        let waiting = copy.settings().await.unwrap().waiting_changes;
        assert_eq!(waiting.len(), 1);
        assert_eq!(waiting[0].setting_key, "interface_language");
        // Every window is told that a change waits.
        assert_eq!(std::mem::take(&mut *told.lock().unwrap()), vec![vec![]]);
        let change = OutboxStore::waiting(&*store)
            .await
            .unwrap()
            .remove(0)
            .change;

        let result = PushResult {
            accepted: vec![Accepted {
                change,
                seq: Seq(4),
            }],
            refused: vec![],
        };
        copy.sync_handled(
            &Envelope::new(heem_protocol::MessageId(2), &result).unwrap(),
            &[],
        )
        .await;
        let told = told.lock().unwrap();
        assert_eq!(told.len(), 1);
        assert_eq!(told[0][0].setting_key, "interface_language");
        assert_eq!(
            told[0][0].outcome,
            DeviceSettingSaveOutcome::Applied {
                version: Version(4)
            }
        );
    }

    #[tokio::test]
    async fn a_sign_in_sets_the_own_person_and_the_household_answer_is_mapped() {
        let (copy, _store, _dir) = offline_copy();
        let welcome = |person: Option<&str>| Welcome {
            version: heem_protocol::session::PROTOCOL_VERSION,
            server_version: "1".into(),
            household_name: "Home".into(),
            device: Some(DeviceId("d1".into())),
            person: person.map(|id| PersonId(id.into())),
            role: None,
        };
        copy.on_server_text(&text_of(&welcome(Some("p1"))));
        let people = copy.people().await.people;
        assert_eq!(people.len(), 1);
        assert_eq!(people[0].person_id, PersonId("p1".into()));
        assert_eq!(people[0].name, None);
        assert!(!people[0].has_photo);

        copy.on_server_text(&text_of(&HouseholdPeople {
            people: vec![HouseholdMember {
                person: PersonId("p2".into()),
                name: Some("Sam".into()),
                accent: Some(json!("teal")),
                has_photo: true,
            }],
        }));
        let people = copy.people().await.people;
        assert_eq!(people[0].person_id, PersonId("p2".into()));
        assert_eq!(people[0].name.as_deref(), Some("Sam"));
        assert_eq!(people[0].accent, Some(json!("teal")));
        assert!(people[0].has_photo);

        // A sign-in without a person clears the person and the cached household.
        copy.on_server_text(&text_of(&welcome(None)));
        assert!(copy.people().await.people.is_empty());
    }

    #[tokio::test]
    async fn a_kept_photo_is_answered_without_a_connection() {
        let (copy, store, _dir) = offline_copy();
        store
            .keep_person_photo(None, "p1", "image/png", &[0, 1, 2])
            .await
            .unwrap();
        let photo = copy.photo(PersonId("p1".into())).await.unwrap();
        assert_eq!(photo.content_type.as_deref(), Some("image/png"));
        assert_eq!(photo.photo_base64.as_deref(), Some("AAEC"));
        let none = copy.photo(PersonId("p2".into())).await.unwrap();
        assert_eq!(none.photo_base64, None);
    }

    #[tokio::test]
    async fn a_photo_is_a_private_file_and_a_forgotten_sign_in_removes_it() {
        use heem_core::ports::storage::SignInStore;

        let (_copy, store, dir) = offline_copy();
        store
            .keep_person_photo(None, "p1", "image/png", &[0, 1, 2])
            .await
            .unwrap();
        let file = dir.path().join("person_photos").join("p1.photo");
        assert_eq!(std::fs::read(&file).unwrap(), [0, 1, 2]);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        assert!(store.has_kept_person_photo("p1"));

        SignInStore::forget(&*store).await.unwrap();
        assert!(!store.has_kept_person_photo("p1"));
        assert_eq!(store.kept_person_photo("p1").await.unwrap(), None);
        assert!(!file.exists());
    }

    #[tokio::test]
    async fn a_forgotten_sign_in_drops_the_household_and_a_late_answer_is_not_kept() {
        let (copy, store, _dir) = offline_copy();
        let answer = text_of(&HouseholdPeople {
            people: vec![HouseholdMember {
                person: PersonId("p2".into()),
                name: Some("Sam".into()),
                accent: None,
                has_photo: false,
            }],
        });
        copy.on_server_text(&answer);
        assert_eq!(copy.people().await.people.len(), 1);

        futures::executor::block_on(heem_core::ports::storage::SignInStore::forget(&*store))
            .unwrap();
        copy.sign_in_forgotten().await;
        assert!(copy.people().await.people.is_empty());
        // An answer that was on its way is not kept without a sign-in.
        copy.on_server_text(&answer);
        assert!(copy.people().await.people.is_empty());
    }

    #[tokio::test]
    async fn a_photo_the_store_cannot_read_is_a_failed_read_not_an_absent_photo() {
        let (copy, store, dir) = offline_copy();
        store
            .keep_person_photo(None, "p1", "image/png", &[0, 1, 2])
            .await
            .unwrap();
        // The file is gone and something that cannot be read stands in its place.
        let file = dir.path().join("person_photos").join("p1.photo");
        std::fs::remove_file(&file).unwrap();
        std::fs::create_dir(&file).unwrap();
        let read = DevicePersonPhotoRead {
            person_id: PersonId("p1".into()),
        };
        let reply = copy
            .answer(&Envelope::new(heem_protocol::MessageId(1), &read).unwrap())
            .await
            .unwrap();
        assert_eq!(reply.kind, "device_copy.read_failed");
    }

    #[tokio::test]
    async fn only_the_answer_to_a_read_wakes_that_read() {
        let (copy, _store, _dir) = offline_copy();
        let (older, mut older_woken) = oneshot::channel();
        let (newer, mut newer_woken) = oneshot::channel();
        {
            let mut waiting = lock(&copy.people_waiting);
            waiting.waiters.push((MessageId(4), older));
            waiting.waiters.push((MessageId(5), newer));
        }
        let answer = |re: u32| {
            let mut envelope =
                Envelope::new(MessageId(90 + re), &HouseholdPeople { people: vec![] }).unwrap();
            envelope.re = Some(MessageId(re));
            envelope.to_json().unwrap()
        };
        copy.on_server_text(&answer(4));
        assert!(older_woken.try_recv().unwrap().is_some());
        assert!(newer_woken.try_recv().unwrap().is_none());
        copy.on_server_text(&answer(5));
        assert!(newer_woken.try_recv().unwrap().is_some());
    }

    #[tokio::test]
    async fn a_refused_change_of_an_earlier_run_is_told_with_its_owner_and_key() {
        use heem_protocol::sync::RefusedChange;

        let (copy, _store, _dir) = offline_copy();
        let told = Arc::new(Mutex::new(Vec::new()));
        copy.settings_notice().set({
            let told = told.clone();
            move |results| told.lock().unwrap().push(results)
        });
        // Nothing waits in memory: the app was closed and reopened.
        let change = Change {
            change: ChangeId("setting-1-0".into()),
            log: LogId::Household,
            record_key: None,
            based_on: None,
            creates_record: false,
            kind: SETTING_CHANGED.to_owned(),
            data: serde_json::to_value(SettingChanged {
                owner: settings::SettingOwner::Household,
                setting_key: "interface_language".into(),
                value: json!("nl"),
            })
            .unwrap(),
        };
        let refusal = RefusedChange {
            change: change.change.clone(),
            current: json!({ "value": "en" }),
            version: Version(7),
            reason: None,
        };
        let result = PushResult {
            accepted: vec![],
            refused: vec![refusal.clone()],
        };
        copy.sync_handled(
            &Envelope::new(MessageId(2), &result).unwrap(),
            &[(change, refusal)],
        )
        .await;
        let told = told.lock().unwrap();
        assert_eq!(told.len(), 1);
        assert_eq!(told[0][0].owner, SettingOwner::Household);
        assert_eq!(told[0][0].setting_key, "interface_language");
        assert_eq!(
            told[0][0].outcome,
            DeviceSettingSaveOutcome::Stale {
                current_value: json!("en"),
                current_version: Version(7)
            }
        );
    }

    async fn sync_state_of(copy: &DeviceCopy) -> DeviceSyncState {
        let read = Envelope::new(heem_protocol::MessageId(1), &DeviceSyncStateRead {}).unwrap();
        let reply = copy.answer(&read).await.unwrap();
        serde_json::from_value(reply.body).unwrap()
    }

    #[tokio::test]
    async fn a_list_written_offline_waits_until_the_push_result() {
        use heem_protocol::device_copy::{DeviceListCreate, DeviceListSaved};
        use heem_protocol::sync::Accepted;

        let (copy, _store, _dir) = offline_copy();
        let told = Arc::new(AtomicUsize::new(0));
        copy.sync_state_notice().set({
            let told = told.clone();
            move |()| {
                told.fetch_add(1, Ordering::SeqCst);
            }
        });
        let create = DeviceListCreate {
            list_name: "Groceries".into(),
            list_kind: "checklist".into(),
            private: false,
        };
        let create = Envelope::new(heem_protocol::MessageId(1), &create).unwrap();
        let reply = copy.answer(&create).await.unwrap();
        let saved: DeviceListSaved = serde_json::from_value(reply.body).unwrap();

        let waiting = sync_state_of(&copy).await.waiting_changes;
        assert_eq!(waiting.len(), 1);
        assert_eq!(
            waiting[0].record_key,
            Some(format!("list:{}", saved.list_id.0))
        );
        assert_eq!(told.load(Ordering::SeqCst), 1);

        copy.sync
            .on_push_result(PushResult {
                accepted: vec![Accepted {
                    change: waiting[0].change_id.clone(),
                    seq: Seq(1),
                }],
                refused: vec![],
            })
            .await
            .unwrap();
        assert!(sync_state_of(&copy).await.waiting_changes.is_empty());
        assert_eq!(told.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn the_copy_has_a_time_once_home_sent_everything() {
        let (copy, store, dir) = offline_copy();
        let time = async || sync_state_of(&copy).await.copy_up_to_date_at;
        let followed = Envelope::new(MessageId(1), &Followed {}).unwrap();
        // A connection that never signed in sets no time, and neither does one
        // that ends before home sent everything.
        copy.on_session_event(&SessionEvent::Ended(SessionId(1)));
        copy.on_session_event(&SessionEvent::SignedIn(SessionId(2)));
        assert_eq!(time().await, None);
        copy.on_session_event(&SessionEvent::Ended(SessionId(2)));
        assert_eq!(time().await, None);

        copy.on_session_event(&SessionEvent::SignedIn(SessionId(2)));
        copy.sync_handled(&followed, &[]).await;
        assert!(time().await.is_some());
        copy.on_session_event(&SessionEvent::Ended(SessionId(2)));
        assert!(time().await.is_some());

        // Events that are missed later: the time stands, also at the end.
        copy.on_session_event(&SessionEvent::SignedIn(SessionId(5)));
        copy.sync_handled(&followed, &[]).await;
        let followed_at = store.up_to_date_at().unwrap();
        tokio::time::sleep(Duration::from_millis(5)).await;
        copy.events_missed();
        assert_eq!(time().await, followed_at);
        copy.on_session_event(&SessionEvent::Ended(SessionId(5)));
        assert_eq!(time().await, followed_at);
        let ended_at = followed_at.expect("the time the copy followed");

        tokio::time::sleep(Duration::from_millis(5)).await;
        copy.on_session_event(&SessionEvent::Ended(SessionId(3)));
        assert_eq!(time().await, Some(ended_at));
        // The next connection keeps it until it too got everything.
        copy.on_session_event(&SessionEvent::SignedIn(SessionId(4)));
        assert_eq!(time().await, Some(ended_at));
        copy.on_session_event(&SessionEvent::Ended(SessionId(4)));
        assert_eq!(time().await, Some(ended_at));

        // After a restart of the app the time is still known.
        let reopened = Arc::new(DeviceStore::open(dir.path().join("device.sqlite")).unwrap());
        let restarted_copy = DeviceCopy::new(reopened, Arc::new(OfflineHost));
        let kept = sync_state_of(&restarted_copy).await.copy_up_to_date_at;
        assert_eq!(kept, Some(ended_at));

        // It goes with the sync state.
        heem_core::ports::storage::SignInStore::forget(&*store)
            .await
            .unwrap();
        copy.sign_in_forgotten().await;
        assert_eq!(time().await, None);
    }

    #[tokio::test]
    async fn saved_events_that_touch_settings_tell_the_page_to_read_again() {
        let (copy, _store, _dir) = offline_copy();
        let told = Arc::new(Mutex::new(0));
        copy.settings_notice().set({
            let told = told.clone();
            move |_| *told.lock().unwrap() += 1
        });
        let events = |kind: &str| {
            let events = Events {
                log: LogId::Household,
                events: vec![LogEvent {
                    seq: Seq(1),
                    kind: kind.to_owned(),
                    record_key: None,
                    by: None,
                    at: heem_protocol::ids::Timestamp(0),
                    data: json!({}),
                }],
            };
            Envelope::new(MessageId(3), &events).unwrap()
        };
        copy.sync_handled(&events("timer.set"), &[]).await;
        assert_eq!(*told.lock().unwrap(), 0);
        copy.sync_handled(&events(SETTING_CHANGED), &[]).await;
        assert_eq!(*told.lock().unwrap(), 1);
    }

    #[tokio::test]
    async fn a_synced_setting_lands_in_the_table_and_a_later_version_replaces_it() {
        use heem_core::ports::storage::SavedEventStore;

        let (copy, store, _dir) = offline_copy();
        let event = |seq: u64, value: serde_json::Value| LogEvent {
            seq: Seq(seq),
            kind: SETTING_CHANGED.to_owned(),
            record_key: Some("setting/household/language".to_owned()),
            by: None,
            at: heem_protocol::ids::Timestamp(0),
            data: serde_json::to_value(SettingChanged {
                owner: settings::SettingOwner::Household,
                setting_key: "language".to_owned(),
                value,
            })
            .unwrap(),
        };
        SavedEventStore::save(&*store, &LogId::Household, vec![event(3, json!("en"))])
            .await
            .unwrap();
        let held = copy.settings().await.unwrap().settings;
        assert_eq!(held.len(), 1);
        assert_eq!(held[0].value, json!("en"));
        assert_eq!(held[0].version, Version(3));

        SavedEventStore::save(&*store, &LogId::Household, vec![event(5, json!("nl"))])
            .await
            .unwrap();
        let held = copy.settings().await.unwrap().settings;
        assert_eq!(held.len(), 1);
        assert_eq!(held[0].value, json!("nl"));
        assert_eq!(held[0].version, Version(5));
    }

    #[tokio::test]
    async fn delivered_notifications_from_the_server_are_kept_and_answered() {
        use heem_protocol::notifications::{
            Arrival, Notification, NotificationId, NotificationKind, NotificationOwner, Section,
        };

        let (copy, store, _dir) = offline_copy();
        let notification = |id: &str, title: &str| Notification {
            notification_id: NotificationId(id.to_owned()),
            owner: NotificationOwner::Household,
            kind: NotificationKind::Notification,
            source_name: "assistant".to_owned(),
            title: title.to_owned(),
            body: String::new(),
            arrived_at: heem_protocol::ids::Timestamp(7),
            section: Section::NeedsAttention,
            needs_answer: false,
            seen_by: vec![],
            snoozed_until: None,
            answer_text: None,
            forwarded_from: None,
            waiting_for_source: false,
            timer_ring: None,
            has_login_code: false,
            approval_view: None,
            list_ref: None,
            feedback_report_key: None,
            reply_may_have_gone_out: false,
        };
        copy.on_server_text(&text_of(&NotificationDelivered {
            notification: notification("n1", "first"),
            delivery_id: DeliveryId("d1".to_owned()),
            arrival: Arrival::Silent,
            owner_only: false,
        }));
        copy.on_server_text(&text_of(&NotificationChanged {
            notification: notification("n1", "changed"),
            delivery_id: DeliveryId("d2".to_owned()),
        }));
        copy.on_server_text(&text_of(&NotificationDelivered {
            notification: notification("n2", "gone"),
            delivery_id: DeliveryId("d3".to_owned()),
            arrival: Arrival::Silent,
            owner_only: false,
        }));
        copy.on_server_text(&text_of(&NotificationRemoved {
            notification_id: NotificationId("n2".to_owned()),
            delivery_id: DeliveryId("d4".to_owned()),
        }));
        let read = Envelope::new(MessageId(1), &DeviceNotificationsRead {}).unwrap();
        let reply = copy.answer(&read).await.unwrap();
        assert_eq!(reply.kind, DeviceNotifications::TYPE);
        let answered: DeviceNotifications = serde_json::from_value(reply.body).unwrap();
        assert_eq!(answered.notifications.len(), 1);
        assert_eq!(answered.notifications[0].title, "changed");

        // Each written one waits for its confirmation, and its receipt goes
        // again on a new connection until the confirmation comes.
        let ids = |names: &[&str]| -> Vec<DeliveryId> {
            names
                .iter()
                .map(|name| DeliveryId((*name).to_owned()))
                .collect()
        };
        assert_eq!(
            store.unconfirmed_receipts().unwrap(),
            ids(&["d1", "d2", "d3", "d4"])
        );
        copy.on_server_text(&text_of(&NotificationsConfirmed {
            delivery_ids: ids(&["d1", "d3"]),
        }));
        assert_eq!(store.unconfirmed_receipts().unwrap(), ids(&["d2", "d4"]));
    }

    /// [`offline_copy`] in a place that takes no save any more.
    fn full_copy() -> (Arc<DeviceCopy>, Arc<DeviceStore>, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let mut store = DeviceStore::open(dir.path().join("device.sqlite")).unwrap();
        store.keep_person_with_sign_in(Some(&PersonId("p1".into())));
        sign_in(&store, "credential");
        store.refuse_saves();
        let store = Arc::new(store);
        let mut copy = DeviceCopy::new(store.clone(), Arc::new(OfflineHost));
        copy.read_again_wait = Duration::from_millis(300);
        (Arc::new(copy), store, dir)
    }

    #[tokio::test]
    async fn a_list_write_that_is_not_stored_is_answered_as_not_saved() {
        use heem_protocol::device_copy::{DeviceListCreate, DeviceListSaved};

        // The same write is saved in a place that takes it.
        for full in [false, true] {
            let (copy, _store, _dir) = if full { full_copy() } else { offline_copy() };
            let told = Arc::new(AtomicUsize::new(0));
            copy.lists_notice().set({
                let told = told.clone();
                move |()| {
                    told.fetch_add(1, Ordering::SeqCst);
                }
            });
            let create = DeviceListCreate {
                list_name: "Camping".into(),
                list_kind: "checklist".into(),
                private: false,
            };
            let create = Envelope::new(MessageId(1), &create).unwrap();
            let reply = copy.answer(&create).await.unwrap();
            let saved: DeviceListSaved = serde_json::from_value(reply.body).unwrap();
            assert_eq!(saved.saved, !full);
            assert_eq!(told.load(Ordering::SeqCst), usize::from(!full));
        }
    }

    #[tokio::test]
    async fn a_notification_that_is_not_stored_sends_no_receipt() {
        use heem_bridge::relay::SessionSender;
        use heem_core::fakes::FakeNetwork;
        use heem_core::ports::network::Network;
        use heem_protocol::notifications::NotificationRemoved;

        let network = FakeNetwork::new();
        for (full, delivery) in [(false, "d1"), (true, "d2")] {
            let (copy, store, _dir) = if full { full_copy() } else { offline_copy() };
            let connection = network.connect("wss://home.local").await.unwrap();
            let mut server = network.take_server_end().unwrap();
            let sender = SessionSender::for_test(Arc::from(connection));
            copy.on_session_event(&SessionEvent::Started(sender));
            copy.on_server_text(&text_of(&NotificationRemoved {
                notification_id: heem_protocol::notifications::NotificationId("n1".into()),
                delivery_id: DeliveryId(delivery.to_owned()),
            }));
            if full {
                // Nothing was started: the refusal is known before this returns.
                assert!(server.try_recv().is_none());
                assert!(store.unconfirmed_receipts().unwrap().is_empty());
            } else {
                // The same message does send one when it is stored.
                let sent = tokio::time::timeout(Duration::from_secs(5), server.recv());
                assert!(sent.await.unwrap().is_some());
            }
        }
    }

    #[tokio::test]
    async fn a_notification_after_the_sign_in_was_forgotten_is_not_kept() {
        use heem_core::ports::storage::SignInStore;
        use heem_protocol::notifications::{
            Arrival, Notification, NotificationId, NotificationKind, NotificationOwner, Section,
        };

        let (copy, store, _dir) = offline_copy();
        futures::executor::block_on(SignInStore::forget(&*store)).unwrap();
        copy.on_server_text(&text_of(&NotificationDelivered {
            notification: Notification {
                notification_id: NotificationId("late".to_owned()),
                owner: NotificationOwner::Household,
                kind: NotificationKind::Notification,
                source_name: "assistant".to_owned(),
                title: "late".to_owned(),
                body: String::new(),
                arrived_at: heem_protocol::ids::Timestamp(7),
                section: Section::NeedsAttention,
                needs_answer: false,
                seen_by: vec![],
                snoozed_until: None,
                answer_text: None,
                forwarded_from: None,
                waiting_for_source: false,
                timer_ring: None,
                has_login_code: false,
                approval_view: None,
                list_ref: None,
                feedback_report_key: None,
                reply_may_have_gone_out: false,
            },
            delivery_id: DeliveryId("d-late".to_owned()),
            arrival: Arrival::Silent,
            owner_only: false,
        }));
        assert!(store.delivered_notifications().unwrap().is_empty());
        // Not written, so its receipt never goes again: the server sends it.
        assert!(store.unconfirmed_receipts().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_message_that_only_mentions_notifications_is_handled_by_its_type() {
        let (copy, _store, _dir) = offline_copy();
        copy.on_server_text(&text_of(&HouseholdPeople {
            people: vec![HouseholdMember {
                person: PersonId("p2".into()),
                name: Some("Manage notifications.".into()),
                accent: None,
                has_photo: false,
            }],
        }));
        let people = copy.people().await.people;
        assert_eq!(people.len(), 1);
        assert_eq!(people[0].name.as_deref(), Some("Manage notifications."));
    }

    #[tokio::test]
    async fn the_identity_is_answered_from_the_store_and_empty_after_forgetting() {
        use heem_core::figures::port::AssistantFigureStore;
        use heem_protocol::figure_files::{AssistantFigure, FigurePackageRef};
        use heem_protocol::ids::DeviceId;

        let (copy, store, _dir) = offline_copy();
        assert_eq!(copy.identity().unwrap().device_id, None);
        store
            .keep_signed_in_device(&DeviceId("d1".into()), 1)
            .unwrap();
        store
            .keep_signed_in_person(Some(&PersonId("p1".into())))
            .unwrap();
        store.replace_assistant_figures(&[AssistantFigure {
            assistant_id: AssistantId("a1".into()),
            figure: Some(FigurePackageRef {
                figure_id: "axolotl".into(),
                figure_version: "1".into(),
                package_hash: "ab12".into(),
                choices: Default::default(),
            }),
        }]);
        let identity = copy.identity().unwrap();
        assert_eq!(identity.device_id, Some(DeviceId("d1".into())));
        assert_eq!(identity.person_id, Some(PersonId("p1".into())));
        assert_eq!(identity.assistant_id, Some(AssistantId("a1".into())));

        futures::executor::block_on(heem_core::ports::storage::SignInStore::forget(&*store))
            .unwrap();
        copy.sign_in_forgotten().await;
        let identity = copy.identity().unwrap();
        assert_eq!(identity.device_id, None);
        assert_eq!(identity.person_id, None);
    }

    #[tokio::test]
    async fn forgetting_the_sign_in_clears_the_figures_and_refuses_a_late_photo() {
        use heem_core::figures::port::AssistantFigureStore;
        use heem_protocol::figure_files::{AssistantFigure, FigurePackageRef};
        use heem_protocol::ids::DeviceId;

        let (copy, store, _dir) = offline_copy();
        store
            .keep_signed_in_device(&DeviceId("d1".into()), 1)
            .unwrap();
        store.replace_assistant_figures(&[AssistantFigure {
            assistant_id: AssistantId("a1".into()),
            figure: Some(FigurePackageRef {
                figure_id: "axolotl".into(),
                figure_version: "1".into(),
                package_hash: "ab12".into(),
                choices: Default::default(),
            }),
        }]);
        let generation = store.signed_in_generation().unwrap();
        futures::executor::block_on(heem_core::ports::storage::SignInStore::forget(&*store))
            .unwrap();
        copy.sign_in_forgotten().await;
        assert!(store.assistant_figures().is_empty());
        // A photo fetched for the forgotten sign-in is not written.
        let kept = store
            .keep_person_photo(generation.as_ref(), "p1", "image/png", &[0, 1, 2])
            .await
            .unwrap();
        assert!(!kept);
        assert!(!store.has_kept_person_photo("p1"));
    }

    #[tokio::test]
    async fn the_kept_person_and_its_photo_are_listed_offline_after_a_restart() {
        let (copy, store, _dir) = offline_copy();
        store
            .keep_signed_in_person(Some(&PersonId("p1".into())))
            .unwrap();
        store
            .keep_person_photo(None, "p1", "image/png", &[0, 1, 2])
            .await
            .unwrap();
        // A fresh core: nothing told this run.
        let people = copy.people().await.people;
        assert_eq!(people.len(), 1);
        assert_eq!(people[0].person_id, PersonId("p1".into()));
        assert!(people[0].has_photo);
    }

    #[tokio::test]
    async fn a_person_told_before_the_sign_in_was_kept_is_kept_afterwards() {
        let dir = tempfile::tempdir().unwrap();
        let store = Arc::new(DeviceStore::open(dir.path().join("device.sqlite")).unwrap());
        let copy = DeviceCopy::new(store.clone(), Arc::new(OfflineHost));
        copy.on_server_text(&text_of(&Welcome {
            version: heem_protocol::session::PROTOCOL_VERSION,
            server_version: "1".into(),
            household_name: "Home".into(),
            device: Some(DeviceId("d1".into())),
            person: Some(PersonId("p1".into())),
            role: None,
        }));
        assert_eq!(store.signed_in_person().unwrap(), None);
        sign_in(&store, "credential");
        let empty = Events {
            log: LogId::Household,
            events: Vec::new(),
        };
        copy.sync_handled(&Envelope::new(MessageId(1), &empty).unwrap(), &[])
            .await;
        assert_eq!(
            store.signed_in_person().unwrap(),
            Some(PersonId("p1".into()))
        );
    }

    #[tokio::test]
    async fn a_removed_personal_device_is_not_taken_for_a_household_device() {
        let dir = tempfile::tempdir().unwrap();
        let store = Arc::new(DeviceStore::open(dir.path().join("device.sqlite")).unwrap());
        sign_in(&store, "credential");
        let copy = DeviceCopy::new(store.clone(), Arc::new(OfflineHost));
        let welcome = |device: Option<&str>, person: Option<&str>| {
            text_of(&Welcome {
                version: heem_protocol::session::PROTOCOL_VERSION,
                server_version: "1".into(),
                household_name: "Home".into(),
                device: device.map(|id| DeviceId(id.into())),
                person: person.map(|id| PersonId(id.into())),
                role: None,
            })
        };
        // Nothing kept yet is not a household device.
        assert!(!store.signed_in_household().unwrap());
        copy.on_server_text(&welcome(Some("d1"), Some("p1")));
        copy.on_server_text(&welcome(None, None));
        assert_eq!(store.signed_in_person().unwrap(), None);
        assert!(!store.signed_in_household().unwrap());
        assert_eq!(copy.identity().unwrap().person_id, None);
        assert_eq!(copy.identity().unwrap().household, None);
        copy.on_server_text(&welcome(Some("d1"), None));
        assert!(store.signed_in_household().unwrap());
        assert_eq!(copy.identity().unwrap().household, Some(true));
    }

    #[tokio::test]
    async fn every_queued_change_has_its_own_random_id() {
        let (copy, _store, _dir) = offline_copy();
        let change = DeviceSettingChange {
            owner: SettingOwner::Household,
            setting_key: "interface_language".into(),
            value: json!("en"),
            based_on_version: None,
        };
        let (first, _) = copy.queue(&change).await.unwrap();
        let (second, _) = copy.queue(&change).await.unwrap();
        assert_ne!(first, second);
        let uuid = first.0.strip_prefix(SETTING_CHANGE_PREFIX).unwrap();
        assert!(uuid::Uuid::parse_str(uuid).is_ok());
    }

    /// Receipts go out again on a welcome that signs the device in, and not on
    /// one that does not know it.
    #[tokio::test]
    async fn a_welcome_without_a_device_sends_no_receipt() {
        use heem_bridge::Bridge;
        use heem_bridge::relay::RelayCore;
        use heem_core::fakes::FakeNetwork;
        use heem_core::ports::network::Frame;

        let (copy, store, _dir) = offline_copy();
        store
            .keep_unconfirmed_receipt(&DeliveryId("delivery-1".into()))
            .unwrap();
        let network = Arc::new(FakeNetwork::new());
        let (told, session) = (copy.clone(), copy.clone());
        let relay = Arc::new(
            RelayCore::new(network.clone(), "wss://home.local:8443/connection")
                .with_server_message_observer(move |text| {
                    told.on_server_text(text);
                })
                .with_session_observer(move |event| session.on_session_event(&event)),
        );
        let bridge = Bridge::new(relay.clone());
        let ui = bridge.ui();
        tokio::spawn(async move { relay.run(ui).await });
        let mut server = loop {
            if let Some(server) = network.take_server_end() {
                break server;
            }
            tokio::task::yield_now().await;
        };
        let welcome = |device: Option<&str>| {
            Frame::Text(text_of(&Welcome {
                version: heem_protocol::session::PROTOCOL_VERSION,
                server_version: "1".into(),
                household_name: "Home".into(),
                device: device.map(|id| DeviceId(id.into())),
                person: device.map(|_| PersonId("p1".into())),
                role: None,
            }))
        };
        for (device, receipts) in [(None, 0), (Some("d1"), 1)] {
            server.send(welcome(device)).unwrap();
            // Until the server hears nothing for a while.
            let mut count = 0;
            let quiet = Duration::from_millis(300);
            while let Ok(frame) = tokio::time::timeout(quiet, server.recv()).await {
                let Some(Frame::Text(text)) = frame else {
                    panic!("the connection closed");
                };
                count += usize::from(text.contains(NotificationsReceived::TYPE));
            }
            assert_eq!(count, receipts, "{device:?}");
        }
    }

    #[tokio::test]
    async fn a_failed_picture_download_is_retried_by_the_next_reconcile() {
        let (_copy, store, _dir) = offline_copy();
        let fail_second = Arc::new(Mutex::new(true));
        let fetch = |fail: Arc<Mutex<bool>>| {
            move |id: String| {
                let fail = fail.clone();
                async move {
                    if id == "pic2" && *fail.lock().unwrap() {
                        Err(PortError::unavailable("cut off"))
                    } else {
                        Ok(Some(("image/png".to_owned(), vec![1])))
                    }
                }
            }
        };
        let all: Vec<String> = ["pic1", "pic2", "pic3"].map(String::from).to_vec();
        let generation = store.signed_in_generation().unwrap();
        let wanted = Mutex::new(WallpaperWanted {
            generation: generation.clone(),
            gallery_id: "g1".into(),
            picture_ids: all.clone(),
            fetching: Vec::new(),
            connection: 0,
        });
        let run = |ids: Vec<String>, fail: Arc<Mutex<bool>>| {
            fetch_wallpaper_pictures(&store, &wanted, generation.as_ref(), "g1", ids, fetch(fail))
        };
        run(all, fail_second.clone()).await;
        let mut kept = store.kept_wallpaper_picture_ids().unwrap();
        kept.sort();
        assert_eq!(kept, ["pic1", "pic3"]);

        *fail_second.lock().unwrap() = false;
        run(vec!["pic2".into()], fail_second).await;
        let kept = store.kept_wallpaper_picture("pic2").await.unwrap();
        assert!(kept.is_some());

        // The gallery changed while a picture was downloading: it is not kept.
        lock(&wanted).gallery_id = "g2".into();
        run(vec!["pic9".into()], Arc::new(Mutex::new(false))).await;
        assert_eq!(store.kept_wallpaper_picture("pic9").await.unwrap(), None);
    }

    #[tokio::test]
    async fn an_ended_share_takes_the_shared_list_off_the_device() {
        use heem_core::ports::storage::SavedEventStore;

        let (copy, store, _dir) = offline_copy();
        store
            .keep_signed_in_person(Some(&PersonId("p1".into())))
            .unwrap();
        let theirs = LogId::Person(PersonId("sam".into()));
        let own = LogId::Person(PersonId("p1".into()));
        let handle = async |log: &LogId, seq: u64, record_key: Option<&str>, kind: &str, data| {
            let events = Events {
                log: log.clone(),
                events: vec![LogEvent {
                    seq: Seq(seq),
                    kind: kind.to_owned(),
                    record_key: record_key.map(str::to_owned),
                    by: Some(PersonId("sam".into())),
                    at: heem_protocol::ids::Timestamp(0),
                    data,
                }],
            };
            let envelope = Envelope::new(MessageId(1), &events).unwrap();
            copy.sync.on_events(events).await.unwrap();
            copy.sync_handled(&envelope, &[]).await;
        };
        let share = |may_change: bool| {
            json!({ "owner": "sam", "record_key": "list:l1", "shared_with": "p1",
                    "may_change": may_change })
        };
        handle(&own, 1, None, "share.started", share(false)).await;
        handle(
            &theirs,
            1,
            Some("list:l1"),
            "list.created",
            json!({ "list_id": "l1", "list_name": "Plan", "list_kind": "note" }),
        )
        .await;
        assert_eq!(store.stored_lists().unwrap().len(), 1);

        // It is shared to look at, and then to change: a line is written only then.
        let person = PersonId("p1".into());
        let read = || device_lists::read(&store, Some(&person)).unwrap();
        let add = async || {
            let add = heem_protocol::device_copy::DeviceListItemAdd {
                list_id: heem_protocol::ids::ListId("l1".into()),
                item_text: "tent".into(),
            };
            let message = Envelope::new(MessageId(1), &add).unwrap();
            let own_person = Some(person.clone());
            device_list_writes::answer(
                &store,
                &copy.sync,
                own_person,
                &copy.lists_notice,
                &message,
            )
            .await;
            copy.sync.waiting().await.unwrap().len()
        };
        let list = read().lists.remove(0);
        assert_eq!((list.shared_by_owner, list.may_change), (true, false));
        assert_eq!(add().await, 0);
        handle(&own, 2, None, "share.started", share(true)).await;
        assert!(read().lists[0].may_change);
        assert_eq!(add().await, 1);

        // A change of the person's own was refused: the card shows what Sam wrote.
        let rename = heem_core::lists::rename_list_change(
            ChangeId("rename".into()),
            theirs.clone(),
            &heem_protocol::ids::ListId("l1".into()),
            "Mine",
            Version(1),
            None,
        );
        copy.sync.change(rename).await.unwrap();
        copy.sync
            .on_push_result(PushResult {
                accepted: Vec::new(),
                refused: vec![RefusedChange {
                    change: ChangeId("rename".into()),
                    current: json!({ "list_name": "Secret plan" }),
                    version: Version(2),
                    reason: None,
                }],
            })
            .await
            .unwrap();
        let card = || store.refused_changes().unwrap().remove(0).0;
        assert!(card().standing.is_some());

        handle(
            &own,
            3,
            None,
            SHARE_ENDED,
            json!({ "owner": "sam", "record_key": "list:l1", "shared_with": "p1" }),
        )
        .await;
        assert!(store.stored_lists().unwrap().is_empty());
        // The page is told which list went, until it says that it showed that one.
        let seen = |id: &str| {
            let list = heem_protocol::ids::ListId(id.into());
            store.forget_ended_list_shares(&[list]).unwrap();
        };
        seen("another");
        assert_eq!(read().ended_shares[0].list_name, "Plan");
        seen("l1");
        device_lists::fold_saved(&store, &copy.sync).await.unwrap();
        assert!(read().ended_shares.is_empty());
        // Only the person's own words are left on it.
        let card = card();
        assert_eq!((card.standing, card.record_name), (None, None));
        assert_eq!(card.own.fields["list_name"], json!("Mine"));
        assert!(
            SavedEventStore::after(&*store, &theirs, Seq(0))
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn a_shared_list_that_goes_to_the_household_stays_and_is_no_ended_share() {
        let (copy, store, _dir) = offline_copy();
        let person = PersonId("p1".into());
        store.keep_signed_in_person(Some(&person)).unwrap();
        let own = LogId::Person(person.clone());
        let theirs = LogId::Person(PersonId("sam".into()));
        let handle = async |log: &LogId, seq: u64, record_key: Option<&str>, kind: &str, data| {
            let events = Events {
                log: log.clone(),
                events: vec![LogEvent {
                    seq: Seq(seq),
                    kind: kind.to_owned(),
                    record_key: record_key.map(str::to_owned),
                    by: Some(PersonId("sam".into())),
                    at: heem_protocol::ids::Timestamp(seq as i64),
                    data,
                }],
            };
            let envelope = Envelope::new(MessageId(1), &events).unwrap();
            copy.sync.on_events(events).await.unwrap();
            copy.sync_handled(&envelope, &[]).await;
        };
        let share = json!({ "owner": "sam", "record_key": "list:l1", "shared_with": "p1",
                            "may_change": true });
        handle(&own, 1, None, "share.started", share).await;
        let list = json!({ "list_id": "l1", "list_name": "Plan", "list_kind": "note" });
        let key = Some("list:l1");
        handle(&theirs, 1, key, "list.created", list).await;

        // The person's own log comes first: the list is still on its way.
        let ended = json!({ "owner": "sam", "record_key": "list:l1", "shared_with": "p1",
                            "moved_to_household": true });
        handle(&own, 2, None, SHARE_ENDED, ended).await;
        let read = || device_lists::read(&store, Some(&person)).unwrap();
        assert!(read().lists[0].may_change);
        assert!(read().ended_shares.is_empty());

        let arrival = json!({ "list_id": "l1", "list_name": "Plan", "list_kind": "note",
                              "created_at": 1, "items": [] });
        let household = LogId::Household;
        handle(&household, 2, key, "list.moved_in", arrival).await;
        let now = read();
        assert_eq!(now.lists[0].owner, None);
        assert!(now.lists[0].shared_with.is_empty() && now.ended_shares.is_empty());

        // Its owner makes it private again: it goes, as nobody shares it.
        let away = json!({ "list_id": "l1", "to_log": { "person": "sam" } });
        handle(&household, 3, key, "list.moved_out", away).await;
        assert!(read().lists.is_empty());
    }

    #[tokio::test]
    async fn a_kept_wallpaper_picture_is_read_offline_and_a_removed_one_is_dropped() {
        use heem_core::ports::storage::SavedEventStore;

        let (copy, store, _dir) = offline_copy();
        let event = |seq: u64, kind: &str, data: serde_json::Value| LogEvent {
            seq: Seq(seq),
            kind: kind.to_owned(),
            record_key: None,
            by: None,
            at: heem_protocol::ids::Timestamp(0),
            data,
        };
        let added = |seq: u64, picture: &str| {
            event(
                seq,
                "gallery.picture_added",
                json!({ "gallery_id": "g1", "picture_id": picture,
                        "picture_path": format!("/wallpapers/pictures/{picture}"),
                        "added_by": "p1" }),
            )
        };
        let events = vec![
            event(
                1,
                "gallery.saved",
                json!({ "gallery_id": "g1", "gallery_name": "House",
                        "change_every_minutes": 15, "members_may_add": false }),
            ),
            added(2, "pic1"),
            added(3, "pic2"),
            event(
                4,
                SETTING_CHANGED,
                serde_json::to_value(SettingChanged {
                    owner: settings::SettingOwner::Household,
                    setting_key: "wallpaper_gallery_id".to_owned(),
                    value: json!("g1"),
                })
                .unwrap(),
            ),
        ];
        SavedEventStore::save(&*store, &LogId::Household, events)
            .await
            .unwrap();
        let generation = store.signed_in_generation().unwrap();
        store
            .keep_wallpaper_picture(
                generation.as_ref(),
                "g1",
                "pic1",
                "image/png",
                &[0, 1, 2],
                || true,
            )
            .await
            .unwrap();
        store
            .keep_wallpaper_picture(
                generation.as_ref(),
                "g1",
                "pic2",
                "image/png",
                &[3, 4, 5],
                || true,
            )
            .await
            .unwrap();
        // A picture that left the gallery meanwhile is not published.
        assert!(
            !store
                .keep_wallpaper_picture(
                    generation.as_ref(),
                    "g1",
                    "pic7",
                    "image/png",
                    &[9],
                    || { false }
                )
                .await
                .unwrap()
        );
        assert_eq!(store.kept_wallpaper_picture("pic7").await.unwrap(), None);

        // Home cannot be reached: the kept picture is answered.
        let picture = copy
            .wallpaper_picture(PictureId("pic1".into()))
            .await
            .unwrap();
        assert_eq!(picture.media_type.as_deref(), Some("image/png"));
        assert_eq!(picture.picture_base64.as_deref(), Some("AAEC"));

        // The picture leaves the gallery: it is dropped, the other stays.
        SavedEventStore::save(
            &*store,
            &LogId::Household,
            vec![event(
                5,
                "gallery.picture_removed",
                json!({ "gallery_id": "g1", "picture_id": "pic1" }),
            )],
        )
        .await
        .unwrap();
        copy.keep_wallpaper_pictures().await;
        assert_eq!(store.kept_wallpaper_picture("pic1").await.unwrap(), None);
        let kept = store.kept_wallpaper_picture("pic2").await.unwrap();
        assert!(kept.is_some());
        let gone = copy
            .wallpaper_picture(PictureId("pic1".into()))
            .await
            .unwrap();
        assert_eq!(gone.picture_base64, None);

        // A download fails, and the next connection has no new events: the
        // reconnect alone retries it, though the mark of the old download stays.
        store.drop_wallpaper_pictures_except(&[]).await.unwrap();
        let plan = copy.plan_wallpaper_fetch().await.expect("pic2 is missing");
        assert_eq!(plan.missing, ["pic2"]);
        fetch_wallpaper_pictures(
            &store,
            &copy.wallpaper_wanted,
            plan.generation.as_ref(),
            &plan.gallery_id,
            plan.missing,
            |_| async { Err(PortError::unavailable("cut off")) },
        )
        .await;
        assert_eq!(store.kept_wallpaper_picture("pic2").await.unwrap(), None);
        assert!(copy.plan_wallpaper_fetch().await.is_none());
        copy.wallpaper_connection_started();
        let plan = copy.plan_wallpaper_fetch().await.expect("retried");
        fetch_wallpaper_pictures(
            &store,
            &copy.wallpaper_wanted,
            plan.generation.as_ref(),
            &plan.gallery_id,
            plan.missing,
            |_| async { Ok(Some(("image/png".to_owned(), vec![7]))) },
        )
        .await;
        let kept = store.kept_wallpaper_picture("pic2").await.unwrap();
        assert!(kept.is_some());
    }
}
