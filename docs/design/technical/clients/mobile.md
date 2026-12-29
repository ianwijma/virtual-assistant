# Phone and tablet app

The app for phones and tablets, in personal use and as a household voice
device. Part of [the clients design](README.md).

Status: draft. Android is in the first release. iOS follows after it and
is planned for from the start.

## Two uses

| Use | Device | What it does |
|---|---|---|
| Personal | A person's phone | Their notifications, shared clipboard and assistants. It also receives household events, such as a broadcast, and can be targeted directly |
| Household | A tablet or a phone in a room, in kiosk mode | A voice device for everyone, with a screen. See [household tablet](household-tablet.md) |

It is one app. When it is installed, the person chooses to set it up as a
personal device or as a household device, and each choice has its own
sign-in flow. The app is set up with the same panes as every new device.
See [pairing](../server/pairing.md).

The rest of this file is the personal use. The layout follows the width of
the screen, so the phone app on a tablet gets the layout of its width. See
[the clients](README.md).

## The main screens

The app has several main screens and no fixed first one. A person chooses
which screen it opens on, in the settings of the app on that device.

| Screen | What it is |
|---|---|
| Overview | Notifications, with the assistant's card on top |
| Assistant | The character has the screen, ready to be talked to |
| Timeline | Everything of today in one stream, newest first |
| Chat | The conversation with an assistant as text |

- **The device builds the Timeline itself** from what it already gets:
  notifications, reminders and timers. There are no timeline messages in
  the protocol.

- **The bar has four buttons that the person sets, and one fixed
  "All" button.** The fixed button opens a sheet with every area: the
  lists, the clipboard, the settings and any module added later. An
  Edit button there changes the four. A new person's four are Overview,
  the assistant, Timeline and Chat. Anything can be one of the four: an
  area, a single list such as Shopping, and later a screen of a module.
  The four are set per device, on that device. See
  [settings](../server/settings.md).
- **The All sheet on the phone has a tile "Admin panel".** It is the quick
  link described under [Settings](#settings), and opens the panel in the
  phone's browser. It is a link and not an area, so it cannot be one of
  the four on the bar. From 600 wide it is the last entry of the side bar.
- **Back, the button or the gesture, goes out step by step.** It first
  closes what is open: the All sheet, then a page of the settings, then
  the settings. Then it goes to
  the screen the app opens on, and from there it leaves the app.
- **The Overview is Notifications, at every width.** It has the same
  three sections as on every device, with the assistant's card on top and
  no greeting. On a household tablet it has no Settled section; see
  [household tablet](household-tablet.md). The
  settled section is open at every width, with a label for each day. A new notification
  enters the top of the list and stays there until it has been seen, also
  one that needs no answer. While another area is open, a dot on the
  Overview button shows that something new arrived. The model is in
  [notifications and routing](../server/notifications-and-routing.md).
- **Talking is a call.** The figure has the screen above the tab bar,
  which stays, with Mute, Chat and End. A line of text under the figure can be switched on with a
  button, and the app remembers it. Chat folds the call into the
  conversation without leaving it. What an assistant shows pops up as a
  sheet low on the screen, with everything behind it dimmed. See
  [the clients](README.md).
- **A call has one device message each for starting, muting and ending
  it:** `call.start`, `call.mute` and `call.end`. See
  [the protocol](../server/protocol.md).
- **A widget starts a conversation,** on Android and on iOS. A touch on it
  opens Heem, and the assistant listens at once. On a locked phone the
  person unlocks it first. How it looks is not designed yet.
- **A touch on a clipboard item copies it to the phone.** Holding it
  opens the item, with its whole content and where and when it was
  copied. Its buttons are the actions of the desktop: Copy, Open, Save to
  a file, Pin, Send to a device and Delete. See
  [clipboard](../server/clipboard.md).

## Personal use

- A person signs in with their email address and a one-time code sent to
  it. See
  [identity and sharing](../server/identity-and-sharing.md).
- The phone cannot read the clipboard in the background. It uses a share
  action, a shortcut or a keyboard. See
  [clipboard](../server/clipboard.md).
- Remote access uses the installed Tailscale app first. See
  [networking](../server/networking.md).
- Vibration is a setting of the device, off unless switched on. It has
  three values: on, off in a conversation, and off. See
  [motion](../../visual/motion.md#sound-and-vibration).
- **The app says its form at sign-in.** The desktop build says desktop.
  The phone and tablet app says phone when the shorter side of the screen
  is under 600, and tablet from 600 (the layout's first step). The
  client's browser fallback uses the user agent for the same split. The
  web admin always says desktop, so it is never picked as a person's
  phone. See [web admin](web-admin.md#signing-in-and-out).

## How it is built

The UI is TypeScript, drawn with the shared component library, written
in React, in the system web view of Android. The lowest version of
Android the app supports is 13. Mainstream tablets sold since late 2022
reached Android 13 or later (verified for Samsung and Xiaomi; assumed
for Lenovo's promised updates). Amazon Fire tablets are not supported.
What a screen shows is kept in the Rust core, and the UI only presents
it, except short-lived state of a control, which lives in TypeScript. It
is the Tauri 2 project that also builds the desktop client: one project
for Linux and Android, and for iOS later. The Rust core runs natively
inside it. See [the clients](README.md).

Some parts stay native Kotlin on Android, whatever draws the screens.
The voice service is its own piece in Kotlin over the Rust core, apart
from the screens that Tauri draws. It covers:

- listening with the screen off. The microphone foreground service must
  already be running for this, since Android does not let an app start one
  from the background. Its ongoing foreground notification reads
  "Listening". While the phone has had no connection to the server for
  10 seconds and is trying again, it reads "No connection to the server.
  Trying again…", and when a connection is ready it reads "Listening"
  again. While the switches keep the microphone closed it reads
  "Connected, not listening". There is no second notification and no sound. Start-up before
  the first connection counts as no connection;
- kiosk mode;
- notifications without Google's push: the app's own foreground service
  holds one connection to the server. Android's Doze can pause it, so a
  notification can arrive late while the phone is idle, and the server
  sends what was missed on reconnect. After a dropped connection the
  device tries again after 1 second, the wait doubles each time up to
  30 seconds, and it keeps trying for as long as the app runs.
  UnifiedPush can come later. See
  [notifications and routing](../server/notifications-and-routing.md#a-phone-with-the-app-closed);
- sound routing, and the light sensor.

A touch on a notification in the phone's own list opens Heem. The
notification of a feedback report goes on to the admin panel in the
browser, at that report. See [feedback](../server/feedback.md).

The core has an entry point that works without the screens. A phone has
one relay, which belongs to the app's process and not to its screens:

- **Three switches say when a personal phone or tablet hears the wake
  word** (decision 2351): while the app is open, while it is closed, and
  while the device is locked. The first starts on, the other two off. The
  lock goes first: on a locked device only the third counts, whether the
  app is open or not. They are on the page Listening, under Voice in the
  settings. A household device has no switches and always listens.
- **Closed and locked need the owner's recorded voice** (decision 2352).
  Until then those two cannot be switched on, and count as off when the
  voice is removed later. With the app open the wake word works for
  everybody until a voice is recorded (decision 2297).
- **Swiping the app away keeps the connection, not always the
  microphone.** The relay goes on for as long as the voice service runs,
  so notifications and alarms arrive. The microphone is let go of when the
  switches say so. Screens opened again use the same connection. On a
  phone that is not signed in, swiping the app away ends all of it.
- **When the process dies, Android makes the voice service again** in a new
  one, without the screens. The service starts the relay from the kept
  sign-in and connects by itself. Screens that open later take that relay.
  A phone that is not signed in stops the service instead.
- **A phone that an admin removes while its screens are closed stops
  listening** as soon as the server answers its sign-in with "not known":
  the service stops and the process ends, and the notifications it had put
  up go away. What the device keeps stays, but hidden, until the same
  person pairs it again. See
  [removing a device](../server/pairing.md#removing-a-device).
- **A microphone that does not work never ends the connection,** so
  notifications and reminders go on. When it fails for a while, the phone
  tries again after 1 second, doubling up to 30 seconds, and the ongoing
  notification reads "The microphone is not available. Trying again…". It
  reads the same while Android gives the app silence instead of an error,
  as it often does during a call. When Android or the person does not
  allow it,
  the service goes on without a microphone and the notification reads
  "Heem stopped listening. Tap to open.". Opening the app listens again
  when the microphone is allowed.
- **A voice service that ends by itself while no screen is seen** leaves
  a silent notification with that same text, which stays when the process
  is gone.
- **Without screens only the latest session state is kept for them.** The
  rest they read from the device's own copy when they open.

### A ringing alarm or timer

- **It rings on Android's alarm volume,** repeating until it is stopped,
  also on silent and on vibrate, and with "Other sounds" off. A timer rings
  the same as an alarm (decision 2355).
- **Do Not Disturb is followed as Android's own alarm clock does:** it
  rings, unless the person blocked alarms there. The switch "Ring through
  Do Not Disturb", off at first, makes it ring then too. It needs Android's
  permission for Do Not Disturb (decision 2353). Android mutes every alarm
  sound while alarms are blocked, also of an app with that permission. So
  only then it plays as an accessibility sound, on the phone's speaker,
  with the media volume raised for as long as it rings.
- **Over the lock screen it has a screen of its own** (decision 2354): the
  time in a ring that pulses, the name below it, and Snooze and Stop at the
  bottom. While the phone is in use it is a card at the top with the same
  two buttons.
- **The phone rings from its own copy,** with an exact alarm of the system
  for the next one due, so it also rings without a connection, with the app
  closed and after a restart of the phone. It stays armed until the sound
  plays, and is tried again every 10 seconds. A ring that the server sends
  starts the sound at once, also when Android is late with the phone's own
  alarm for it.
- **A press on Stop or Snooze counts as heard,** also when the sound had
  failed: the person saw the alarm and dealt with it.
- **What is unsent is sent without the app.** While a ring, a stop or a
  snooze has not reached the server, a job of Android waits for a network
  and connects, again and again with a growing pause.
- **A phone that the server signed out rings nothing any more,** also not
  what was snoozed, and not after a restart without a connection. The phone
  keeps that it was refused until the server signs it in again.
- **A snooze goes with its alarm.** When the alarm was removed, switched off
  or changed meanwhile, its snooze does not ring.
- **What rings next is in storage that is readable before the first
  unlock,** the repeats of two weeks included, with what the person stopped
  or snoozed and the Do Not Disturb switch. After the first unlock the
  phone connects by itself, without its microphone.
- **When Android refuses the sound's service,** the notification itself
  sounds, over and over. It never falls back to something silent.
- **Stop and Snooze on a ring that the server sent** are kept until the
  server has them, and the snooze is armed on the phone too.
- **The name of an alarm follows Android's setting** for texts on the lock
  screen. Where the person hides them there, the alarm shows the time and
  "Alarm" or "Timer" only.
- **With notifications refused it rings, and opening Heem shows its screen**
  with Stop and Snooze. The settings say that the lock screen cannot show
  it.

Sound focus
and sync in the background are Kotlin of our own too. The link between
TypeScript and the Rust core is built and tested once and used in every
client. The Kotlin parts reach the core through bindings generated by
UniFFI; there is no hand-written JNI.

Tauri offers none of these, and its team does not plan kiosk mode
(Tauri issue 12634). See
[Tauri 2 as the shell](../../../reference/tauri.md).

The blur is CSS `backdrop-filter` in the system web view. How iOS is
drawn is not yet looked into.

### The Android build

- **The app identifier is `app.heem.client`** for release candidates, in
  `tauri.conf.json` and the Android project. It is provisional until the
  project's name and web address are chosen, and settled before the app
  is published in a store, since it cannot be changed after that.
- **One APK holds ARM64 (`arm64-v8a`, phones) and x86-64 (`x86_64`, the
  emulator on the development machine).** 32-bit ARM is not built.
- **On the screen,** the background runs behind the status bar and the
  navigation bar, the content keeps clear of both, and the screen
  resizes so the keyboard never covers the focused field. The Android
  project sets the window up for this. It gives the page the bar sizes
  as four CSS variables on the root element: `--android-inset-top`,
  `--android-inset-right`, `--android-inset-bottom` and
  `--android-inset-left`, in CSS pixels. The status bar, the navigation
  bar and a display cutout count as bars. While the keyboard is open the
  bottom value is 0, because the screen is resized for the keyboard.
  The client's screens pad their content with the larger of
  `env(safe-area-inset-*)` and `--android-inset-*`, defined once in
  `apps/client/src/safe-area.css`, and the page asks for the full screen
  with `viewport-fit=cover`. Every screen does so, and every layer over
  them: sheets, the call and its stage, and the notification cards. A layer
  that dims the screen runs behind the bars; what it holds does not. The
  page also asks the shell for the sizes when it starts
  (`window.HeemBars`), as sizes set while a page loads are lost.
- **The app is sideloaded for now and is not in a store.** Every APK,
  built locally or by CI, is signed with one fixed test key that is kept
  in the repository, `sideload-test.jks` in the Android project, and is
  not a secret. A new APK therefore installs over the old one without
  removing it. The key is not safe for a store, since anyone can sign
  with it. A lasting, secret release key is chosen before a store
  release.
- **The Android job also runs on a pull request that changes the Android
  project or its workflow,** so a broken build is seen before a release.
  There it builds the APK, keeps it as a workflow artifact and publishes
  nothing. A release candidate publishes the APK with the release.

## Settings

The app has a settings screen for this device, with the Save bar and a
section for dangerous actions such as a reset. At first, a person's own
settings live in the [admin panel](web-admin.md). The app has a quick
link, in the All sheet, that opens it already signed in, using the app's own sign-in. The link is
used once and is valid for 2 minutes; the browser then registers as a
personal device. See [the admin panel](web-admin.md#the-admin-backend). A household
device announces itself or uses an admin's invite, and waits for an
admin's approval. See [pairing](../server/pairing.md).

## iOS and macOS

macOS is built after the first release. iOS has [a plan](../../../ios-plan.md)
of its own, and the owner starts its threads. The project publishes its own
builds for each platform. Someone who builds their own version publishes it
themselves.

**The iOS app is built on GitHub's macOS runners,** so nobody needs a Mac.
A Mac is rented for a day only when a bug cannot be found otherwise.

**The lowest version is iOS 26,** on an iPhone 11 or later. AlarmKit, which
rings through silent mode and Focus, needs it.

**It starts as a trial on the owner's own iPhone, with a free Apple
account.** The app is installed again every 7 days. Apple gives push only to
a paid account, so the project pays for one when the work on push starts.

**The first supported version covers the iPhone and the iPad as a household
tablet.**

**An iPhone hears the wake word only while the app is open.** Apple lets
another assistant take the place of Siri only in Japan, on the side button
and without a wake word.

**Notifications reach an iPhone through a small relay run by the
project.** The home server encrypts the notification with a key that only it
and the iPhone have, and the relay passes it on through Apple's push. The
iPhone decrypts it. So the relay and Apple never see what it says, and it
also shows away from home without Tailscale. Only the push makes a
notification of the system: what comes over the connection fills the app's
list. While Heem is on the screen it shows its own card, and the push shows
nothing. See [how devices confirm](../server/notifications-and-routing.md#devices-confirm-what-they-received).

**An alarm that was set on another device is sent to a closed iPhone by
push.** Apple does not promise that such a push arrives. For an alarm that
the iPhone has not confirmed, the server sends the ring as a notification
with sound, 10 seconds after the moment as on every phone. That one is not
promised either, and silent mode can mute it. An alarm that the iPhone has
confirmed is left to the iPhone. Away from home without Tailscale it cannot
confirm, so the alarm and the notification can both come. Where the alarm is
set, Heem says that the iPhone might not get it. An alarm that was removed on
another device can still ring on an iPhone that did not hear of it. See
[timers](../server/timers.md).

**The project's own iOS build is published through the App Store under an
additional permission** of the licence, under section 7 of the GPLv3,
that allows distribution through app stores. The iOS build uses no
dependency under the GPL that lacks such a permission. See
[licensing](../licensing-and-hardware.md#licence).

## Open questions

- Which component is the assistant's card on top of the Overview? The
  phone design and the components page show it, but no component is
  named for it. The screens package draws it with a notification row for
  now.
  Feedback (owner, 2026-12-09): keep the notification row for now; a
  component thread designs the card.
- How long does an alarm sound on a phone when nobody stops it?
  Reading: 5 minutes, as on the desktop. After that a quiet notification
  stays, with Stop and Snooze.
- Two alarms or timers ring on a phone at once. What does Stop do?
  Reading: they are one ring with both names, and Stop ends both. So does
  Snooze.
- A touch on the notification of a report opens the admin panel. What
  does a touch on any other notification do?
  Reading: it opens Heem. Before, it did nothing.
- May a phone listen during a call with Heem when its switches are off?
  Reading: yes. The person started the call, so it has the microphone until
  the call ends, also when the phone is locked meanwhile.
- Which key signs the APK of the first release? The owner said "For now,
  Android apps are unsigned." Android does not install an APK without any
  signature.
  Reading: there is no secret key for now. The APK keeps the public test
  key, as decision 1322 says.

These are about iOS, from [the research](../../../reference/ios.md):

- The owner wants to "start with a schedule" for iOS. May the building start
  before the first release is out (decision 158)?
  Reading: the plan is all that is made now. After that the owner starts
  each thread when they like, also before the first release.
- The owner wants a widget to start talking quickly, in place of a button or
  a phrase to Siri. When does an iPhone hear the wake word then?
  Reading: only while the app is open. With the app closed the widget is the
  way in.
- Does the widget also start listening on a locked phone?
  Reading: no. The phone asks to be unlocked first, and then Heem listens.
- Apple allows "Sign in with Google" in an app of the App Store only beside a
  way to sign in that lets a person keep their email address private. It is
  not certain that the mailed code counts as one. What does the iOS app do?
  Suggested answer: the App Store build leaves "Sign in with Google" out and
  keeps the mailed code. Waits for stage 5 of
  [the iOS plan](../../../ios-plan.md#stage-5-app-store-later).