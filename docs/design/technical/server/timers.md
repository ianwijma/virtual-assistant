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
- **An alarm or a reminder has a day** (`due_date`, such as 2027-01-15),
  and can be set for any day ahead, by hand and by an assistant. One that
  rings once always has one: set without a day, it gets the day of its
  next time. For one that repeats, a day is the first day it may ring. A
  day and time that have passed are refused, and so is a day that does not
  exist, such as 29 February 2027. The household's calendar decides which
  moment it is, not the server's own time zone. When the household's time
  zone changes, those that wait keep their day and time on the wall: the
  new zone and the moved times are stored together or not at all, and the
  table `timer_time_zone` holds the zone they were worked out in. One that
  repeats does not ring again on the day it rang on already
  (`last_rang_date`, forgotten when its time or days are edited). Only that
  day is held back: a missed alarm is worse than one that rings twice. A
  device that was offline then rings once more at the time it had, and the
  server takes that ring over.
- **An edit or the switch keeps the day while its time is ahead.** An old
  alarm that is switched on again rings at its next time. A new day or
  time on an alarm or a reminder that has rung sets it again, and settles
  what still waited of its ring. A new name alone does not.
- **When the clock changes, an alarm keeps its time on the wall,** and
  rings once on every day. A time that is skipped when summer time starts
  is an hour later: 02:30 becomes 03:30. A time that comes twice when it
  ends rings the first time.
- **When a day can mean two days, the assistant picks one and says the
  date,** so the person can correct it. "Friday" is the first Friday to
  come. "Next Friday" said on a Friday is a week later (decision 2259).
- **A finished timer, alarm or reminder is deleted after 7 days.** An
  alarm that rang once shows as off until then, and can be switched on
  again. One with a ring that nobody answered yet, such as a due reminder
  that still waits or an alarm a device rang and nobody stopped, is not
  deleted. The server looks once an hour and logs
  `timer.cancelled`, so every device removes it too. The settled rings of
  one that repeats go after 7 days as well (decision 2258).
- **A repeat that was missed for days rings once,** when the server or the
  device is back, and then at its next time. The days in between are
  skipped.
- **A ring reaches a device as a notification with its own kind** (timer
  or reminder). A kind is added to the notification send request, in a
  small pull request of its own.
- **After a restart, the server rings each timer, alarm or reminder that
  fell due while it was down, once.**
- **If the device that should ring is off or unreachable, it falls back
  like a notification.** It goes to the phone of the person who set it.
  If nobody was recognised, or that person has no phone, it goes to the
  other household devices. A
  device that holds its own copy still rings by itself when only the
  server is unreachable.
- **"The household devices" are the household devices that are connected
  when it rings.** The server cannot list devices that are not connected.
  If none is connected, it goes to the device it was set on, which gets
  it when it comes back. For a timer or an alarm a web app gets no ring back:
  it rings from its own copy, as below. A reminder does wait for it.
- **A reminder set when nobody was recognised** goes to the household
  devices of the device it was set on.
- **Module tools:** `set_timer`, `set_alarm` and `set_reminder`, one set
  tool per kind, plus `list_timers` and `cancel_timer`.
- **The first package also lets a person stop a ringing timer or alarm**
  by acknowledging its notification.
- **The ring notification carries an optional reference to its timer**
  (`timer_id` and `due_at`). The timer and alarm cards act
  (`notifications.acted`, stop or snooze) on the notification that
  matches their timer. The reference is added in a small contract pull
  request of its own.
- **A ringing alarm snoozed from its card returns after 10 minutes.** The
  device that snoozes says when that is. A due reminder keeps the default, the
  person's morning time on the next day (see
  [notifications](notifications-and-routing.md)).
- **A small package of its own, "Timer commands from a client",** builds
  the messages a client sends to pause, resume, add time to, cancel and
  restart a timer. It comes before "Shared screens: lists and timers",
  which switches the timer card's buttons on. The A2UI package draws them
  switched off.
- **The timer commands are `timers.pause`, `timers.resume`,
  `timers.extend`, `timers.cancel` and `timers.restart`,** in
  `crates/protocol/src/timer_commands.rs`. They carry only the timer and,
  for extend, the time added. The server works out the times with its own
  clock and answers only through the sync, with the matching `timer.*`
  event. A refused command writes nothing and gets no reply. Only the
  owner may change a timer in a person's own log, such as a private
  reminder.
- **An alarm can be switched off and on by hand,** with the toggle on its
  card. One that is off stays in the list and rings on no device. Switched
  on, it rings at its next time.
- **A person's stop on any device ends the ring everywhere,** also on a
  device that rings from its own copy.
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
  set it, or in the household log when nobody was recognised.
- **A timer's id is made by the device that sets it by hand,** as a UUID,
  so a device can set a timer offline. The server makes the id for a timer
  an assistant sets by a tool. A `timer.set` is a change that makes a
  record. A timer the assistant sets or cancels reaches the copy of each
  device that holds its own copy right away: the server wakes those devices.
- **Which devices hold their own copy of timers:** every device with a
  device store, which are the desktop client, the phone, the tablet and
  the web app (decisions 2356 and 2546), not the admin panel. A household
  device does, and a personal device whose form is phone, tablet, desktop
  or web app. The web app rings only
  while its page is open.
- **A phone or tablet must say that it rang.** It may not have the alarm
  yet, run an older app, or be kept from ringing by Android. Without its
  report within 10 seconds of the moment, the server delivers the ring to
  it as a notification, which rings the same. When it is not connected the
  ring waits for it, and goes to no other device. An alarm that rings
  twice is better than one that nobody hears.
- **A web app may be connected and still make no sound:** the browser can
  pause a page in the background or block its sound. Reading: it reports a
  ring only once the sound plays. Without its report within 10 seconds of
  the moment, the server treats it as a device that is not connected, as it
  does a closed page, and the ring falls back as for any device that is off:
  to the phone of the person who set it, or to the other household devices
  when that person has no phone or was not recognised. Those can be other
  web apps that are open. The server never sends it back to the silent page.
  When there is none of these, it shows on the page as missed. As soon as
  the page can make a sound again it rings there once, unless it rang on
  another device or somebody stopped it. One that repeats then rings at its
  next time, as on any device that is back. A timer that was set without
  home has no other device to fall back to until home knows about it.
- **A device reports a ring only once it is heard,** and the phone does not
  ring again for one that rings, waits or was stopped there.
- **A late report never takes a snooze away.** A ring that was snoozed on
  another device stays open and returns, and the report does not settle it
  once it is back: it tells of the ring before the snooze.
- **A stop counts for what rang when it was pressed.** It says when that was,
  since it may arrive much later. A snooze made after that moment, on any
  device, stays and rings again. The server's own stop, which follows a
  device's report, ends no snooze.
- **The server's own ring ends nothing on a phone.** An occurrence leaves
  the phone only when it was heard there, or when a person ended it: by a
  stop or a snooze, an edit of when it rings, or by removing the timer.
- **A phone that holds the alarm and is offline** does not hold the ring
  back: it goes to the phone of the person who set it. When the first one
  reports a stop later, the other stops too.
- **A device works out its repeats in the household's time zone,** which it
  holds as a synced setting, also while it is offline in another zone.
- **A device that holds its own copy rings a due timer by itself.** The
  server queues no timer ring for a computer, and one for a phone or tablet
  only when its report does not come, as above. The ring still falls back to
  the setter's phone. When the device's `timer.rang_on_device` arrives,
  the server acknowledges its other rings of that occurrence, which is the
  timer id and its due time. The device's report on reconnect settles the
  server's other rings of that occurrence.
- **A device that holds its own copy always rings from its own copy,**
  also while it is connected. For a timer that rings on a
  computer or a web app, the server never sends that device the ring itself,
  and a phone or tablet only the late one above. It falls back to other
  devices only when that device is not connected, or is a web app that did
  not report in time. The one notification to a closed web app, below, is not
  a ring. The owner's words: "the device's timer, because you are at the device".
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
- **Pause, resume, "+1 minute", restart and editing a timer by hand are
  built in "Timer and list messages".** They are the messages
  `timer.paused`, `timer.resumed`, `timer.extended`, `timer.restarted`
  and `timer.changed`. A paused timer has the state `paused` and keeps
  the time left (`remaining_ms`) and no next due time.
- **"+1 minute" and "Restart" also work on a finished timer only when it
  finished by a device ring that nobody stopped; never after an explicit
  stop or cancel.**
- **A hand edit of the length of a running timer restarts it at the new
  length.**
- **A hand edit of the length of a paused timer leaves it paused with the
  new length.** It starts counting when it is resumed.
- **An admin's read of the household's timers** is the message
  `timers.household_read`, answered with `timers.household`. The reply
  holds names and counts only: every timer and alarm with its name, its
  kind, who set it and whether it is on, the same for a reminder set when
  nobody was recognised, and for each person how many reminders they have.
  It never holds what a person's reminder says, nor a time or a device. A
  finished timer or reminder is left out; a due reminder that nobody has
  answered, and a timer that a device still rings, are not finished. An
  alarm that is switched off or rang once is in it, as one that is off.
  The reminders of a removed person are not counted. When it counts
  another person's private reminders, the read writes one access-log entry
  for that person (decision 1376). See
  [the admin panel](../clients/web-admin.md).
- **An offline ring is settled by `timer.rang_on_device`** and the
  `settled_at` of the server's ring of that occurrence.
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
- **The follow-up timers package owns the folders of Timers and
  reminders** (`crates/core/src/timers`, `apps/server/src/timers`,
  `crates/modules/src/timers`). The screens are "Shared screens: lists
  and timers". It is done when, in a test against the real server, a test
  client snoozes a ringing alarm and a due reminder and each returns at
  the chosen time, a running timer reaches the test client as a "being
  worked on" item in Notifications, and acknowledging one ring settles
  the others.
- **A running timer has one "being worked on" item** in
  [Notifications](notifications-and-routing.md). It is silent, with kind
  timer and the label as its title. Alarms and reminders get none. It
  belongs to the person who set the timer, or to the household when
  nobody was recognised. It is removed when the timer rings, is stopped
  or is cancelled.
- **Snoozing one ring snoozes the other rings of the same occurrence** on
  the other devices, to the same time. Notifications applies the snooze
  and the snoozes of the other rings in one step, asking the timers
  which rings belong to the occurrence.
- **A device that rings from its own copy keeps its snooze itself.** It
  rings again after 10 minutes, also while the server is out of reach.
  It reports the snooze through the outbox, and the server snoozes the
  other rings of that occurrence that are still open to the same time. A
  ring the device's own report settled stays settled, so only the device
  rings again. A web app that is silent then is the exception, see below.
- **The table `timer_running_items`** holds the item of each running
  timer (`timer_id`, `notification_id`, `posted_at`), so a restart does
  not post it twice. A row stays until its item is removed.
- **Acknowledging one ring settles the others of the same occurrence.**
  The notifications on the other devices end settled and the timer stops
  once. The same holds for an early acknowledgment.
- **A snooze returns at the time the person chose, within a second.** The
  timers tick returns every due snooze. A snoozed alarm stays in the state
  ringing and stops when the returned ring is acknowledged. A returned
  timer or alarm ring is delivered again, with sound, to the devices it
  rang on, so it rings again. The silent item of a running timer is not
  delivered again. A settled ring of a timer, an alarm or a reminder is
  not snoozed: a snooze of it is refused. A forwarded notification is no
  ring.
- **After a start, the server puts Notifications in step with its
  timers once:** a ring the timers hold as settled, and an open ring the
  timers do not know (its timer was cancelled, or its ring was never
  recorded), is settled in Notifications, and a running-timer item the
  timers do not know is removed. A running-timer item is known by its
  kind timer, its source `timers` and that it was not forwarded.
- **A ring whose every send fails is retried with a growing delay,** from
  1 second, doubling up to 60 seconds. The error is logged on the first
  failure and at each retry.
- **The relay also sends the outbox while connected.** The package "Timer
  and list messages" changes `crates/bridge` in one more small pull
  request, so a ring from the device's own copy reaches the server at
  once, not at the next reconnect (decision 1399). See
  [work packages](../../../implementation-packages.md).
- **A timer that rings on the desktop while the window is hidden, or
  while another area is open,** shows a notification card with the alarm
  sound, and nothing more. A click on the card stops the ring, or opens
  Timers when the device is set so. See
  [the desktop client](../clients/desktop.md#notifications).
- **A web app that cannot make a sound when a timer is due** (decision
  2591), because the browser paused the page or blocked its sound, counts
  as a device that is off after 10 seconds. The timer then rings on the
  phone of the person who set it, or on the other household devices when
  that person has no phone or was not recognised. Without any of these it
  shows on the page as missed, and rings there once as soon as the page can
  make a sound again.
- **A snooze on a web app falls back too** (decision 2770). The server keeps
  until when it was snoozed. When the page does not say within 10 seconds of
  that moment that it rings again, or is not connected then, the ring goes to
  the other devices, as at the first ring.
- **The table `timer_device_snoozes`** holds each snooze that a web app
  keeps (`timer_id`, `due_at`, `device_id`, `snoozed_until`, `heard_at`), so
  a restart does not lose it. When the server hears of a snooze after its
  end, the 10 seconds count from `heard_at`. A row goes when the page says
  that it rings again (`timer.rang_after_snooze`), when a person stops the
  ring or changes when it rings, when a later occurrence rings, or when the
  other devices ring.
- **A ring falls back only to a web app that can make a sound now.** A page
  tells the server whether it can. Another household web app that cannot is
  passed over, so that the ring does not end on a second silent page.
- **A web app keeps the form it asked to join with** (decision 2772). When it
  comes back while it waits for an admin and says another form, the first one
  holds, so the server never relies on a timer copy that is not there.
- **A closed web app gets one notification** when a timer or an alarm that
  was set for a personal web app is due and that web app is closed (decision
  2631). It goes to every closed personal web app of that person where
  notifications are switched on (decision 2635). It is an ordinary
  notification, which a phone may show without a sound, so it does not count
  as a ring: the ring still goes to the other devices as above.
- **How the server knows which web apps are closed.** The one the alarm was
  set for is closed when it is not connected, or did not report its ring
  within 10 seconds. At the due moment the server also asks every other
  connected personal web app of the person whether its page is awake. One that
  does not answer within the same 10 seconds counts as closed. One that
  answers shows nothing: it is open, and the alarm is not its own.
- **That notification is only a push.** It is no delivery that waits to be
  confirmed, so it is not sent again when a web app connects. What a page
  shows or rings after it opens is as above.
- **Quiet hours do not hold that notification back** (decision 2636). It is
  not sent for an occurrence that was stopped, snoozed or changed before
  that, nor later than 5 minutes after the due moment. After a snooze it comes
  again when the snooze ends. See
  [a web app that is closed](notifications-and-routing.md#a-web-app-that-is-closed).
- **Heem says so when it is set.** A timer or an alarm set on a personal web
  app, by hand or through an assistant, comes with a line that this device
  does not ring while Heem is closed.

## Open questions

- An alarm was set for another device, such as an Android phone. Do the
  person's closed web apps get the notification for it too?
  Reading: no, only for one that was set for a web app. The other device
  rings by itself.
- How does the Timers admin page say that an alarm is off, now that every
  alarm is in it by name (decisions 2316 and 2318)?
  Reading: on the alarm's own row, which is dimmed and says "Alarm, off".
  The row of a person counts only their reminders. (To confirm.)
- Does the access log name a person whose timer or alarm an admin sees by
  name on the Timers page (decision 2316)?
  Reading: no, only a person whose reminders are counted. Timers and
  alarms are household things, which decision 1376 does not log. (To
  confirm.)
