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
- **The logs of timers.** The events of a timer or an alarm go in the
  household log. The events of a reminder go in the log of the person who
  set it, or in the household log when nobody was recognised. (Reading,
  to confirm.)
- **A timer's id is made by the device that sets it by hand,** as a UUID,
  so a device can set a timer offline. The server makes the id for a timer
  an assistant sets by a tool. A `timer.set` is a change that makes a
  record.
- **Which devices hold their own copy of timers:** every device with a
  device store, which are the desktop client and the household tablet, not
  the web clients. The device kind decides. (Reading, to confirm: a
  household device, or a personal device whose stated form is `desktop`,
  since the stored kind is only personal or household.)
- **A device that holds its own copy rings a due timer by itself.** The
  server does not queue a timer ring for it. The ring still falls back to
  the setter's phone. When the device's `timer.rang_on_device` arrives,
  the server acknowledges its other rings of that occurrence, which is the
  timer id and its due time. The device's report on reconnect settles the
  server's other rings of that occurrence.
- **A device that holds its own copy always rings from its own copy,**
  also while it is connected. The server never sends it a timer ring. It
  falls back to other devices only when that device is not connected.
  (Reading, to confirm. The owner's words: "the device's timer, because
  you are at the device".)
- **The desktop app rings timers from its own copy.** The package "Timer
  and list messages" wires the device tables, the event apply, the due
  runner and the `timer.rang_on_device` report into the desktop app, in a
  small pull request of its own.
- **The due time of a duration timer set on a device is the device's
  start time (`started_at`) plus the duration,** so the person gets the
  countdown they saw, also when the device was offline.
- **After a restart the server waits 30 seconds for devices to
  reconnect,** then rings only the occurrences that fell due while it was
  down and that no device has reported. The 30 seconds are a constant in
  the timers service.
- **A device keeps timers in tables of its own in the device store:**
  `timers` and `timer_repeat_days`. They are added in the package "Timer
  and list messages", in a small pull request of its own.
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

## Open questions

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
- Timer and list messages, reading: the events of a timer or an alarm go
  in the household log; the events of a reminder go in its setter's log,
  or in the household log when nobody was recognised. Written into the
  design above.
- Timer and list messages, reading: a device holds its own copy of timers
  when it is a household device, or a personal device whose stated form
  is `desktop`. Written into the design above.
- Timer and list messages, reading: a device that holds its own copy
  always rings from its own copy; the server never sends it a timer ring
  and falls back to other devices only when it is not connected. Written
  into the design above.
- How does a timer that the desktop app rings from its own copy reach the
  person? The app emits a `heem-timers:ringing` event that nothing shows
  or plays yet. Options: (a) the page plays the alarm sound on repeat and
  opens the lists and timers area with the ringing timer first, built by
  the lists and timers screens package; (b) an OS notification with the
  alarm sound; (c) both.
- The desktop app's `timer.rang_on_device` report waits in the outbox
  until the next reconnect, since the relay in `crates/bridge` sends the
  outbox only when it connects. Options: (a) this package changes the
  relay to send queued changes at once while connected, in a small pull
  request of its own; (b) the bridge's own package does it; (c) leave it
  for after the first release.
