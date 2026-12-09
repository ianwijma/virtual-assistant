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
- **If the device that should ring is off or unreachable, it falls back
  like a notification.** It goes to the phone of the person who set it.
  If nobody was recognised, it goes to the other household devices. A
  device that holds its own copy still rings by itself when only the
  server is unreachable.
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
- **An alarm or a timer that a person set always rings.** The sound
  setting that turns the end sound off covers the other sounds only, since
  a silent alarm fails at its one job.
- "Stop" and "snooze" work without the wake word while one rings. See
  [summoning](../voice/summoning.md).

## Open questions

- After a restart, does the server ring a timer, alarm or reminder that
  fell due while it was down?
  Suggested answer: after a restart the server rings each timer, alarm or
  reminder that fell due while it was down, once.
- How does a ringing timer, alarm or reminder reach a device? Option A: as
  a notification with its own kind (timer or reminder), by adding a kind
  to the notification send request. Option B: as its own protocol
  messages, such as "timers.ringing" and "timers.stopped", next to a
  notification. Option C: for the first build, as a plain notification
  with the send request as it is, and the kind comes later.
  Suggested answer: A.
- How does an alarm or reminder say when it repeats? Option A: weekdays
  plus a time of day, stored as one row per weekday. Option B: a fixed
  choice of daily, weekdays or weekly. Option C: a standard repeat rule
  as text (RRULE).
  Suggested answer: A.
- Which tools does the timers module give an assistant? Option A: three
  tools, "set_timer", "list_timers" and "cancel_timer", where the set tool
  takes the kind (timer, alarm or reminder) as a parameter. Option B: one
  set tool per kind ("set_timer", "set_alarm", "set_reminder"), plus list
  and cancel.
  Suggested answer: A.
- A reminder is set when nobody was recognised. Who gets it? Option A: the
  household devices of the device it was set on. Option B: it is refused,
  and the assistant says it does not know who is asking. Option C: the
  phones of the admins, by the household notification rule.
  Suggested answer: A.
- What is in the first timers package? Option A: only setting, listing,
  cancelling and ringing. A running timer as a "being worked on" item, the
  stop and snooze buttons and the sync to clients go to a follow-up,
  tracked by an issue and an open question. Option B: the package also
  lets a person stop a ringing timer by acknowledging its notification.
  Suggested answer: A.
- Reading: "ignore three" means that "Everywhere" is not added as a
  choice of its own. A person chooses where a timer or an alarm rings, on
  this device or on another, as the design already said.
