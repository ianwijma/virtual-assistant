# Web app

The phone and tablet app in a browser, so that nobody has to install
anything. Part of [the clients design](README.md).

Status: draft. The web app is part of the first release, as a personal and
as a household device (decision 2544). It replaces the voice page, which
was the talking screen only (decision 2545). How it looks is in
[the visual design of the web app](../../visual/voice-page.md).

## What it is

One web page that is the [phone and tablet app](mobile.md) in a browser. It
is not a design of its own. Like the app, it is one app in two forms:

| Set up as | What it is |
|---|---|
| Household, the main use | The household screen in a room, made for talking, as on the [household tablet](household-tablet.md): the idle screen, talking, and the household's lists and timers (decision 2589) |
| Personal | The full app: talking, Overview, Timeline, lists, timers and settings, as on a person's phone |

It is for devices the app does not support, and for people who do not want
to install the app. It is how Heem runs on an iPhone and an iPad (decision
2629), see [below](#iphone-and-ipad).

## Where it opens

- **At `/app` on the server's own address** (decision 2549). The admin
  panel stays where it is. The server serves both, so the page knows its
  server and does not search for it.
- **The admin panel has a link to it** (decision 2550), called "Open web
  app" (decision 2588).
- **A browser ties the page to the address it was opened at.** The sign-in,
  the saved copy and changes that wait belong to that address.
  At home the web app always opens at
  [the household's address](../server/networking.md#the-households-address)
  (decision 2590).
  When that changes, each browser is set up again, until moving to a new
  address is built.
- **A server without a household's address** has none to send a browser to.
  This is a server that was set up before the first set-up asked for it. The
  web app then opens at whichever address was typed (decision 2616).
- **Away from home it opens at the server's Tailscale address** (decision
  2579), when the household's address cannot be reached from there. The
  browser sees that as another web app: it is set up a second time, with
  its own sign-in and its own saved copy. Back home the person opens the
  household's address again. The install guide says where to find the
  Tailscale address.
- **A public domain comes later.** The same page on a domain of the project
  would need no certificate to be installed. That is
  [issue 905](https://github.com/ianwijma/virtual-assistant/issues/905).

## Next to the admin panel

The web app and the admin panel share one address, so the browser lets each
reach what the other stores. They are kept apart in the build:

- **Each has its own sign-in, storage and reset.** The link in the admin
  panel opens `/app` and hands over no sign-in.
- **The service worker belongs to `/app` only.** It never answers for the
  admin panel, the connection or the certificate page.
- **The way back uses the same one-time link as the phone,** for the admin
  panel itself, About you, Help and the review of a report. Only a personal
  page gets such a link, for its own person. A household page has "For an
  admin", as on the tablet. The tab is opened at the touch itself, or the
  page changes in the same tab, since a browser blocks a tab that opens
  later. A new tab gets nothing of what the first one stored.
- **It listens only when that is switched on in the web app,** also when the
  browser already allows the microphone for this address. On a household page
  it is on at first (decision 2749).

## One tab at a time

The web app works in one tab of a browser at a time (decision 2580). That
tab has the connection, the microphone, the saved copy and the timers.
Another tab says "Heem is open in another tab", with the button "Use here",
which moves the web app to it. That also works when the browser paused the
other tab, and without home: the browser itself keeps which tab has the
place. When home can be reached, the server ends the old connection before
it takes the new one. A tab that wakes up first checks that it still has
its place and its sign-in, before it shows, saves, rings or sends anything.

One browser holds one set-up per address, and this rule holds per address
too: the web app at the Tailscale address is a device of its own. To change
between personal and household it is reset first. Another profile of the
browser is another device.

## The certificate

It works as for the admin panel (decision 2547). The plain HTTP address
serves the page with the household's own certificate and the steps to
install it, and the buttons "Open web app" and "Open admin panel" (decision
2614). `/app`, and each address under it, shows that page too at the plain
HTTP address (decision 2617).
See [networking](../server/networking.md#ports-and-addresses).

A browser that does not trust the certificate first shows a warning. Where
the browser lets a person go past it, the page opens, but it is not relied
on for the microphone or for opening without home. Some browsers do not let
a person past it.

## Personal or household

When the page is first opened, the person chooses to use it as a personal
or as a household device, with the same choice screen and the same set-up
as in the [phone app](mobile.md), without the search for the server. A
personal page is signed in with a code, mailed or made by an admin, or with
[Google](../server/google-sign-in.md) where that is set up. A household page
joins as a household device does and waits for an admin's approval, also
after it was closed in between. See [pairing](../server/pairing.md).

- **A household page asks how to join** (decision 2660): "Ask an admin", or
  "I have an invite code", which asks for the six digits. Both then wait for
  an admin, and go on with the name and the room once approved (decision
  2829). It asks for no email address.
- **A page that is set up again can take its old place,** for example after it
  was deleted from the Home Screen. See
  [choosing an existing device](../server/pairing.md#choosing-an-existing-device).
- **A browser that was set up before has its old device filled in** at the name
  step, after the same person signed in (decision 2866). See
  [a browser is known again](../server/pairing.md#a-browser-is-known-again).
- **The page remembers how it was set up,** in that browser. Reset and Sign
  out follow the rules of the phone, or of the household tablet. See
  [settings](../server/settings.md#reset).
- **A shared computer is explained** (decision 2581). The saved copy stays
  in the browser when the page is closed, so anyone who uses the same
  browser can open it. The set-up of a personal page says so, and says to
  sign out when done, at each address where the web app was set up. The note
  is on the choice screen, under the choice, as soon as Personal is chosen
  (decision 2661).
- **When home removed the device,** the page hides its copy as soon as it
  hears that, and keeps it hidden at the next start without home.
- **While the household's address is not fixed yet,** in the first set-up of
  the server, the page says "Finish setting up Heem" and leads to the admin
  panel. No browser is set up before that. A page in view asks again every 5
  seconds, and goes on by itself once that set-up is finished. See
  [pairing](../server/pairing.md#the-web-app).
- **A page that is not set up shows only the set-up** (decision 2583). There
  is no way in for a visitor without it. A guest talks to a household
  device, which can be a web app that is set up.
- **The set-up ends only when the browser really saved it.** When that fails,
  the page says "Heem could not save this", that the storage is full or
  blocked and that a private window can block it. It gives a short list of
  what to do, and "Try again" (decision 2662).
- **A reset and a sign-out end only when the browser really cleared the copy.**
  When that fails, the page says "This browser did not clear it. Close other
  tabs with Heem, then try again."
- **A reset that is not finished is finished first.** The browser keeps a note
  of it until everything is cleared. A page that finds the note clears the
  browser before it opens the copy, also in another tab. When that fails too,
  Heem does not start: the page says "This device could not be cleared", as in
  [settings](../server/settings.md#reset), with "Try again".
- **A saved copy that is damaged is cleared only when the person says so.**
  The page says "Heem cannot open what this browser saved", with "Try again"
  and "Reset this app" (decision 2663).

## The pages of a personal web app

They are those of the [phone app](mobile.md#the-main-screens), on the same
bar and in the same "All" menu. Four points differ or are chosen for a
browser:

- **The browser's Back button goes to the page that was open before,** as on
  every website (decision 2666). The phone app goes out step by step instead.
  An open sheet closes first, and the page stays (decision 2670). What is not
  saved is asked about before the page changes. On the way out of Heem only
  the browser can ask, so it does so in its own words.
- **It opens on the page chosen under "Opens on"** in its settings (decision
  2667). An address of a page, or loading the page anew, opens that page.
- **Clipboard is not in the menu** until its page is built (decision 2668).
- **On a wide window the settings have two panels,** as on the computer: the
  groups at the left and the chosen group beside it (decision 2669). A narrow
  window has the phone's list first.

A link to the admin panel opens nothing while home cannot be reached. The
page says so at once.

## While home cannot be reached

The web app keeps working, like the app (decision 2546). It keeps a saved
copy in the browser, writes there first, and sends what waits when home is
back. See [data and sync](../server/data-and-sync.md). The assistant and
voice need home, as on every client.

- **The page itself is kept in the browser too,** by a service worker with
  a cache, so that it opens without home. That needs a trusted certificate
  and one earlier visit while home could be reached. The page says that it
  works without home only once the whole page and the first copy are stored.
  Then a bar says once "Heem now opens without home too.", with "OK", and the
  settings keep a line "Opens without home" under the version (decision 2786).
- **A save that fails is told.** When the browser blocks the storage or it
  is full, the page says so and does not show the change as waiting.
- **The page is replaced as a whole.** The parts of one version are kept
  and used together. When the server has a newer version, the page offers to
  load it, and changes that wait are kept. When the server is the older one,
  after a step back, the page says so, goes on with its copy and holds its
  changes until home is ready again. The page asks which version the server
  has before it syncs, with a plain request that needs no sign-in and never
  comes from the saved page.
  See [versions](../server/protocol.md#versions).
- **A newer page is offered in a bar,** "Heem 0.0.2 is ready" with "Load", on a
  personal and on a household page (decision 2787). A household page shows it on
  the idle screen too, until somebody touches it. When every tab with Heem was
  closed, the newer page opens without a question (decision 2789). It is not
  offered during a call or while a voice is recorded, since loading would end
  that: it comes after. The same holds for one that starts while the newer page
  still comes in. The page itself asks first about typed words that are not saved,
  on a household page too, since Safari on an iPhone or iPad asks nothing. It asks
  as it does before every other way out, and nothing changes before the answer.
  Words in Chat cannot be saved, so there it asks "Load without sending?", says
  "What you typed in Chat is not sent yet.", and has the buttons Load and Stay
  (decision 2790). Whoever stays keeps the bar. "Try again" asks the same when
  home needs another page. A household page does not go idle while it asks.
- **While home is the older one a bar says so** (decision 2788): "Home runs an
  older version. Your changes wait here until home is updated.", with "Try
  again", which tries at once. It follows the last attempt: when home is really
  away, the usual words come back. A household page offers no reset meanwhile,
  since home is in reach and no admin can confirm there.
- **When home stays on the older version,** a personal browser is reset and then
  loads the older page from home. For a household page somebody removes the data
  of this website in the settings of the browser, as nobody can confirm a reset
  there. (A reading, to confirm.)
- **There is one bar at a time.** Home that is away or older goes first, then a
  call and what belongs to it, also one that was lost, then a newer page. After
  that comes what else is there now (the wake word, a ring, the screen), and last
  that Heem opens without home. A household page is never closed, so a bar that
  stays, such as that of a missing microphone, may not hide the newer page.
- **A timer rings only while the page is open.** A closed page cannot ring.
  A page in the background may be paused by the browser, and sound may need
  one touch on the page first. Then the ring goes to another device after
  10 seconds (decision 2591), see [timers](../server/timers.md). The person's
  closed web apps get one notification when it is due, and Heem says so when
  the timer or alarm is set (decisions 2631 and 2635).
- **A browser may delete the copy.** Safari may do so after 7 days on which
  the browser was used but nobody touched this site. A web app that is
  opened from the Home Screen keeps its own copy, for which this does not
  hold. A change that was not sent yet is lost with the copy, and the page
  is set up again.

## Voice and chat

- **The page streams audio to the server,** and the server detects the wake
  word. See [wake word](../voice/wake-word.md).
- **It listens only while the page is visible.** Browsers differ in what a
  hidden page may do, so the web app does not listen there. A page that
  becomes hidden lets go of the microphone. A call stays open, as if muted,
  for as long as the browser keeps the connection. Phone browsers often end
  it: then the call ends too. The page listens again when it is visible.
- **A call that ended with its connection is told** (decision 2732): a bar
  "The call ended because the connection was lost.", with the button "Call
  again" once home is back. It goes away with the next call.
- **A personal page has a page Listening** in the Voice group of its settings,
  with two switches, both off at first (decision 2726). "While Heem is open and
  in view" hears the wake word. "Listen on without the wake word" lets the
  assistant listen on after an answer, and needs the person's recorded voice.
  The first is kept in this browser only and goes with the sign-in. The second
  is the setting `conversation_mode` of the device.
- **Some browsers want a touch before the page may listen,** after it was
  loaded, and also when it is seen again or home is back. The page starts by
  itself only where the browser says that it asks the person nothing and plays
  sound. Until then a bar says "Heem does not hear the wake word yet.", with
  the button "Start listening" (decision 2727). Any other touch on the page
  starts it too.
- **A voice is recorded in the page as in the app,** in the set-up and under
  "Your voice". What the page says without a microphone is in
  [voice enrolment screens](../../visual/voice-enrolment.md#recording).
- **A page that goes out of view pauses the recording** (decision 2730). What
  was recorded stays until the page is closed, and Continue goes on.
- **Without the certificate the set-up still shows the step for the voice**
  (decision 2731). It says what is missing, with "Show how" and "Not now".
- **It lets go of the microphone at the end of a call** (decision 2686), so
  that the browser's sign for it goes away. An iPhone and an iPad keep it
  while the page is visible, since iOS asks again each time it is opened.
  Outside a call nothing is sent, unless the page listens for the wake word.
- **The assistant finishes its answer when the page is hidden** (decision
  2687), where the browser allows that.
- **A personal page takes every voice as its owner's** (decision 2587), as
  every personal device that is unlocked. A page cannot listen on a locked
  device. A household page matches voices, as the household tablet does.
- **A household page hears the wake word from the set-up on** (decision 2749),
  while it is in view. A switch in its settings turns that off and on again.
  Anyone at the device may do so, and it is kept in this browser only.
- **What is wrong with listening is told on the idle screen too** (decision
  2746): in a bar across the top, where "Home cannot be reached" shows, with the
  words and the button of a personal page. Nothing is told while the switch is
  off.
- **A failure never opens the microphone.** When the browser cannot read the
  switch for the wake word, nobody is heard: the bar says so, on a personal page
  too, and the page reads it again by itself. What somebody chose last always
  holds on the page, and is saved until the browser has kept it. The settings say
  so above the switch meanwhile. "Off" is noted outside the saved copy in the
  touch itself, so it also holds after a reload and in another tab.
- **A household page asks the browser to keep the screen on** while it is
  visible. Where the browser refuses, a bar on the idle screen says "This screen
  may turn off by itself. Set its screen timeout to never in the settings of
  this device." After "OK" it stays away in this browser (decision 2747).
- **A household page can be full screen** (decision 2748): a switch "Full
  screen" in its settings, off at first and kept in this browser. While it is
  on, the first touch after the page was loaded does it, since a browser allows
  it only then. A browser that cannot do it does not show the switch.
- **Voice starts with a touch.** With that touch the page asks for the
  microphone and gets leave to play sound. A household page asks for it
  again after a restart when the browser wants that.
- **Without a microphone or sound, chat stays.** A bar says what is wrong and
  what to do, with one button (decision 2688). There is one for a refused
  microphone, no microphone, a microphone another app took, no trusted
  certificate, and no sound. The call stays open meanwhile: the person can
  type in it, and the button goes on with the same call.
- **While the browser plays nothing, speech counts as heard,** so that the
  conversation goes on in words.
- **The sound uses the same frames and playback reports as the other
  clients.** See
  [the protocol](../server/protocol.md#playback-position-and-stopping-speech).
- By default the household form is spoken to.
- **A button opens the conversation as text.** It shows what has been said
  so far. The person's final text is added when their turn has ended.
- **A person can also chat by typing,** to keep things quiet. The
  assistant then answers in text and does not speak.

## Notifications

A personal page shows notifications while it is open and while it is closed,
in every browser that can (decision 2630).

- **They come to every personal web app that is open** (decision 2586), next
  to the person's phone, unless a rule of the person says otherwise, and to
  a closed one where notifications are switched on. See
  [notifications and routing](../server/notifications-and-routing.md).
- **To a closed page they go through the maker of the browser:** Apple,
  Google, Mozilla or Microsoft. The text is encrypted for that one browser,
  so the maker cannot read it. It does see that this browser gets a
  notification, when, and about how long it is. The page says so where
  notifications are switched on.
- **The home server needs the internet for that,** and so does the device.
  It then works away from home too, without Tailscale. A touch opens the web
  app that got it, at the address it was set up at. Away from home that one
  may not reach home: it then opens from its saved copy and shows the text of
  the notification, and says that home cannot be reached. When iOS does not
  say what was touched, the newest is on top.
- **Inside the page they are the same as in the app:** the same list, cards
  and actions.
- **The browser's own notifications are used too** (decision 2582), when the
  person allows them. They show while the page is open but not in view, and
  while it is closed. An open page makes them itself, through its service
  worker since most phone browsers want that. Nothing goes through another
  company then, unless the browser paused the page. Where a browser cannot
  show them,
  the list in the page still has them. A browser that paused the page may
  show one late.
- **They say the title and the text,** as the app does (decision 2585). The
  computer or phone may hide them on its lock screen. A household page does
  not use them: it is made to be in view, and shows its cards in the page
  by the rules of a household device.
- **They are switched on with a button,** since a browser asks for leave only
  after a touch. A card in the Overview, "Get notifications here", says what it
  does and has "Not now" and "Turn on" (decision 2706). After "Not now" it
  stays away.
- **A switch in Settings turns them off, or on later:** "Notifications in this
  browser", under Notifications (decision 2707). It counts for this browser
  only and is kept in it.
- **When the browser blocks them, the page says how to allow them** (decision
  2708): a bar in the Overview right after the refusal, until "OK", and in
  Settings, where the switch is then off, for as long as it lasts.
- **A touch on one opens the same as a touch on its row** (decision 2709): an
  email opens that email, a list that list, a report its review in the admin
  panel. Everything else opens the Overview. While a call runs or words wait in
  Chat, a report opens the Overview only, where the person touches the row: the
  browser would put the admin panel in the place of Heem, and both would be
  lost. (A reading, to confirm.)
- **They belong to the person who is signed in.** One is taken away when it
  is settled, and all of them at a reset, a sign-out or when home removed
  the device. A closed page cannot take one away: it does so when it opens.
  A reset, also without home, and a sign-out end push in the browser itself,
  so nothing of the last person shows there. See
  [settings](../server/settings.md#reset).
- **A notification counts as received once it is stored** in the saved copy.
  One that was shown while the page was closed is stored when it opens. When
  the page opens again, it catches up without telling the same thing twice.
- **What went to the phone while the page was closed is in the list when it
  opens,** marked new and without an alert (decision 2710).

## A ringing alarm or timer

An open page rings from its own copy, with or without home. The rules are in
[timers](../server/timers.md).

- **On a personal page it covers the whole screen** (decision 2766), as over
  the lock screen of a phone: the time in a ring, the name below it, and
  Snooze and Stop at the bottom. It is dark, also on a light page.
- **On a household page it is a card at the top** with Snooze and Stop, over
  every screen, next to the bar with Stop on the idle screen (decision 2767).
- **While the browser makes no sound it says "Touch the screen to hear it"**
  (decision 2768). Any touch but one on Stop or Snooze lets it ring.
- **When no other device could ring either, a card says "Missed at 07:00"**
  with Stop (decision 2768). It stays until somebody stops it, or until the
  page can make a sound: then it rings once.
- **A bar tells beforehand that a touch is needed** (decision 2769): "Heem can
  ring here after one touch.", with the button "Turn on sound". It shows only
  while an alarm or a timer is set to ring on this page. Any touch on the page
  takes it away.
- **A page that is open but not in view rings too,** where the browser lets it,
  and shows the browser's own notification (decision 2771), on a personal page
  where notifications are on.
- **Only the tab that has the web app rings.**
- **It sounds for 5 minutes at most,** as on the desktop. What shows stays until
  somebody stops it.
- **After a sleep the page first hears from home what happened.** An alarm that
  was due meanwhile may have rung on another device. It is held back until the
  copy has caught up. Without a connection it waits 15 seconds, and never longer
  than a minute.
- **A household page also rings for another device that was silent.** Home sends
  it that ring, and it shows and sounds in the same way.

## iPhone and iPad

The web app is what an iPhone and an iPad use, from iOS 26 (decisions 2629
and 2634). An older version may open the page, but it is not tested. The
work is in [the plan](../../../web-app-iphone-plan.md), and what iOS allows
in [the research](../../../reference/ios.md#the-web-app-on-an-iphone).

- **It belongs on the Home Screen.** Only there does iOS allow notifications
  while it is closed, and the saved copy is not cleared after 7 days. The
  page shows how, before the set-up, since Safari and the icon each keep a
  set-up of their own.
- **Every page under `/app/` opens without the bars of the browser.** The web
  app manifest asks for it with its `scope`. Without a manifest, an iPhone
  showed its bars on every page but the first. An address outside the scope,
  such as the admin panel, is expected to get them. The manifest is still to
  be tried on an iPhone.
- **Talking takes one touch after opening it.** iOS asks for the microphone
  again at each start (reported). A widget is not possible for a web app.
- **An iPad in a room is a household web app.** Guided Access, which a person
  starts by hand, can hold it in Heem.

## How it is built

- **It is a web page in TypeScript,** drawn with the same component library
  and the same shared screens as the app. See [the clients](README.md).
- **The page never zooms** (decision 2825): not with two fingers, not with a
  double tap, and not by itself when a field is touched, which iOS does for
  text under 16 pixels. It fits itself to the width of the screen instead.
  The size of the text stays as designed. The installed app shares the styles
  that stop two fingers. Safari on a Mac does not zoom with two fingers on
  the trackpad either. The zoom of a desktop browser by its menu or keys is
  not touched, and a person may still force zooming in the settings of their
  browser. Safari is still to be tried on an iPhone.
- **It runs the same Rust core as the admin panel,** compiled for the
  browser, with a store that lasts. See
  [the Rust core in a browser](../../../reference/core-in-the-browser.md).
- **The character is drawn as in every client,** with three.js and
  `@pixiv/three-vrm` on a canvas, through WebGL 2, with the pose from the
  Rust core. See [the figure framework](../figure/README.md). Where the
  browser cannot draw it, a still picture takes its place, and the buttons,
  the captions and the chat keep working. The browser keeps the figure's
  package with the saved copy. The page tells home that it shows a live
  character only where the browser has WebGL 2.
- **It comes with the server.** The server's package holds the page in the
  folder `web-app`, next to the program and the admin panel. An update
  brings the page of the new version, and a step back the page of the old
  one. The server lets a browser store only files whose name changes with
  their content.
- **The service worker keeps one build as a whole.** It holds the list of the
  build's files, each with a hash, and stores all of them or none, about
  12 MB. Only files on that list are kept, so nothing of a person is.
- **A newer build is stored next to the one in use.** It takes over when the
  page asks for it, or once no tab has the web app open. Each open tab then
  loads anew. A build of an older version never takes over from a newer one
  that is in use. One that only waited gives way to it.
- **A kept page that is damaged comes from home again.** When home has another
  build by then, the kept page is dropped. It is also dropped when it cannot
  start, or when a newer one cannot be stored, but only once home answered.
- **At an older home a browser that is not set up goes back by itself,** once
  for each tab: it drops the kept page and its empty copy, and loads home's
  page. After that "Try again" does it, once home has just answered that it is
  older: while home is away the kept page stays. A browser without Web Locks goes
  back only at that press, since another tab may have set it up. When the copy
  cannot be cleared the kept page goes all the same, so that home's page can offer
  its own way out. A reset that is not finished goes first. A browser that is set
  up, or waits for an admin, keeps everything.
- **Nothing is kept before the server's first set-up is finished,** since the
  server then sends the page on to the household's address.
- **Each page has an address of its own under `/app`,** such as
  `/app/timeline`. The server answers each of them with the one page of the
  web app, which finds its own way. A file that is not there is not found.
  Loading a page anew opens that page again. After a sign-out, a reset, a
  removal by home, or when another person takes over the browser, the web app
  begins again at `/app/`: the address keeps nothing of the last person.
- **A household page opens the screens of the household tablet,** with its idle
  screen first, also when home cannot be reached. A personal page opens the
  app's own screens. Both are in the same frame.
- **What needs the installed app is left out:** kiosk mode, being a target
  in the share sheet of other apps, listening with the screen off, and
  alarms while the app is closed. A setting the browser cannot carry out,
  such as the brightness of the screen, is not shown.

## Sharing to the assistant on an iPhone

Not built, and not tried yet. It belongs to the thread about sharing, see
[the phone app](mobile.md#personal-use). When it turns out not to work, it is
left out on an iPhone.

| Way | Works on an iPhone? |
|---|---|
| The web app itself in the share menu | No. Safari does not support it ([overview](https://openpwa.net/reference/manifest/share-target/)) |
| An address that opens the installed web app with what was shared | No supported way was found. A link opens in the browser |
| **A shortcut in Apple's Shortcuts app** | **Likely.** A shortcut can [show in the share menu](https://support.apple.com/guide/shortcuts/launch-a-shortcut-from-another-app-apd163eb9f95/ios), and can [send what it got to a server](https://support.apple.com/guide/shortcuts/request-your-first-api-apd58d46713f/ios) |

With the shortcut, a person would add it once, share a page to it, type a
message, and the server would pass both to the assistant. To find out:

- how the shortcut proves who the person is, with a secret that can only
  share and can be withdrawn;
- whether it accepts the household's own certificate;
- whether the answer can come back as a notification.

## Verified and assumed

Assumed, needing a build to confirm:

- Detecting the wake word on the server scales to several pages on a
  low-power box. A server held to 2 ARM cores and 4 GB heard 8 pages with
  room to spare, but on faster cores than those of a small board. See
  [listening pages](../../../reference/listening-pages.md).
- The figure runs well enough through WebGL 2 in the browser of a tablet
  of about four years old. It is measured on a real one in slice 14
  (decision 2750). In a browser slowed down six times the page worked less
  than 5 ms on a frame, a rough number.
- A service worker and push work on an iPhone with the household's own
  certificate, once it is trusted there.

## Open questions

- Home stays on the older version. How does a browser with the newer page work
  with it again?
  Reading: a personal one is reset, and then loads the older page from home. For
  a household page the data of this website is removed in the settings of the
  browser. Changes that waited are lost both times.
- A ring covers the whole screen of a personal page, and a card says that one
  was missed. What shows on a personal page while the browser makes no sound
  yet?
  Reading: the whole screen, with "Touch the screen to hear it". Once it is
  missed the card takes its place, so the page can be used again.
- A web app wakes up from a sleep, and an alarm was due meanwhile. Does it ring
  at once?
  Reading: no. It may have rung on another device, so the page first asks home.
  Without a connection it waits 15 seconds, and never longer than a minute.
- A person set up the web app at the household's address and at the Tailscale
  address on one phone. Which one notifies?
  Reading: each one where it was switched on. The page advises to switch it
  on in one of them.
- A notification was settled on another device while the web app is closed.
  Does it go away?
  Reading: only when the page opens, since a browser does not let a closed
  page do something unseen.
- A person touches the browser's notification of a report while a call runs, or
  while words wait in Chat. Does its review open?
  Reading: no, only the Overview. The browser would put the admin panel in the
  place of Heem, and the call or the words would be lost.
