# Timers, alarms and reminders

Part of [the server design](README.md).

Status: draft. Only the outline is decided.

## Design

- Timers, alarms and reminders are a system feature in the first release,
  with a [module](../modules/README.md) that gives an assistant the tools
  to set, list and cancel them.
- **The three differ in what they do:**

  | Kind | What it does |
  |---|---|
  | Timer | Counts down, then rings on a device until stopped |
  | Alarm | Rings on a device at a set time, until stopped |
  | Reminder | Is a notification at a set time, routed by the person's rules like any other. See [notifications and routing](notifications-and-routing.md) |

- Alarms and reminders can repeat, such as on every weekday.
- **A repeat is weekdays plus a time of day.** It is stored as one table
  row per weekday.
- **A ring reaches a device as a notification with its own kind** (timer
  or reminder). A kind is added to the notification send request, in a
  small pull request of its own.
- **After a restart, the server rings each timer, alarm or reminder that
  fell due while it was down, once.**
- **If the device that should ring is off or unreachable, it falls back
  like a notification.** It goes to the phone of the person who set it.
  If nobody was recognised, it goes to the other household devices. A
  device that holds its own copy still rings by itself when only the
  server is unreachable.
- **"The household devices" are the household devices that are connected
  when it rings.** The server cannot list devices that are not connected.
  If none is connected, it goes to the device it was set on, which gets
  it when it comes back.
- **A reminder set when nobody was recognised** goes to the household
  devices of the device it was set on.
- **Module tools:** `set_timer`, `set_alarm` and `set_reminder`, one set
  tool per kind, plus `list_timers` and `cancel_timer`.
- **The first package also lets a person stop a ringing timer or alarm**
  by acknowledging its notification.
- **One rings where it was set.** A person can ask for it to ring
  somewhere else, such as on their phone.
- **A timer, an alarm or a reminder is also made and changed by hand,** on any
  client, not only by an assistant. A change syncs like any other.
- **A running timer is an item in
  [Notifications](notifications-and-routing.md)** under being worked on.
  A ringing timer or alarm is under needs attention until it is stopped.
  A reminder appears there only when it is due.
- **A reminder, when it is due, is an item in
  [Notifications](notifications-and-routing.md)** under needs attention.
  It can be acknowledged or snoozed there, like any other item. Snoozing
  returns it at the time the person chose.
- **Alarms and timers feed the glance bars** of an idle household
  tablet: an alarm or a running timer. See
  [glance bars](glance-bars.md).
- Timers and alarms are household things: everyone can see them and stop
  them. See [identity and sharing](identity-and-sharing.md).
- **A reminder is private to the person who set it**, like any personal
  item: only they see it and can cancel it. A reminder set when nobody
  was recognised goes to the household devices, so everyone sees it and
  can cancel it. Timers and alarms stay household things.
- **An alarm or a timer that a person set always rings.** The sound
  setting that turns the end sound off covers the other sounds only, since
  a silent alarm fails at its one job.
- **Quiet hours do not hold back an alarm or a timer**, neither a
  person's nor a device's. A reminder waits for quiet hours like any
  other notification.
- "Stop" and "snooze" work without the wake word while one rings. See
  [summoning](../voice/summoning.md).

- **"Everywhere" is not a choice of its own.** A person chooses where a
  timer or an alarm rings: on this device or on another.
- **A follow-up timers package builds snooze and the running timer as a
  "being worked on" item in Notifications.** It is a backend part, so it
  comes before the screens that show snooze and the running timer
  (backend first, decisions 1195 and 1209) and no longer waits for them.
  The sync of timers to clients moves from it to "Timer and list
  messages", which adds the timer and list protocol messages before the
  lists and timers screens (decisions 1196 and 1209).

- **A timer a device rings itself is not rung twice.** When a timer is
  due on a device while the server cannot be reached, the device rings it
  itself. On reconnect the device pushes `timer.rang`, and the server
  records it or settles its own rings for that due. The ring notification
  names the timer id and the due time, so the device drops a duplicate.
  This needs a small change to the notifications messages, in a pull
  request of its own.
- **A timer set on a device while the server cannot be reached** gets a
  temporary id on the device. The device pushes `timer.set` with the
  temporary id: it is keyed `timer:{temporary id}`, and its `timer_id`
  and `temporary_timer_id` both hold the temporary id. The server makes
  the real id and keeps the pair (pushing device, temporary id) to real
  id in a table of its own, `timer_temporary_ids`. It writes the event
  under `timer:{real id}`, with `timer_id` the real id and
  `temporary_timer_id` the temporary id. Later changes from that device
  that name the temporary id are rewritten to the real id. A change that
  names the temporary id with version 0 is accepted only while the timer
  still stands at its set event. The device renames its row and its
  queued changes when the event arrives. The sync contract does not
  change, and a pause made offline after the set still lands.
- **The device-side firing of timers is built and tested as core only** in
  Timer and list messages (decision 1390). Hooking it into the Tauri app
  belongs to Shared screens: lists and timers.
- **A hand edit of a running timer's length restarts the timer** at the
  new length. An alarm or reminder whose time or weekdays change gets its
  next due recomputed.
- **The tables of the Timer and list messages package.** Server
  migration 27 (notifications): new `notification_timer_rings`
  (`notification_id`, `timer_id`, `due_at`). Server migration 28
  (timers): new `timer_states` (`timer_state`), rows running, paused,
  ringing, done. `timers` is rebuilt with `timer_state` referencing it
  and a new `remaining_ms`. `timer_rings` gets `due_at` and an index on
  `(timer_id, due_at)`. New `timer_temporary_ids` (`timer_id`,
  `set_on_device_id`, `temporary_timer_id`, unique per device and
  temporary id).
  Client migration 03 (timers): new `device_timers` (id, kind, label,
  owner, set by, set on device, ring on device, duration, minute of day,
  state, next due, remaining, rang-here due, version, created at) and
  `device_timer_repeat_days` (`timer_id`, `weekday`). `lists`,
  `list_items` and `admin_access_entries` stay as they are.
- **The admin panel reads the household's timers** with `timers.list` /
  `timers.listed`, for admins only. The reply holds the household's
  timers and also people's private reminders. Each such read is written
  to the access log (decision 1376). Lists are read the same way, see
  [lists](lists.md).
- **Pause, resume, "+1 minute", restart and editing a timer by hand**
  (decision 619) are built in the Timer and list messages package.
- **A device holds its copy of timers in tables of its own,**
  `device_timers` and `device_timer_repeat_days`, in the client storage.
  They come in a small pull request of their own.

## Open questions

- What does a new length on a paused timer do? Decision 1391 only covers
  a running timer. a) It stays paused with the new length. b) It starts
  running at the new length.
  Suggested answer: a), it stays paused with the new length.

- The follow-up timers package has no recorded "Owns" and "Done when" in
  the work packages. What are they?
  Suggested answer: Owns the folders of the Timers and reminders package
  (`crates/core/src/timers`, `apps/server/src/timers`,
  `crates/modules/src/timers`); the screens are Shared screens: lists
  and timers'. Done when: in a test against the real server, a test
  client snoozes a ringing alarm and a due reminder and each returns at
  the chosen time, a running timer reaches the test client as a "being
  worked on" item in Notifications, and acknowledging one ring settles
  the others. The sync itself is Timer and list messages'.
