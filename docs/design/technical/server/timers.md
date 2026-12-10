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
- A timer is due on a device while the server cannot be reached, and the
  device rings it itself. The server then queues a ring for that device
  (decision 1182), so it would ring again on reconnect. How is that
  stopped? A) The device pushes a `timer.rang` event. The server records
  it or settles its own rings. The ring notification names
  `(timer_id, due_at)`, so the device drops a duplicate. This needs one
  small change to the notifications contract. B) Only the device compares
  kind and time to drop a duplicate. No contract change, but fragile. C)
  The server never queues a ring for a device that holds its own copy of
  the timer, and only falls back to the phone or other devices. This
  narrows decision 1182.
  Suggested answer: A.
- A device sets a timer while home is out of reach. Which id does it get?
  a) The device makes a UUID and uses it as `timer_id`; the server
  refuses it if it exists (decision 993). b) A temporary id that the
  server remaps later.
  Suggested answer: a).
- The admin panel reads the household's timers and lists. Who may read?
  a) Admin only. b) Any member (decision 1093). What is returned? c)
  Household things only. d) Also people's private reminders and lists;
  that would need access log entries (decision 1376). The same question
  sits in [lists](lists.md).
  Suggested answer: a) and c), no access log.
- Pause, resume, "+1 minute", restart and editing a timer by hand
  (decision 619; a timer has no paused state): in the Timer and list
  messages package, or later? a) Later, in the Timers follow-up or the
  screens package; that package syncs set, rang, stopped and cancelled.
  b) In that package.
  Suggested answer: a).
- How does a device hold its copy of timers? a) Folded from the saved
  events and the outbox, with no device table. b) In a device table, as
  for lists (decision 1339).
  Suggested answer: a) in the Timer and list messages package; the table
  comes with the client screens thread, as decision 1344 does for lists.
