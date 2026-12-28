# The plan for iPhone and iPad

The order in which the iOS app is built, as parts that each fit one
thread. It follows [the research](reference/ios.md) and decisions 2441 to
2449. The same plan as a page is the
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

- The Apple project in `gen/apple`, with the scene manifest and the texts
  that ask for the microphone and the home network.
- A workflow that builds an unsigned app on GitHub's macOS runner, on a
  pull request that changes the iOS project. It holds no secrets.
- The Rust code that says Android but means every phone, and Swift
  bindings from the same UniFFI source.

Owns: `apps/client/src-tauri/gen/apple`, `.github/workflows/ios.yml`

Needs: Nothing.

Done when: The workflow gives an app file that holds the Rust core and the
page.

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
  tried on the iPhone's iOS version.
- One recipe that takes the app file of a build and installs it, and one
  that shows the app's logs.
- Written down in the development machine's document, with the weekly
  install.

Owns: `scripts/ios`

Needs: iPhone and Apple account, iOS project and build

Done when: One command puts a build of GitHub on the iPhone.

### First run on the iPhone

- Everything joined: set-up with the QR code or a typed address, sign-in
  and Chat.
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
- The wake word and a call, while the app is open.
- A phone call, a headset and another app that take the sound, and give it
  back.

Owns: the voice folder of the iOS project

Needs: First run on the iPhone

Done when: A spoken question is answered aloud on the iPhone, also after a
phone call came between.

### Alarms on iOS

- Alarms and timers from the phone's own copy, through AlarmKit, with Stop
  and Snooze.
- What the person did reaches the server.

Owns: the alarm folder of the iOS project

Needs: First run on the iPhone

Done when: An alarm rings with the app closed and the iPhone on silent.

### Widget on iPhone and iPad

- A widget for the home screen and the lock screen. A touch opens Heem and
  it listens at once.

Owns: the widget folder of the iOS project

Needs: Voice on iOS, Widget design

Done when: A touch on the widget starts a conversation without another
touch, on an unlocked iPhone.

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

### Household iPad

- The household screen with the wake word, and a screen that stays on.
- Guided Access as the kiosk. The set-up explains how a person starts it,
  as the app cannot.

Owns: the household folder of the iOS project

Needs: Voice on iOS, An iPad

Done when: The iPad answers the wake word from its idle screen after a
night.

### Room light with the camera

- The camera as a light meter, calibrated over the day (decision 731).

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

- The workflow signs and uploads. The key is in a protected GitHub
  environment, and never reaches a pull request from outside.

Owns: `.github/workflows/ios.yml`

Needs: Pay for Apple's account

Done when: A build arrives in TestFlight on the iPhone.

### Encrypted push from the server

- The server keeps a push address and a key for each iPhone, in a table of
  its own.
- It encrypts a notification with that key before it leaves the house.

Owns: a push module in `apps/server`

Needs: Nothing.

Done when: A test client with the key reads the notification, and without
the key it cannot be read.

### Push relay

- A small service that passes encrypted notifications on to Apple. It keeps
  no text and cannot read any.
- Hosting it goes through a thread in the homelab project.

Owns: a new app in `apps`

Needs: Pay for Apple's account, Encrypted push from the server

Done when: A push from the owner's server reaches Apple through the hosted
relay.

### Notifications on iOS

- The extension that decrypts the text on the iPhone, and shows only that
  there is something new when it cannot.
- The actions of a notification, and the receipt to the server.

Owns: the notification folder of the iOS project

Needs: Signed builds through TestFlight, Push relay

Done when: A notification shows its text on a closed iPhone without
Tailscale.

### Alarms by push

- A silent push that sets an alarm made on another device.
- At the moment of ringing an ordinary notification with sound, when the
  iPhone did not confirm the alarm.
- Heem says so where the alarm is set: an iPhone with the app closed might
  not get it.

Owns: the alarm folder of the iOS project

Needs: Alarms on iOS, Notifications on iOS

Done when: An alarm set on the tablet rings on a closed iPhone or shows as a
notification, and the tablet shows the warning.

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
- The app's identifier and name, which cannot change after this.

Needs: Alarms by push, Household iPad, Widget on iPhone and iPad, Licence
permission

Done when: Apple has approved the app.
