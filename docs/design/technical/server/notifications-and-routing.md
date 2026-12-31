# Notifications and routing

Notifications on the server, and how a notification reaches a
device. Part of [the server design](README.md).

Status: draft.

## Notifications

Notifications has that name on every device. It is the hub for everything that needs a person: notifications, reminders,
approvals and questions from an assistant. How it looks is in
[the visual design](../../visual/README.md) and
[desktop](../../visual/desktop.md).

- Every item lives on the server, per person, or for the household for a
  household item.
- **Items are stored in database tables, not in memory.** The items, who
  has seen each, who each reached, its deliveries and what waits for a
  device are all in tables of their own, so a restart of the server loses
  nothing. An event in the person's log tells their devices. See
  [data and sync](data-and-sync.md#the-database).
- State is shared. What a person does to an item on one device is
  stored on the server, and every other device follows.

### What an item holds

| Part | Meaning |
|---|---|
| Kind | What it is: a notification from a source, a reminder, an approval, a question from an assistant, a timer, a change that was refused, a notice of a wrong voice match, with a snippet to listen to, for the admins |
| Time | When it arrived |
| Section | Needs attention, being worked on, or settled |
| Needs an answer | Whether it asks for a reply or a yes or no, or only informs |
| Seen | Whether the person has seen it. It is kept per person, so that seeing an item on the phone clears the dot on the desktop |
| Snoozed until | When a snoozed item returns, if it is snoozed |

### The three sections

| Section | What is in it |
|---|---|
| Needs attention | New things, and snoozed things that are back |
| Being worked on | What an assistant or a person has started |
| Settled | What is answered, acknowledged or finished |

- **An item moves by itself** when something happens to it: answering,
  acknowledging or finishing settles it, starting work on it moves it to
  being worked on, and the end of a snooze returns it to needs
  attention.
- **A person can also move any item by hand.** The server stores the
  section, so a move on one device shows on all of them.
- **Within a section, what needs an answer comes first, then the
  newest.** An item has no separate importance. Its kind only decides
  whether it needs an answer.
- **Settled things are kept for a month by default.** The household can
  change the time. A settled thing older than that leaves Notifications
  and stays in the history, under the history's own limit. Nothing is
  erased by this setting. A client shows them per day. The month counts
  from when it was settled.
- **A running timer is under being worked on.** A ringing timer or alarm
  is under needs attention until it is stopped. A reminder appears only
  when it is due. See [timers](timers.md).
- **A change that was refused** is a card under needs attention, with the
  person's own value and the one that stands. The device that made the
  change keeps it and shows it; the server sends no notification for it.
  See [data and sync](data-and-sync.md).
- **A settled approval says how it was answered,** in the Overview and in
  the Timeline: a label at the end of its row, green for Approved and red
  for Refused. One that expired stays in the settled section too, with a
  grey label. In the Overview the label takes the place of the time. See
  [approvals](approvals.md).
- **A report of a wrong voice match** gives an item to the admins only,
  which reads "Voice" with "Wrong voice match reported". Each admin has
  an item of their own. It refers to the stored report by its key, unless
  an admin has switched the keeping of snippets off. The snippet of the
  wake word is read from the stored report when an admin listens. The
  snippet is removed as soon as the first admin removes their item. An
  admin can forward the item to a person as a request to train their
  voice. See
  [speaker identification](../voice/speaker-identification.md).

### Actions

| Action | What it does |
|---|---|
| Open | Shows the whole item to read. It marks the item seen only: an item that needs no answer is settled by acknowledging it |
| Acknowledge | Settles an item that needs no answer |
| Reply | Answers an item that takes a reply, such as an email or a question from an assistant |
| Snooze | Hides the item until a later time, by default tomorrow morning, or a time the person chooses. It then returns to needs attention. A snooze without a chosen time lasts until the person's morning time on the next day. The exception is a ringing alarm snoozed from its card: it returns after 10 minutes (see [timers](timers.md)) |
| Delete | Removes the item |

- **A person can choose what the main action is,** opening or
  acknowledging. Opening is the default. The choice is kept for the
  person, with the rest of their settings, and it can also be set for a
  device, which then wins on that device. See [settings](settings.md).
- **Each person sets their own morning time,** 08:00 by default. It is
  the time "tomorrow morning" means for a snooze.
- **A notification that needs no reply has Acknowledge as the first entry
  of its row menu,** with the Eye icon. It marks the notification seen
  (`notifications.acted`, acknowledge). See
  [components](../../visual/components.md).
- **A notification is answered in Notifications, not on its card on the
  desktop.** The card does not take input.
- **A reminder is an item that arrives at its time,** see
  [timers](timers.md). An approval or a question from an assistant is
  an item that needs an answer, see [approvals](approvals.md).

### New items and seen

- **A new item stays at the top of its list until it has been seen,**
  also one that needs no answer. The server stores whether it was seen.
- **A narrow screen shows a dot on the Overview button** while there is
  an unseen item and another area is open.
- **A card at the top right of a wide screen leaves by itself after about
  8 seconds,** unless the item needs an answer; then it stays until
  someone answers or its deadline passes. On expiry the card goes, and
  the item is kept as settled. See [approvals](approvals.md).
  The item is in Notifications either way. Showing and
  removing the card is the client's work. The item carries whether it
  needs an answer.

## Sources

- **On the server:** email, reminders and the assistants. These
  reach a device only when delivered.
- **On a desktop:** local applications, such as a chat program or a
  finished build. The desktop is the notification service of that machine,
  so it shows the popup at once. It then forwards the notification to the
  server, where it is routed like any other and kept in history. After
  the desktop carries out Open or Reply on the source, it closes the
  notification there, so the application sees it as handled. Until the
  Notification cards package shows a captured notification as a local
  card at once, nothing shows it on the machine in development builds
  (decision 1794). On KDE Plasma, Plasma stays the service and the app
  captures nothing for now; see
  [the desktop](../clients/desktop.md) (decision 1798).
- **A captured notification carries `can_reply`** in
  `NotificationForwarded` when the source offers a reply (such as KDE's
  inline reply). The launcher offers Reply when it is set, without making
  it a required answer (decision 1795). The server keeps the mark with the
  notification, as `can_reply` of `forwarded_from`. A settled notification
  no longer offers Reply, unless it needs an answer. (A reading, to
  confirm.) Only its owner is offered Reply, not a person a rule handed it
  to. The first reply stands: a second one is refused.
- **A reply only reaches the message it was written for.** Each captured
  notification has a key of its own, also one that takes the place of
  another in the same application. The one before it is then settled. (A
  reading, to confirm.) One that is replaced before it was sent to the
  server is never sent.
- **The desktop says when an application has a notification no more**
  (`notifications.source_closed`), so Reply goes away. It also says when
  its own service starts (`notifications.source_started`): what an earlier
  run forwarded takes no reply any more. A reply that is being typed keeps
  its field, whatever happens to the notification.
- **A reply that did not arrive is never shown as sent.** The desktop
  says how each request ended, in one message for the end and its receipt
  (`notifications.source_action_ended`). After a failure the notification
  opens again, with the text of the reply kept, and takes no other reply.
  The launcher shows a red banner above that text (decision 2270).
- **A reply for a desktop that is away waits until it is back.** The
  launcher says so in a small line with the crossed cloud under the reply
  (decision 2271). When that desktop is removed instead, the reply did
  not arrive.
- **A request to the source is kept until the desktop says how it ended**
  (`notification_source_requests`), so a reply is not lost when the
  connection breaks as it is sent. It has a delivery id, and is sent again
  as a delivery is: at each new connection, and on a live one after a
  minute, then each time after twice as long, at most an hour apart.
- **It is stored before it is sent.** When it cannot be stored, it is not
  sent, and the launcher says "Your reply was not sent. Please try again."
  above the text, which stays.
- **The desktop does a request once.** How it ended, carried out or failed
  and why, it keeps in its store (`ended_source_requests`) until the server
  answers with `notifications.confirmed`, also after a restart. The same
  request again then only gets the same end. The server saves the end of
  the request and what follows from it in one step.
- **A notification stays out of the history while a request waits,** so a
  reply that fails after days still opens it again.
- **When a person is removed, no reply of theirs waits any longer.** Their
  devices stay as they are, as the person can be restored; the replies are
  taken back, and nothing goes out late. (A reading, to confirm.)
- **A reply without such an answer shows as waiting** once the
  desktop is away or does not answer for a minute. (A reading, to
  confirm.) When the desktop's service starts again meanwhile, the reply
  is not taken back: it may have arrived, and the desktop says so. When the
  notification is gone on the desktop by then, the reply did not arrive.

## Notifications on every personal device

- Every personal device shows Notifications: the person's own
  notifications and the household's.
- **Notifications are controlled from anywhere.** What a person does to a
  notification on one device, such as acknowledging or snoozing it,
  holds on all of them. It is one system, not a set of separate inboxes.
- **A notification can be acted on from another device,** in the first
  release: replied to, such as a chat message that arrived on the
  desktop, or opened on the device it came from. The action always
  reaches the right place. Where the server can carry it out itself, such
  as a reply to an email, it does. Where only the source device can, such
  as a reply in a chat program on a desktop, the action waits until that
  device is back, and the person is told it is waiting.

## Routing

- Each person configures where their own notifications go.
- **A rule has four parts:**

  | Part | Meaning | Example |
  |---|---|---|
  | What | The kind of notification: a source, or everything | Email |
  | When | Always, or a schedule | Work hours |
  | Where | The targets | The home-office desktop |
  | How | How it arrives | Silently, with a sound, or spoken aloud |

  Every rule that matches is used, so one notification can go several
  ways at once.
- **A rule can send to the person's own devices, to household devices and
  to other people.**
- **A household source has rules too,** set by an admin. A household
  email address, for example, can be routed to every household device and to people's own
  devices.
- **There is always a fallback.** A notification that matches no rule is
  never lost. A personal one goes to its owner's phone, and to each personal
  [web app](../clients/web-voice.md#notifications) of theirs that is open at
  that moment (decision 2586), or closed with
  [notifications switched on](#a-web-app-that-is-closed) (decision 2637),
  with or without a phone. With neither it goes
  only into the history. A personal approval that goes to the
  person's own devices reaches their desktops too. A household one goes to
  the phone and the same personal web apps of every admin and into the
  history (decision 2594). The notification of a
  [feedback report](feedback.md) goes to every admin's own desktops as
  well as their phone, as a report is reviewed on a desktop; a rule that
  matches decides alone, and household devices never get it (decision
  2059). A device's form (phone, tablet,
  desktop or web app) is said by the app when it signs in, and the server keeps it
  with the device. That is how the server knows a person's phone. See
  [pairing](pairing.md#the-messages).
- **A personal web app lists what it is not alerted of** (decision 2710). A
  notification of its person, or of the household, that is delivered elsewhere
  is sent to it as a change, which never alerts: at once when it is open, else
  when it opens. So is one that quiet hours held back, when the web app was
  closed before they ended. "Only into the history" above is about who is alerted: the
  lists still have it. The notification of a feedback report is in the lists of
  the admins only, and only an admin can act on it. A personal device or a person
  that a rule names gets it too, and can only open it. A household device never
  gets it, also when a rule names it. Who may have it is asked again
  at each send, so it never reaches somebody who is no admin any more.
- **A rule with only removed devices no longer counts** (decision 2268).
  The notification goes to the fallback, as when no rule matches. While
  the rule has another device or person left, it decides, without the
  removed one. A removed person counts in the same way, and so do their
  devices.
- **A rule with only household devices does not count for a feedback report**
  (decision 2806). The report goes to the fallback, so the admins are still told.
  When a rule hands it to a person whose own rule leaves no device that may have
  it, it goes to that person's phone and open web apps.
- **Quiet hours exist per person and per device.** What holds a
  notification back are the quiet hours of the person whose device it
  arrives on, next to the device's own. A notification a rule hands to
  another person waits for that person's quiet hours, and a household
  notification waits for each admin's. A device can also be set quiet,
  such as a bedroom tablet at night, whoever the notification is for. A
  held-back notification is stored, but its delivery to a device
  waits until the quiet hours end. A timer or an alarm is not held back
  by quiet hours. See [timers](timers.md).
- **A held notification survives a restart.** It waits in its table, and
  when the quiet hours end it is delivered, also when the server was
  restarted in between.
- **An assistant's tool takes "me", "my phone", "my computer" and "this
  device"** next to the name of a person or a device. The server finds them
  from who is speaking, so the model needs no names. A voice that is not
  recognised has no phone: the assistant asks who is speaking. On a
  household device this counts for every turn by itself: a later turn keeps
  the permissions of who started, but "my phone" is theirs only when the
  voice of that turn is matched to them. On a personal device its owner
  counts. The timer tools take the same words for the device that rings.
- **The assistant gets the list of the person's own devices,** and finds the
  one that is meant from it (decision 2817). "My iPhone" is the iPhone, also
  when its name is "Ian's iPhone", and "my Pixel" is the Pixel. A phone that
  uses the web app is a phone too: the web app says at sign-in on what it
  runs, beside its own form. When "my phone" fits more than one, the
  assistant asks which one.
- Routing can follow a schedule. For example: the home-office device
  during work hours, and the phone always. A schedule, such as work
  hours or quiet hours, uses the household time zone, which is a
  household setting. See [settings](settings.md).
- **Rules and quiet hours are stored in tables with proper columns,**
  not as JSON values: `notification_routing_rules` with its targets in
  `notification_routing_rule_targets` and its schedule in
  `notification_routing_rule_windows`, and quiet hours in
  `person_quiet_hours_windows` and `device_quiet_hours_windows`, a row
  per weekday a window holds. The household time zone and a person's
  morning time (as a minute of the day) are columns of the settings
  tables. Their names and shapes on the wire stay. See
  [the columns](settings.md#the-columns).
- **A rule that sends to another person** hands the notification to that
  person's own rules, which route it. This is one step only: it is not
  passed on further. When none of that person's rules match, their own
  fallback applies. Only the owner acts on such a notification. A
  person who got it through another person's rule can open it and mark
  their own copy seen, and nothing more: no reply, snooze or delete.
  A personal approval or question is never handed on, and never goes to
  another person's device; when the rules leave none of the owner's own
  devices, it goes to the owner's phone (decision 1740). An owner without
  a phone gets it on every device of their own, such as a tablet, unless
  a rule names one of them. See [approvals](approvals.md).
- **A notification a tool sends to a device** belongs to the person the
  device belongs to, or to the household for a household device. A
  household item that no rule matches goes to the phone and the personal web
  apps of every admin, with a sound, as the fallback says.
- **An announcement is a notification that arrives spoken.** Sent to a
  person, it goes where that person's rules send it, but is spoken. See
  [modules](../modules/README.md). See
  [spoken notifications](#spoken-notifications).
- An admin can view and change another person's routing in the admin
  panel, to help when notifications do not arrive.
- **The Routing admin page** is a list of people. For each person it shows
  their rules, their quiet hours and the fallback line, which is read-only
  and names the phone the server falls back to, and each web app of the person
  that is open (decision 2711). Household source rules come as a later step.
  - **A rule is one row in words** (decision 2267), such as "Email →
    Home-office desktop" with "Monday to Friday, 09:00 to 17:00 · With a
    sound" under it. A touch opens a sheet with the whole rule: what
    (Everything, Email, or the name of an app), where, when (Always, or At
    set times with one or more times), and how. A new rule opens the same
    sheet.
  - **Quiet hours are a picture of the week with a row for each window**
    (decision 2266). A touch on a row opens a sheet with the days, All day,
    and From and To in half-hour steps. Windows may overlap or touch: the
    picture draws them as one. One that ends past midnight belongs to the
    day it starts on.
  - A removed device is shown as "Removed device", and a rule with nothing
    else says that it no longer counts.
  - Two admins who save at once keep each other's changes. When both
    changed the same rule or the same quiet hours, the second is told, and
    nothing of theirs is stored. That also holds after a phone's browser
    loaded the page again with unsaved changes. Quiet hours are compared
    per day and start. The exception: when one moves quiet hours to
    another start and the other removes them, the moved ones stay, and
    nobody is told.
- The system does not rely on guessing the nearest device, because that is
  unreliable.

## Spoken notifications

The server speaks a notification that arrives spoken over the voice path,
like any answer (decision 1519). The device shows it at once, without a
sound of its own, so it is never heard twice. Cloud voices and their
fallback work for it as for an answer.

| Situation | What happens |
|---|---|
| The device is free | It is spoken at once |
| It is in a conversation, a call or a turn | It is spoken when that is over, if that is within 10 minutes of its arrival. It never breaks in and never ends a conversation |
| It was held back by quiet hours, or the device was away | It is spoken when it arrives within those 10 minutes, and else it makes the normal sound |
| Quiet hours begin while it waits | It makes the normal sound when they end, unless its person has seen it by then |
| Several wait | Three are read, then "And 7 more notifications." All of them are on the screen |
| Several waited too long | One normal sound for all of them |
| The rule names several devices | Every one of them speaks it, also two in one room |
| The device's sounds are switched off | It is only shown |
| The phone is on silent, vibrate or do not disturb | It is only shown. The phone itself refuses the speech, so the server need not know |
| The device has no way to speak now: no speaker, no voice on the server, or a phone whose voice service does not run | It makes the normal sound |
| The speech fails, or nothing of it is played | It comes again, with the normal sound |
| Its person has seen it, or it is settled, before its turn comes | It is not spoken |

- **The assistant that sent it speaks it,** in its own voice. When no
  assistant sent it, such as an email or a reminder, the first assistant
  of the device does.
- **It says the title and the text,** up to about 400 characters of the
  text. A household device says less, see
  [household devices](#household-devices).
- **Only "stop" cuts it.** People who talk in the room do not.
- **A timer or an alarm is never spoken:** it rings.
- **It is no line of a conversation.** It is not shown in the chat and
  leaves no request in the logs.
- After it, a household device listens for a moment, when no other one
  follows at once. The assistant is
  told what the device just said, so "what does it say?" is understood.
  Of a notification no assistant sent, it is only told who it was for and
  what kind it is, as its text comes from outside the house.
- **What waits to be spoken is kept in memory and forgotten on a
  restart.** It is then not spoken any more. The notification itself is
  stored, and the device shows it.

## Household devices

A household device says only who a personal notification is for, such as
"Ian, you have a new email". The content stays on the person's own
devices, unless that person has allowed the device to say more. The
device gives that person the content when they ask for it with the wake
word and their voice is recognised. It never reads content out
unprompted because it knows the person is there.

A person allows this per household device. That device then shows and says
the same as their own phone: the title and the text, but never what the
person answered. For an email the
level chosen for that mailbox still counts. Only the person themselves can
allow it, not an admin. It never holds for a personal approval, for a
message forwarded from an application, such as a chat message from Alex,
or for an email that holds or may hold a login code: of those the device keeps to who it is
for, or shows nothing at all of an approval. The server keeps and follows
the choice. The person makes it in the app's Settings on their own phone,
tablet or computer: a group "Household devices" with a switch per device,
and a line that says what is never shown there (decision 2312). When they
switch a device off, it also loses the text it already shows. The same
holds when the person is removed; the choice counts again when they
return.

Each device is a switch of its own. When two of the person's devices
change the list at the same time, the second change is refused, as with any
setting. "Use mine" then sets only the switches that were changed there, on
top of the list as it is now, so it never opens a device the person left
alone.

A sentence that a device is speaking when it is switched off is finished.
Everything after it follows the new choice. (A reading, to confirm.)

For a personal notification forwarded from an application on a person's
desktop, the device says only who it is for, such as "Ian, you have a
notification", and never the application's name. Only a notification
that comes from the server itself can be named by its kind, such as "a
new email".

A personal approval is the exception on a household tablet: the tablet's
Overview does not show it at all, not even by name. It shows only the
approvals that anyone in the household may answer. See
[approvals](approvals.md) and [the household
tablet](../clients/household-tablet.md).

After it speaks a notification, the device listens for a moment for a
follow-up. See [reply tags](../voice/reply-tags.md).

Household notifications, such as a broadcast, go to household devices and
to personal devices.

## A phone with the app closed

- **On Android the app's own background service holds one connection to
  the server,** at home or over Tailscale, and the server queues what the
  phone missed.
- **A notification can arrive late while the phone is idle,** because
  Android's Doze can pause the app's own connection. The server keeps the
  queue and sends what was missed on reconnect.
- **There is no Google push and no relay in the first release.** Away from
  home without Tailscale a phone gets nothing until it reconnects, and the
  app says so. UnifiedPush can come later.
- **An iPhone uses the web app** (decision 2629), as below.

## A web app that is closed

A personal web app gets notifications while it is closed, in every browser
that can (decision 2630). The server sends them as Web Push, through the
service of the browser's maker, without a relay of the project.

- **Only where the person switched it on.** The browser then gives an
  address of its own for that web app and two keys to encrypt with, which
  the server keeps with the signed-in device. A household web app does not
  use it. The address and the keys are secrets: they are in no log.
- **The page checks this each time it opens,** and hands in a new address
  when the browser changed it, or takes the old one back when the person
  withdrew the permission.
- **It is sent when the page does not take the notification itself:** at once
  when the web app is not connected, and after 10 seconds when it is
  connected and did not confirm, as the browser may have paused it.
- **Either the page alerts or the push does, and the server decides which.**
  Where push is on, the page stores a delivery and confirms it, and alerts
  only when the server's answer says that no push was sent. The server marks
  a delivery as pushed before it sends the push. From then on the push alone
  alerts, also when it arrives late, and the page only puts the notification
  in its list.
- **A push that fails gives the alert back to the page.** While it is not
  known whether the browser's service took it, the server keeps the decision
  open under the delivery id, also after the page confirmed. When the push
  failed for good, it tells the page, at once or when it connects again, and
  the page alerts then, unless the notification is settled or seen.
- **The service worker keeps the ids of the pushes it showed,** as a push may
  arrive twice when the answer of the browser's service was lost. A push for
  an alarm has an id of its own for that. The worker also looks in the saved
  copy whether the notification is settled or removed. In both cases it does
  not alert again or bring the text back. Where the browser wants to see
  something all the same, it shows "Heem is up to date" without a sound, and
  takes it down.
- **A push does not confirm anything:** the delivery stays unconfirmed until
  the page has stored it. The limit of 128 below does not hold a push back.
- **Quiet hours and snoozes hold it back** as they hold any delivery, except
  for a [timer or an alarm](timers.md), which quiet hours never hold. A
  change or a removal sends no push, since every push has to show something.
- **The server looks again right before each send, also when it tries
  again:** the device is still signed in, and the notification is not settled,
  snoozed or deleted. For an alarm the same occurrence is still due.
- **A push has a short life.** It ends 5 minutes after the due moment for a
  timer or an alarm, and a day after the first try for the rest. Each try
  gives the browser's service only the time that is left. A newer push
  of the same notification replaces one that still waits there. One that the
  service already passed on cannot be called back, so a phone may show an
  alarm that was stopped a moment before.
- **What it says is encrypted for that one browser:** the title, the text,
  cut to what fits in about 4 KB, and the ids the page needs.
- **A touch opens Heem at that notification.** The service worker keeps the
  text it showed, so the page can show it without home too. iOS may open Heem
  without saying what was touched (reported), so the page then shows what is
  new on top.
- **The server sends only to the known services** of Apple, Google, Mozilla
  and Microsoft, checks that at each send, and follows no redirect. An
  address that no longer exists is deleted.

## Devices confirm what they received

A socket can close right after the server sent a notification, so a sent
delivery is not yet a done one. This holds for every notification, of
every kind and source (decision 1717).

- **Each delivery has a delivery id.** The server makes a new one each
  time it really sends a notification to a device: the first time, and
  again for a new ring, such as a snoozed alarm that rings again. A
  delivery sent again keeps its delivery id.
- **Changes and removals are confirmed too** (decision 1718). Each
  `notifications.changed` and `notifications.removed` sent to a device
  has a delivery id of its own, made when it is first sent and kept when
  it is sent again. They go through the same receipt and the same table
  as the deliveries, so a notification that was settled or deleted does
  not stay on a device when the socket closes at that moment.
- **The device confirms by delivery id** with `notifications.received`
  once it has durably taken the message in. The desktop app confirms once
  the device store has written the notification or its change, or has
  removed it. The phone confirms a delivery once the system notification
  is posted and remembered, and only when the app's own list wrote that
  very message. A delivery the app's list could not take still alerts at
  once, but is not confirmed, however many come after it: the server
  sends it again and the list takes it then.
  It confirms a change once it has updated the
  system notification, if that is still posted, and a removal once it has
  taken the system notification down, if there was one. The desktop app's
  copy on the phone does not confirm. The admin panel keeps no
  copy: it confirms each message as soon as the page has it, so the server
  keeps nothing for it. The web app keeps a copy: it confirms once its
  store in the browser has written the message. A push to a
  [closed page](#a-web-app-that-is-closed) confirms nothing.
- **Settled anywhere, the phone takes its system notification down**
  (decision 1719). A change that moves a notification to Settled, on
  another device or on the phone itself, is handled on the phone as a
  removal: its system notification comes down, and the change is
  confirmed.
- **A phone with notifications switched off confirms without an alert**
  (decision 1734). When the person switched the app's notifications off,
  or the channel of the notification, or did not give the permission to
  post, the phone confirms the delivery as received but not shown, once
  the app's own list holds it. It is not sent again; it stays in the
  app's list, and switched on again later, the phone does not alert for
  it. A change or a removal is confirmed the same way.
- **The server counts a delivery as done only then.** Until it is
  confirmed, the delivery is unconfirmed: kept in a table, so it is still
  there after a restart. A receipt clears only the delivery with that
  delivery id: an older receipt never clears a newer ring of the same
  notification. Once the receipt is saved, the server answers with
  `notifications.confirmed` and the same delivery ids; when the save
  fails, it does not answer.
- **Only the latest state of a notification matters to a device.** A
  new delivery of a notification, such as a new ring, replaces an older
  unconfirmed delivery to the same device, also when the new one waits in
  a queue or for quiet hours; once sent, it also replaces an unconfirmed
  change, because it carries the state of the moment. An older one sent
  again never replaces a newer one, so the device gets only the newest,
  once: only the newest ring is sent again (decision 1733). A newer change replaces an older change, but not a delivery: the
  delivery may still have to alert. A removal replaces whatever of that
  notification the device has not confirmed, also a delivery that waits
  for quiet hours, so a device that never got the notification never
  shows it afterwards.
- **Each time the device connects, what it did not confirm is sent
  again,** with the same delivery id, in the order it was first sent,
  before what was queued while it was offline. It is built from the
  notification as it is then: a delivery of one that was settled or
  deleted meanwhile is not sent, and quiet hours and snoozes hold a
  delivery as they hold any. Held that way it stays among the
  unconfirmed, in its place and with its delivery id, so a late receipt
  from the old connection still clears it and the send order is kept.
- **What is not confirmed on a live connection is sent again there
  too** (decision 1737), so a device that could not store it, such as a
  desktop whose disk was full, gets it again without reconnecting. It is
  sent again with the same delivery id, in the order first sent, a
  minute after it was sent, then each time after twice as long, at most
  an hour apart.
- **Notifications are never lost** (decision 1738). The server never
  stops sending an unconfirmed message: it stays stored, and is sent
  again every hour on a live connection and at every new connection.
  After six tries on a live connection, about two hours, it no longer
  takes one of the device's 128 places, so a message a device can never
  confirm never holds others back. The count of tries is stored with it.
  Sending it again on a new connection does not count as a try.
- **An urgent ring goes first** (decision 1739). The ring of a timer or
  an alarm, and a reminder of the server, with its change and removal,
  goes before older ordinary deliveries: at once on a live connection,
  also past a full queue, and first when the device connects. The limit
  below does not hold it back. An approval or a spoken announcement is
  not urgent. A change or removal of an urgent ring, such as an alarm
  stopped on another device, follows it the same way.
- **A change never alerts,** also when it is sent again. The phone
  updates a system notification that is still posted, on the silent
  channel, and posts none that is not.
- **At most 128 unconfirmed messages per device take a place;**
  changes and removals count too. A further message waits in the
  device's queue, in order, and goes out as the device confirms: a long
  catch-up is sent in parts. Nothing leaves the unconfirmed except by a
  receipt, a newer state of the same notification, settling it (its
  deliveries only) or a revoked device, so a socket that drops in the
  middle of a catch-up loses nothing, also no removal. While something
  waits in a device's queue, a request to that device waits behind it,
  so the order is kept.
- **A device alerts once per delivery id, also after a restart.** The
  desktop app keeps the delivery ids that made a card in the page's own
  storage, and the phone keeps the ones it posted in its app storage.
  Each keeps a delivery id until `notifications.confirmed` names it,
  however long that takes and however many come after it: there is no
  fixed number. So every delivery the server may still send again,
  also an urgent ring past the limit, is still remembered on the
  device, and nothing alerts twice. Each time the device connects it
  sends the receipts of the ids it still keeps again, and the server
  answers them, also for a delivery it no longer has, so a confirmation
  lost with a connection never keeps an id on the device for good. The
  desktop page hands a confirmed delivery out again itself only as a
  change, so it keeps no confirmed id. A delivery
  already there opens no new card and does not sound: the desktop app's
  lists take its latest state, and the phone only confirms it once more.
  The phone also counts a system notification of that delivery still in
  the shade as posted, for an app stopped between posting and
  remembering. A change that came first, such as a silent change during
  quiet hours, does not count as shown: the delivery after it still makes
  its card.
- **What can never be sent again is dropped:** the unconfirmed and held
  deliveries of a settled notification (its changes stay, so the device
  learns that it is settled), and everything that waits for a device that
  is revoked. A later change of a notification no longer goes to a
  revoked device, also not when it is the device the notification was
  forwarded from; a request to a revoked source is not sent. A confirmed
  message goes at once.
- The routing rules are unchanged: confirming only decides whether a
  message that was already routed is sent again.

## When the server is down

- Local notifications still appear on the desktop and queue for upload.
- Server notifications wait on the server until the device reconnects.
  They wait in a table, so they are still there after a restart.

## Storage

The tables are laid out so that a later feature only adds a table or a
row, and never changes the `notifications` table.

- **`notifications`** holds only the notification itself.
- **`notification_kinds`** holds the kinds. A module adds its kind as a
  row.
- **`notification_answers`** holds the replies, with who replied and
  when. The table allows several per notification.
- **`notification_snoozes`** holds the snoozes.
- **`notification_forwarded_sources`** holds the source of a forwarded
  notification.
- **`notification_source_requests`** holds the requests sent to a source
  device and not yet confirmed by it, one row per delivery id: whether to
  open or to reply, and the words of the reply. It does not refer to
  `notifications` either: a reply goes out also when the notification is
  deleted.
- **`notification_unconfirmed_deliveries`** holds the deliveries,
  changes and removals sent and not yet confirmed by their device, one
  row per delivery id, in the order they were first sent, also while
  quiet hours or a snooze hold a delivery back: what was sent
  (`message_type`), for a delivery the arrival it was sent with, and how
  often it was sent again on a live connection (`live_tries`). It
  does not refer to `notifications`, because a removal outlives its
  notification; the hub drops a notification's rows itself. A held
  delivery in `notification_deliveries` was never sent and has no
  delivery id.
- **`notification_settlements`** holds when a notification was settled.
- **`notification_sending_assistants`** holds the assistant that sent it.
- **`past_notifications`** is the history: what left Notifications some
  time after it was settled, with its answer. Nothing shows it yet. When
  the source removes its notification, such as an email that is no longer
  kept, it goes from the history too. The rest stays for ever, as
  [the history does by default](data-and-sync.md#how-long-history-is-kept).
  A limit per kind has its tables, but no save and no clean-up yet.
- **`notification_possible_code_marks`** marks a new email's notification
  whose text may hold a login code.
- **`person_devices_that_say_more`** holds the household devices a person
  allows to say more, a row per device.
- The code handles one reply and one snooze per notification for now.
- **The running server hooks up the notifications service** in a small
  backend package of its own, "Notifications wired in the server": one
  service in the server, every message of a signed-in device handed to
  it, a tick about once a minute, rules and quiet hours from Settings,
  and `notifications.delivered`, `changed` and `removed` sent to the
  devices. The shared screens in the desktop app wait for it (decision
  1201).
- **The form of a device is a small backend package of its own,**
  "Device form at sign-in": the form field of the sign-in message, the
  form kept with the device, and the phone fallback in the routing
  (decision 1226).

## Open questions

- When does the server count a web app as closed?
  Reading: when it is not connected, or did not confirm within 10 seconds. It
  cannot tell a closed page from one that is open without home. That page
  may ring by itself and get the notification too.
