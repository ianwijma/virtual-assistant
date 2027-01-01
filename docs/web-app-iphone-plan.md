# The plan for the web app on iPhone and iPad

What has to change so that the [web app](design/technical/clients/web-voice.md)
serves an iPhone and an iPad, in place of an iOS app (decision 2629). It
builds on [the web app plan](https://artifact.wijma.cloud/page/uqvy0o27) and
its slices, which are named here by number. The research is in
[iPhone and iPad](reference/ios.md#the-web-app-on-an-iphone).

Status: a plan. The parts are not work packages yet, and the owner starts
every thread. All of it is in the first release (decision 2633). Slice 14, the
test of the web app as a whole, does not wait for it (decision 2811): the
iPhone and the iPad are still to be tried, in the parts below.

## What a person gets

| | iOS app, set aside | Web app on an iPhone |
|---|---|---|
| Needs | A build on macOS, a signed install; for push $99 a year | The household's certificate, installed once |
| Screens, lists, chat | Yes | Yes, the same screens |
| Talking | Yes | Yes, while it is open |
| Start talking | A widget, no touch in Heem | The icon, then one touch. iOS asks for the microphone again at each start (reported) |
| Wake word | While it is open | While it is open |
| Notifications while closed | Yes | Yes, once it is on the Home Screen |
| Alarm while closed | Rings, also in silent mode | One notification, which may be silent |
| Works without home | Yes | Yes, except the assistant and voice |

## What changes in the slices that exist

These are small. The thread of the slice takes them along.

| Slice | What it adds for the iPhone |
|---|---|
| 6. Set up in the browser | In Safari on an iPhone or iPad it shows the pane of [Heem on the Home Screen](#heem-on-the-home-screen) before the choice screen. Only this slice makes the set-up |
| 7. The personal app | How its pages get their addresses follows what the try finds: moving between pages may make iOS ask for the microphone again |
| 8. Notifications while it is open | Its service worker is written so that push can be added to it. Its line "never to a closed page" no longer holds (decision 2630) |
| 9. Sound in the browser | The microphone is opened once and kept while the page is visible, so that iOS asks as rarely as it can. How often that is, the try finds out. A phone call that takes the microphone is recovered from |
| 11. The household screen | It is also tried on an iPad, on the Home Screen |
| 14. Tested as a whole | Nothing: it goes ahead without an iPhone (decision 2811). [Tried on iPhone and iPad](#tried-on-iphone-and-ipad) does that later |

## The parts

| Part | Needs | Can start |
|---|---|---|
| [A try on a real iPhone](#a-try-on-a-real-iphone) | Nothing | Now, first |
| [Heem on the Home Screen](#heem-on-the-home-screen) | Slice 5, the try | After slice 5, and before slice 6 is finished |
| [Push from the server](#push-from-the-server) | Slice 2 (done), the try | After the try |
| [Notifications while closed](#notifications-while-closed) | Slices 6 and 8, Heem on the Home Screen, Push from the server | |
| [Alarms on a closed web app](#alarms-on-a-closed-web-app) | Slice 12, Notifications while closed | |
| [Widget design](#widget-design) | Nothing | Now |
| [Widget on Android](#widget-on-android) | Widget design | |
| [Tried on iPhone and iPad](#tried-on-iphone-and-ipad) | Slice 13, and every part above except the widget | Before the first release |

### A try on a real iPhone

A research thread. It comes first, because the rest stands on it: nobody has
yet tried a Home Screen app with a certificate of the household's own.

- A small test page on the home network, with a certificate from a test
  authority that is installed on the iPhone the way Heem does it.
- It answers, in Safari and from the Home Screen:
  1. Does the service worker start with such a certificate?
  2. Can the page ask for push, and does a push arrive while it is closed,
     at home and away?
  3. How often does iOS ask for the microphone: at each start, after a
     minute without use, when moving between pages?
  4. Does sound play after one touch, and again after a phone call?
  5. Is the storage of the Home Screen really apart from Safari's, and is it
     still there after a restart?
  6. Does the screen stay on?
  7. Does a touch on a notification open the right page: with the app closed,
     in the background, and away from home?
- The test authority is taken off the iPhone afterwards.

Needs: an iPhone 11 or later on iOS 26, in the owner's hands. No Mac and no
Apple account for developers.

Done when: Each answer is written into [the research](reference/ios.md).

If question 1 or 2 fails, an address with a public certificate is needed
first: a domain name of the household, or
[issue 905](https://github.com/ianwijma/virtual-assistant/issues/905). That
goes to the owner before anything else is built.

### Heem on the Home Screen

- A web app manifest and Heem's icons, so that it opens without the bars of
  the browser. This is built, and is still to be tried on an iPhone.
- A pane that shows, in Safari on an iPhone or iPad, how to add Heem to the
  Home Screen, with "Open as Web App" left on. Slice 6 puts it before the
  set-up: Safari and the icon each have their own storage, so a set-up made in
  Safari would have to be made again.
- A person may go on in Safari. The page then says that notifications while
  closed do not work there.
- The page keeps clear of the notch and the bar at the bottom.
- The screen with the steps is shown to the owner first, as pictures.

Owns: the manifest, the icons and the Home Screen pane in `apps/web-voice`.

Done when: On an iPhone, Safari shows the pane, and Heem opens from its icon
without the pane and without browser bars.

### Push from the server

The server part, merged before the page.

- The server makes one key pair for push, once, and keeps the secret half
  with its other secrets. A backup holds it: without it every browser has to
  switch notifications on again.
- New messages: a personal web app asks for the public key, hands in what its
  browser gave it, and takes that back. It is three values: the address, and
  the keys `p256dh` and `auth`, which the text is encrypted with. They count
  only for the signed-in device that sent them, and stay out of the logs.
- They get a table of their own, a row for each device. A sign-out, a reset
  or a removed device deletes the row, and so does the answer that an address
  no longer exists.
- The server sends a push for a device by the rules in
  [notifications and routing](design/technical/server/notifications-and-routing.md#a-web-app-that-is-closed).
- The text is encrypted for that one browser. A push holds about 4 KB, so a
  long text is cut.
- The server sends only to the push services of Apple, Google, Mozilla and
  Microsoft, over HTTPS. It checks that when an address is handed in and at
  each send, and follows no redirect.
- The contact address that a push has to name is the project's page, never a
  person's email address.
- A push service that is busy or away is tried again with a growing wait, for
  as long as the push may live: 5 minutes from the due moment for a timer or
  an alarm, a day for the rest. Before each try the server checks that it is
  still wanted.
- The answer to a confirmed delivery says whether a push was sent for it, so
  that the page knows whether to alert. When that push fails for good, the
  page is told and alerts after all.

Owns: a push folder in `apps/server/src/notifications`, its migration, and a
file of its own in `crates/protocol/src`.

Done when: A stand-in push service gets one push for one notification to a
device that is not connected, and the test can decrypt it with the device's
keys. It gets none for a removed device, or for a notification that was
settled before a second try. An address outside the four services is
refused.

### Notifications while closed

- The button in Notifications also switches on push, in every browser that
  has it.
- The service worker shows the title and the text. A touch opens Heem at that
  notification.
- Every push shows something: browsers take the permission away from a page
  that stays silent.
- Either the page alerts or the push does, never both. The page alerts only
  when the server says that no push was sent, or that it failed. The page
  stores the notification, and only that counts as received.
- The worker does not alert again for a push that arrives twice, nor for a
  notification that the saved copy knows as settled or removed.
- The worker keeps the text it showed, so a touch can show it without home.
- When iOS opens Heem without saying what was touched, the newest is on top.
- The page takes down what was settled elsewhere when it opens.
- Each time it opens, the page checks that the server still has the right
  address for this browser.
- Reset, also without home, and Sign out end push in the browser, in the
  order of [settings](design/technical/server/settings.md#reset).
- The set-up at the Tailscale address says to switch notifications on in one
  of the two, since both would show each one.

Owns: the service worker and the notification settings in `apps/web-voice`.

Done when: With Heem closed on an iPhone and in Chrome on a computer, a
notification shows on both, once, and is not told again. A touch opens Heem
at that notification, or with it on top where iOS does not say what was
touched. After a reset without home, a
notification for the last person no longer shows in that browser.

### Alarms on a closed web app

- When an alarm or a timer that was set for a web app is due and that web app
  is closed, every closed web app of the person gets one notification
  (decision 2635), also in quiet hours (decision 2636).
- At the due moment the server asks the person's connected web apps whether
  their page is awake. One without an answer within 10 seconds counts as
  closed.
- A stop, a snooze or a change takes back what was not sent yet.
- Other devices ring by the rules that hold now (decision 2591).
- When a person sets one on a web app, by hand or by asking, Heem says that
  this device does not ring while Heem is closed.
- The wording is shown to the owner first.

Owns: the due rule for web apps in `apps/server/src/timers`, and the line in
the timer screens and in the timer tools.

Done when: An alarm that is due on a closed iPhone shows one notification
there and rings on the setter's Android phone. An alarm that was stopped
elsewhere before that sends none.

### Widget design

- Several designs of the Android widget, shown to the owner.

Done when: The owner has chosen one.

### Widget on Android

- A widget for the home screen of Android. A touch opens Heem and the
  assistant listens at once (decision 2632). On a locked phone the person
  unlocks it first (decision 2638). It needs nothing of the web app.

Owns: a widget folder of the Android project.

Done when: On an unlocked phone, a touch on the widget starts a conversation
without another touch. Where the widget can be touched on a locked phone, it
does so right after unlocking.

### Tried on iPhone and iPad

- The whole way on a real iPhone: certificate, Home Screen, set-up, chat,
  talking, a notification and an alarm while closed, a touch on a
  notification with the server off, and at the Tailscale address.
- The household form on an iPad: the screen stays on, it hears the wake word,
  and what a person has to touch after a restart. Guided Access can hold the
  iPad in Heem; a person starts it by hand.
- [The guide of the web app](install-web-app.md) gets the steps for an iPhone,
  with pictures, and what an iPhone can not do.

Needs also: an iPad, for the household form only.

Done when: Somebody who follows the guide gets Heem on an iPhone without
help, and each difference from the design is fixed or written down.

## Not in this plan

- An iOS app. Its plan and pages are kept in
  [pull request 899](https://github.com/ianwijma/virtual-assistant/pull/899),
  closed and not merged.
- A widget on an iPhone, listening with the screen off, and an alarm that
  rings while Heem is closed. A web page cannot do these on iOS.
- The web app on a public domain, which is issue 905.
