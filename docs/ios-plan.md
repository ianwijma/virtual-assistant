# The plan for iPhone and iPad

The order in which the iOS app is built, as parts that each fit one
thread. It follows [the research](reference/ios.md) and decisions 2569 to
2578. The same plan as a page is the
[Heem iOS Plan](https://artifact.wijma.cloud/page/obffhph6).

Status: written on 28 December 2026 for the owner to review. Nothing is
built yet.

- The owner starts every thread. The rules are those of
  [the kick-off](implementation-kickoff.md), but a thread brings the Heem
  iOS Plan page up to date, not the Heem Build Plan.
- At most two building threads run at the same time on the development
  machine.
- There are no dates. How long a part takes is not known before the trial.
- Stages 1 to 3 need no paid account.
- Stage 1 is a trial. The first supported version is stages 1 to 4, for the
  iPhone and the iPad.
- Whether threads may start before the first release is out is question 136 in
  [the open questions](open-questions.md).

## Stage 1: The trial

Ends when: Heem opens on the owner's iPhone and answers in Chat.

### iPhone and Apple account

Needs the owner.

- An iPhone 11 or later on iOS 26 or later, and a USB cable to the Linux
  computer.
- A free Apple account, apart from the owner's own: the tools that install
  from Linux sign in with it.

Needs: Nothing.

Done when: The iPhone trusts the Linux computer over USB.

### iOS project and build

- The Apple project in `gen/apple`, with the scene manifest.
- All that later parts need in `Info.plist`, so that they do not change it at
  the same time: the texts that ask for the microphone, the home network,
  alarms and the camera, the background mode for audio, and `_heem._tcp` as the
  service that the app looks for at home.
- One widget extension in that project, with two placeholders registered in
  it: the timer that counts down, and the widget. The parts on alarms and on
  the widget each fill in the folder of their own.
- A workflow that builds an unsigned app on GitHub's macOS runner, on a
  pull request that changes the iOS project. It holds no secrets.
- The shell in Rust builds for iOS: the opener plugin, which `open_page`
  uses on every phone, is a dependency and registered there too, and the
  modules that say Android but mean every phone are included.
- Swift bindings from the same UniFFI source.
- The workflow also runs when the shell's Rust code or its `Cargo.toml`
  changes.

Owns: `apps/client/src-tauri/gen/apple`, `.github/workflows/ios.yml`, and
the iOS conditions in `apps/client/src-tauri`

Needs: Nothing.

Done when: The workflow gives an app file that holds the Rust core, the page
and the widget extension.

### The page on iPhone and iPad

- The page knows an iPhone and an iPad. An iPad says that it is a
  Macintosh, and is taken for a desktop now.
- The screens keep clear of the notch and the home bar.
- What only Android has does not show.

Owns: `apps/client/src/phone`, `apps/client/src/setup/device-form.ts`

Needs: Nothing.

Done when: Tests with the user agents of an iPhone and an iPad give phone
and tablet.

### Install from Linux

- Choose the tool that signs with the free account and installs over USB,
  tried on the iPhone's iOS version. It has to sign the widget extension
  too.
- Developer Mode on the iPhone, which an app that is installed this way needs.
  Its switch shows only after a computer has paired with the iPhone.
- One recipe that takes the app file of a build and installs it, and one
  that shows the app's logs.
- Written down in the development machine's document, with the weekly
  install.

Owns: `scripts/ios`

Needs: iPhone and Apple account, iOS project and build

Done when: One command puts a build of GitHub on the iPhone, and it opens.

### First run on the iPhone

- Everything joined: set-up with a typed address, sign-in and Chat.
- What does not work goes into issues, and this plan is corrected.

Needs: The page on iPhone and iPad, Install from Linux

Done when: The owner sends a message in Chat on the iPhone and gets an
answer.

## Stage 2: Every day, with the app open

Ends when: The owner talks with Heem on the iPhone, and an alarm rings with
the app closed.

### Finding the server

- Apple's Bonjour browser fills the same list as on Android.

Owns: `apps/client/src-tauri/src/discovery`

Needs: First run on the iPhone

Done when: The set-up on the iPhone lists the server at home.

### Reset and sign out

- An app on iOS cannot restart itself, so the app starts anew inside its
  process.

Owns: `apps/client/src-tauri/src/reset`

Needs: First run on the iPhone

Done when: After a sign out the set-up shows, and nothing of the last person
is left.

### Voice on iOS

- The microphone and the speaker in Swift, over the same Rust as Android.
- The relay on iOS gets the voice wired in, where it starts with none now,
  and the app states at sign-in what the iPhone can do.
- The wake word and a call, while the app is open. A call that the person
  started goes on when the iPhone is locked, with Apple's background mode for
  audio.
- A phone call, a headset and another app that take the sound, and give it
  back.

Owns: the voice folder of the iOS project

Needs: First run on the iPhone

Done when: A spoken question is answered aloud on the iPhone, also after a
phone call came between.

### Alarms on iOS

- Alarms and timers from the phone's own copy, through AlarmKit, with Stop
  and Snooze.
- The permission for alarms. Without it nothing rings, so Heem says so when
  the person refuses it.
- The view that AlarmKit needs to show a timer that counts down, in the
  widget extension. Without it such a timer may not ring.
- What the person did reaches the server.

Owns: the alarm folder of the iOS project, and its folder in the widget
extension

Needs: First run on the iPhone

Done when: An alarm and a timer that counts down both ring with the app
closed and the iPhone on silent.

### Widget on iPhone and iPad

- A widget for the home screen and the lock screen. A touch opens Heem and
  it listens at once. On a locked iPhone the person unlocks it first.

Owns: the widget's folder in the widget extension

Needs: Voice on iOS, Widget design

Done when: A touch on the widget of the home screen starts a conversation
without another touch, and one on the lock screen does so after unlocking.
The iPad is checked in the part Household iPad.

### Widget design

Runs beside.

- Several designs of the widget, shown to the owner, for iOS and Android.

Needs: Nothing.

Done when: The owner has chosen one.

### Widget on Android

- The same widget on Android. It needs nothing of iOS.

Owns: a widget folder of the Android project

Needs: Widget design

Done when: A touch on the widget starts a conversation without another
touch, on an unlocked phone.

## Stage 3: The household iPad

Ends when: An iPad in a room does what an Android tablet does, as far as
Apple allows.

### An iPad

Needs the owner.

- An iPad that runs iPadOS 26 or later.

Needs: Nothing.

Done when: The iPad trusts the Linux computer over USB.

### Kiosk mode as a capability

- A device says at sign-in, in its stated capabilities, whether the app can
  hold it in kiosk mode. A device that says nothing cannot, as with every
  capability.
- The Android app says that it can.
- The server keeps that with the device and gives it to the admin panel with
  the device's details.

Owns: the capability in `crates/protocol/src/session.rs`, its lines in
`apps/server`, and the Android app's stated capabilities in
`apps/client/src-tauri`

Needs: Nothing.

Done when: The Android app and a fake iPad sign in, and the device's details
tell them apart, also after the server was restarted.

### Household iPad

- The household screen with the wake word, and a screen that stays on.
- Guided Access as the kiosk. The set-up explains how a person starts and
  ends it, as the app cannot.
- An iPad does not state the capability. So the admin panel hides the "Kiosk
  mode" switch, and the tablet screen leaves out the swipe and the admin's
  code.
- What a removed iPad shows while Guided Access still holds it.

Owns: the household folder of the iOS project, and the kiosk parts of
`apps/client/src/tablet` and `apps/web-admin/src/pages/devices`

Needs: Voice on iOS, Reset and sign out, Widget on iPhone and iPad, An iPad,
Kiosk mode as a capability

Done when: The iPad answers the wake word from its idle screen after a
night. The switch and the swipe are gone for an iPad, and still there for an
Android tablet. An iPad that an admin removes shows nothing of the household
any more, and says how to end Guided Access. A touch on the widget starts a
conversation on the iPad.

### Room light with the camera

- The camera as a light meter, calibrated over the day (decision 731).
- The permission for the camera. Without it the screen does not follow the
  light, and the settings say so.

Owns: the light folder of the iOS project

Needs: Household iPad

Done when: The iPad goes dark when the lamp in the room is switched off.

## Stage 4: Push

Ends when: A notification with its text arrives on a closed iPhone, away
from home and without Tailscale.

### Pay for Apple's account

Needs the owner.

- The Apple Developer Program, $99 a year. Enrolling works from an iPhone.

Needs: First run on the iPhone

Done when: The membership is active.

### Signed builds through TestFlight

- The app's identifier, which the owner confirms first: it cannot change
  after the first upload.
- The notification extension in the Apple project, with a placeholder. The
  part Notifications on iOS fills it in.
- The distribution certificate, and the profiles for the app, with push, and
  for both extensions. The app and the notification extension share a place
  for the key. The app also gets the background mode for remote
  notifications.
- Apple's questions on encryption, which a build has to answer before it can
  be tested. The owner gives the answers, as they are a legal statement.
- The workflow signs and uploads. The certificate and the App Store Connect
  key are in a protected GitHub environment, and never reach a pull request
  from outside.
- The app registers with Apple for push. A test build shows its push address
  on the screen, for the relay's check. It never goes into the logs, as they
  can be sent with a bug report.

Owns: `.github/workflows/ios.yml`, and the targets, the entitlements and
`Info.plist` of the Apple project

Needs: Pay for Apple's account

Done when: A build arrives in TestFlight on the iPhone, and gets a push
address from Apple.

### Push messages in the protocol

- The messages with which an iPhone gives its server a push address and
  agrees on a key, renews both, and withdraws them at a sign out or when the
  device is removed.
- The form of an encrypted notification. Apple allows 4 KB in all, so a text
  that is too long is shortened before it is encrypted.
- The form of an encrypted alarm change, for Apple's silent push. It holds the
  alarm itself, so the iPhone needs no connection to home to apply it: its id
  and version, when it rings, its repeats and its name, or that it was
  removed, switched off, stopped or snoozed. A stop and a snooze name the ring
  they are for by its `due_at`, and a snooze says until when, as a moment and
  not as a number of minutes.
- What the server gives the relay with each push: the push address, whether it
  is an alert or a silent one, and the encrypted text.
- The message with which an iPhone confirms which version of which alarm it
  has scheduled, or that it removed one. It sends it only after AlarmKit has
  accepted the change.
- With an alarm, the devices it rings on that have not confirmed it yet. The
  server tells every client that shows the alarm, and again when that
  changes.

Owns: a file for push in `crates/protocol`, and the new lines in its
`timers.rs`

Needs: Nothing.

Done when: The messages are merged, with a fake iPhone that registers, reads
an alarm change and confirms it.

### Encrypted push from the server

- The server keeps a push address and a key for each iPhone, in a table of
  its own, and drops them when they are withdrawn.
- It encrypts a notification with that key before it leaves the house.

Owns: a push module in `apps/server`

Needs: Push messages in the protocol

Done when: The fake iPhone reads the notification with its key, also one
that was too long. Without the key it cannot be read, and after a sign out
nothing is sent.

### Push relay

- A small service that passes encrypted notifications on to Apple. It keeps
  no text and cannot read any.
- It sends the two kinds that Apple tells apart, each with the headers Apple
  asks for: an alert, and a silent push.
- It signs in to Apple with a push key of its own, for the app's confirmed
  identifier. The key stays on the relay.
- Hosting it goes through a thread in the homelab project.

Owns: a new app in `apps`

Needs: Signed builds through TestFlight, Encrypted push from the server

Done when: Apple accepts an alert and a silent push from the owner's server,
through the hosted relay, for the push address of a TestFlight build. The
silent one is a test message, as the server sends real ones only from the part
Alarms by push: the server.

### Notifications on iOS

- The permission to show notifications. When the person refuses it, the
  settings say that nothing shows.
- The app gives its push address to the server over the paired connection, and
  does so again when Apple changes it.
- The key is kept where both the app and the extension can read it, also on a
  locked iPhone, and is deleted at a sign out. It never leaves the iPhone in a
  backup. After a restart it can be read only once the iPhone was unlocked.
- The extension that decrypts the text on the iPhone, and shows only that
  there is something new when it cannot.
- The actions of a notification.
- Only the push makes a notification of the system. What comes over the
  connection fills the app's list. While Heem is on the screen it shows its own
  card, and the app tells iOS not to show the push as well.
- The push and the delivery over the connection carry the same delivery id. The
  extension keeps which ones it has shown, so the app makes no card for those.
  One whose push was lost does get a card, as soon as Heem is on the screen.
- The receipt goes to the server when the app next connects, and only once
  the app's own list holds the notification. This is the rule for an iPhone in
  [the design](design/technical/server/notifications-and-routing.md#devices-confirm-what-they-received).

Owns: the notification folder of the iOS project

Needs: Signed builds through TestFlight, Push relay

Done when: A notification shows its text on a closed and locked iPhone without
Tailscale, when the iPhone was unlocked since it started and its settings show
previews on the lock screen. There is one alert when Heem stays open and the
connection is faster than the push, and one when Heem is opened after the push.
One whose push was lost shows as a card when Heem is opened. Each is in the
app's list once, and the server has the receipt.

### Alarms by push: the server

- A silent push when an alarm is set, changed, switched on or off, removed,
  stopped or snoozed on another device.
- The server knows which version of its alarms an iPhone has confirmed, and
  keeps that in a table, so it still knows after a restart.
- It tells the clients which iPhone has not confirmed an alarm yet, and tells
  them again when it has.
- For an alarm that the iPhone has not confirmed, the server sends the ring as
  a notification with sound by push, 10 seconds after the moment, also when
  the iPhone is not connected. For one it
  has confirmed it sends none (decision 2578).

Owns: the push module in `apps/server`, and its lines in the timers module

Needs: Encrypted push from the server

Done when: The fake iPhone gets each change. The notification goes out for an
alarm it did not confirm, and for one that changed after it confirmed, and
not for one it holds, also when the server was restarted in between. The
client that set the alarm hears that it is not confirmed, and then that it is.

### Alarms by push: the warning

- Where an alarm is set, the desktop, the phone and the tablet say that an
  iPhone with the app closed might not get it, until it has confirmed it.
- The device's own copy of the alarms holds what the server says about that,
  and the screens read it there.

Owns: the timers screens in `packages/screens`, and the new lines in
`crates/core/src/timers` and the client's device copy

Needs: Alarms by push: the server

Done when: The tablet shows the warning, and takes it away when a fake iPhone
confirms to the real server.

### Alarms by push: the iPhone

- A silent push sets, changes, removes, stops or snoozes the alarm in AlarmKit
  and confirms it to the server when home can be reached.
- A late stop leaves a later snooze alone. A snooze from another device is set
  as an alarm for its own moment, also when the iPhone missed the first ring:
  AlarmKit's own snooze works only on an alarm that rings.
- Away from home without Tailscale the iPhone cannot confirm. The alarm and
  the server's notification can then both come. That is better than an alarm
  nobody hears.
- Apple may drop a push. So each time the app wakes or connects, it puts
  AlarmKit in step with all of the server's alarms, not only with the last
  change. Until then an alarm that was removed elsewhere can still ring.

Owns: the alarm folder of the iOS project

Needs: Alarms on iOS, Notifications on iOS, Alarms by push: the server

Done when: Each of these is seen by itself. After a push that arrived at home,
the alarm rings on a closed iPhone without a second alert, a removed one does
not ring, and a stop on another device ends the ring. With the app swiped
away, so that the push is not handled, the notification comes. An alarm whose
removal was dropped is gone after the next connection, and one that rings by
then stops.

## Stage 5: App Store, later

Ends when: Heem is in the App Store.

### Licence permission

- The permission of decision 763 in `LICENSE`. It is decided, and not in
  the file yet.

Owns: `LICENSE`

Needs: Nothing.

Done when: The text is in the repository, before the first outside
contribution.

### App Store review

- A demo server for Apple's reviewer.
- The notice and the permission for AI of a third party.
- A privacy policy, linked in the app and in App Store Connect, and Apple's
  form on what data the app collects.
- The check on "Sign in with Google", which Apple allows only beside a way to
  sign in that keeps the email address private. See question 139 in
  [the open questions](open-questions.md).
- The check whether a person has to be able to delete their account in the
  app. Apple asks that of an app in which people make one.
- The name in the store.

Needs: Alarms by push: the iPhone, Alarms by push: the warning, Room light
with the camera, Finding the server, Widget on iPhone and iPad, Licence
permission

Done when: Apple has approved the app, and it installs from the App Store and
answers in Chat.
