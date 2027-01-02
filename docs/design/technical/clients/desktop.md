# Desktop client

The application on a person's computer. Part of
[the clients design](README.md).

Status: draft.

## What it is

One launcher application in the style of Raycast, opened by a global
hotkey, with views inside it. It is a personal device: it belongs to one
person and is an extension of the rest of the household's system. It has
our own look, not that of the desktop it runs on. See
[the visual design of the desktop](../../visual/desktop.md).

A desktop may also be set up as a household device, which has none of what
this file says of the launcher. See
[household device](household-tablet.md#what-it-is).

## Accounts

A computer can hold more than one account. A person switches between them
with a passcode, which is also asked for when the client starts and when
the computer is unlocked. A person may choose to keep their account
unlocked, so that the passcode is not asked at each unlock; this is off
by default. The accounts can belong to different people in the
household, or to one person on different servers, such as a home server
and a work server. See
[identity and sharing](../server/identity-and-sharing.md).

The switch shows the people as their photos, each in a ring in the
person's accent, and then asks for the passcode. The accounts are those
signed in on that computer, taken from the people of the server, and the
passcode is kept on the computer as a hash. See
[identity and sharing](../server/identity-and-sharing.md).

**Several accounts come after the first release** (decision 1620). Until
then a computer holds one account, and there is no account switch and
no passcode.

## The launcher

The launcher is a window of its own. It does not fold with the width like
other screens. It has its own sizes.

- **Opening.** It opens on the screen that holds the pointer, centred. It
  is drawn and takes typing at once, and appears with a very short
  animation of about 80 ms that never delays input.
- **Closing.** It closes on a click elsewhere, in every view.
- **Memory.** Opened again within about a minute, it shows the view and
  the state it was closed in, such as the list that was open.
  After a minute it returns to its neutral state. The client keeps this
  in memory only.
- **Layouts.** The content decides the layout. A view with a preview is
  wide, with the list on the left and a preview of the selected row on
  the right. A plain list of actions is narrow. The window changes width
  with a short animation and stays centred. For now only the clipboard has
  a preview. The launcher keeps several kinds of view, so that a later
  feature can use the one that fits it.
- **Size.** A person can drag the edges of the window. The page keeps the
  size of each layout in memory, and asks for it again when that layout
  comes back. On a smaller screen the window is made to fit, and the size
  the person chose is kept for a larger one. A window that can be resized is
  tiled by Sway, which the app cannot change: a person there adds a rule
  such as `for_window [title="Heem launcher"] floating enable` (not tried).
- **Density.** It uses the compact density.
- **Areas.** The launcher draws the shared screens themselves, without their
  bar and frame (`frameless` of `DesktopScreens`), so an area can do in it
  what it does everywhere. An area that was opened stays drawn behind the
  other views until the app stops, so words typed in it are not lost. How a
  person moves through them is in
  [the visual design](../../visual/desktop.md#the-areas-in-the-launcher).
- **Lists** show from the device's synced copy.
- **Chats** are read from the server: see
  [the protocol](../server/protocol.md). A chat in the launcher is a mirror
  of the conversation in the assistant's window, which owns it: only that
  window answers cards. Words typed in the launcher name their chat.
- **Music** does not start by itself in the launcher. One window sounds at a
  time.
- **Running timers.** Enter on one opens the Timers area, where it can be
  paused, changed and cancelled.

### The main window

On a person's computer the launcher has every area. The window `main` is then
only two things: the set-up, and after it the settings.

| When | What opens |
|---|---|
| The app starts, or its icon is clicked | The launcher. Before the set-up is done, also with only its voice step left: `main` |
| The set-up ends | The launcher, and `main` goes away (`launcher_after_set_up`) |
| A card, or another part of the app, asks for an area | The launcher, on that area (`launcher_hand_over`) |
| Settings, in the launcher, the tray or a command of the server | `main`, on the settings |

- **`main` keeps the areas** on a household computer, which has no launcher,
  and where the cards or the assistant have no window of their own, such as
  GNOME on Wayland without the extension. `has_the_areas` in `launcher.rs`
  decides it once, before `main` is made, and tells both pages.
- **The settings window sounds no music and draws no cards.** The assistant's
  window plays the music of a card that arrives.
- **Closing the settings** with changes that are not saved, with a report that
  is not sent, or while a voice is recorded, asks first. A sign-out or a reset
  runs in this page: the window stays while it works, and goes only out of
  sight while it waits for home or for a restart.
- **The messages from the core** begin with the page of `main`. A start without
  that window begins them itself, or the launcher, the cards and the assistant
  would hear nothing.

### Chips

Under the search field is a row of chips: the person's four areas and
"All". A chip opens its area; Overview is the launcher's first page. A list
that is one of the four has a chip with its name. Tab moves to the next chip and Shift with
Tab to the one before. The four areas are set on this device, in the
launcher: with Edit in the sheet that "All" opens. That sheet has every area.

An area can have a shortcut of its own, which opens the launcher already
in that area.

### The list of actions

Before anything is typed, the launcher lists every action. What is running
now, such as a timer, is on top. Under it are all the actions, ordered by
how often this person uses them. The device tracks how often its own
actions are used and orders them by that, with recent use weighing more:
for example, the last month counts more than the two or three months
before. What it tracks is kept on the device, like the shortcuts, since
each computer is used differently. Nothing is sent to the server, and
the use of the launcher is not gathered as statistics anywhere. How much
recent use weighs is settled while building. Suggestions that follow
what the person is doing may come later.

Installed applications are in this list too, with two differences
(decisions 1920 and 1923). On a first start only actions are listed. An
application is listed before anything is typed once it has been started
from the launcher at least once, and one use of an application counts as
three quarters of a use of an action (on a tie the action comes first),
so an application the person opens often shows up in the list. Only a
start that worked counts as a use, and the use history covers 90 days:
an application not started for 90 days leaves the list, as ranking by
popularity implies. This
holds only before anything is typed: a search lists every matching
application, in the order searching already has. An application shows its
own icon, in every row, when it has one that can be found (decision
1921); otherwise it shows the default application icon. An application
whose desktop entry says `Terminal=true` is left out of the first
release, because starting it needs a choice of terminal program
(decision 1922).

Talking to an assistant is an action like any other, chosen from the
list. Its "Talk" row has no key of its own at first. It opens
[the assistant's window](#the-assistants-window) in the size used last. Tab
is not its key, since Tab moves between the chips. Apart from that row, push-to-talk with
a global shortcut is the default way to start talking. No keys are set
for it at first. Where the desktop lets an application register a
global shortcut, a person chooses them in the settings of the client. On
desktops that do not, the settings show the command to bind in the
desktop's own keyboard settings. See [Linux desktops](#linux-desktops)
and
[summoning](../voice/summoning.md#ways-to-start-talking-on-a-desktop).

### Keys

- **Enter** runs the main action of the highlighted row. For a clipboard
  item that is copying it. For a notification it is opening it to read,
  and a person can set it to acknowledge instead.
- **Ctrl and K** opens the panel of more actions for the row. The arrow
  keys move through it and Esc returns to the search field.
- **Every action has a key combination with Ctrl,** shown beside it in the
  panel. The combination also works on the highlighted row without opening
  the panel. The same letter means the same action in every view, and an
  action that a row does not have does nothing.
- **A person can change every combination.**
- **With text selected in the search field,** Ctrl with C copies that
  text. Otherwise it copies the highlighted row.
- **In the settings,** Esc first clears a search and then returns to the
  list.

The defaults are in
[the visual design of the desktop](../../visual/desktop.md). They are
tried out in use.

A notification is answered in the launcher's Notifications view, not on
its card. See [notifications](#notifications).

## Shortcuts and commands

Everything the launcher can do is a named command: open a view, start an
application, a window action, talk to the assistant, paste a clipboard
item. A new feature adds commands, and they can be bound at once.

- **A global shortcut** opens the launcher, an area, or runs a command
  from anywhere. A person can bind any command to one.
- **Ctrl and Space open the launcher at first,** until the person changes
  or removes the key. The app names the key in three places: the settings,
  the tray menu and the last step of the set-up (decision 2340).
- **The group "Shortcuts" of the settings** has the launcher key and the
  key that mutes the microphone (decision 2341). The mute has no key at
  first (decision 2345). The push-to-talk keys stay on the Listening page.
- **One key has one use.** The page refuses a key that Heem uses already
  and says for what. A key that the desktop did not give, because another
  program holds it, is kept and shows in a banner with Try again. The tray
  menu and the set-up name only a key that works.
- **The mute key and a push-to-talk key are never part of each other,**
  such as Ctrl and M with Ctrl, Shift and M: one held chord could unmute
  and then talk. Both pages refuse it and say why.
- **Each command can also be bound in the desktop's own settings:**
  `heem-client --open-launcher` and `heem-client --toggle-mute`. The page
  shows both with a Copy button.
- **The letter on the key counts,** not its place, so a key chosen on a
  French or German keyboard is the key that works.
- **A command key does nothing while a push-to-talk key is held.** A held
  key repeats, and a repeat is matched with the modifiers held at that
  moment: with Ctrl, Shift and Space to talk, letting go of Shift first
  would open the launcher. When the push-to-talk keys go down one by one
  and the launcher came first, the press of the push-to-talk key closes it
  again. A mute is never undone this way. On Wayland a command key is also ignored until 0.7 seconds after
  the push-to-talk key, since a desktop may report it as let go while
  Space still repeats.
- **The launcher key does not open the launcher while another application is
  full screen,** such as a game or a film (decision 2865). On X11 the app
  lets go of the key for that time, so the application gets it, and the
  settings go on showing it as it was. An active window counts when it says
  that it is full screen, or when it covers exactly one monitor and is not
  maximized. The desktop itself and Heem's own windows do not count. The mute
  key, push-to-talk, the tray, the app's icon and `--open-launcher` work as
  always. On Wayland an app cannot see other windows, so there the key still
  opens the launcher; so it does on Windows and macOS for now.
- **The keys are kept in `command_shortcuts`,** a row for each command
  whose key was changed. Signing out keeps them.
- **A shortcut is always two or more keys together,** such as Ctrl, Shift
  and N. A single key cannot be one, since it would be typed into the
  search field.
- **The Ctrl combinations of the actions** work inside the launcher, as
  above, and are separate from the global ones.
- **Shortcuts and combinations are per device.** They are set on that
  device and kept there, not on the server, so each computer has its own.
- **A shortcut can start an action that needs the server.** The action
  then talks to the server and shows that it is waiting.

## Views and features

- **Launcher:** start applications and reach everything else. The index
  of the installed applications is read from their desktop entries on
  Linux and kept in the device store; the package "Launcher:
  applications" builds it (decision 1615).
- **Window control:** control the windows of other applications. The
  actions are bring forward, minimize, maximize and close, picked by
  application name or window title. On X11 the client does them itself
  through EWMH. On Wayland and GNOME they come with the Linux glue
  package. The client announces the `window_control` capability only
  where it can do them, and the assistant is offered the window actions
  only for such a device. When both an application name and a window
  title are given, each is judged separately: a window must match both.
  If exactly one of those windows matches the name or the title exactly,
  it wins (for example, Firefox and "Inbox" pick "Firefox / Inbox - Mail"
  over "Firefox Beta / Inbox - Work"). Otherwise, when several windows
  match exactly, the action applies to the most recent one, the window
  used last, which is read from the window stacking order
  (`_NET_CLIENT_LIST_STACKING`): the highest of the exact matches. A
  desktop that cannot tell the stacking order does not get window
  control. With several matches and no exact one nothing is done, and the
  client tells the assistant the request is ambiguous, with the matching window
  titles. With no match it says so. The client answers every device
  command with a reply message to the server. When it could not carry a
  command out, because the desktop lost its connection to the display or
  the window manager did not apply the action (for example maximize on a
  fixed-size dialog), it replies `failed` at once. It checks the
  resulting window state within about one second. When there is no reply
  at all, the assistant hears "no answer" after 5 seconds. The
  desktop app also announces the `open_settings` capability, and the
  assistant is offered "open the settings" only for a device that has
  it. See
  [Device control](../modules/README.md).
- **Clipboard:** history, search and sync. See
  [clipboard](../server/clipboard.md). Its preview is the only one for
  now. An item that another device sends to the desktop shows a card. See
  [notifications](#notifications).
- **Notifications:** see and act on notifications. The desktop is the
  notification service of the machine: it shows local notifications at
  once and forwards them to the server. On KDE Plasma, Plasma stays the
  service and the app captures nothing for now (decision 1798). See
  [notifications and routing](../server/notifications-and-routing.md).
- **Assistant:** the desktop is a voice device by default. A person can
  summon an assistant by wake word, by a shortcut or a launcher action,
  let it listen always, or type to it. A shortcut mutes the microphone
  for the assistant.
  The wake word is detected on the server, so the desktop streams its
  microphone while listening is on, and only once the server has signed
  the device in (see [voice](../voice/README.md), decision 1468).
  Push-to-talk is the default, and always listening is off until a person
  turns it on, only while the computer is unlocked. The desktop settings
  work builds the stored listening setting, the push-to-talk key and the
  lock check; until then the microphone stays off in the app (decision
  1469). The setting is per device, one row per desktop, not per
  account, as shortcuts are. On Linux the lock check reads the logind
  session property `LockedHint`, polled every 500 ms; when it cannot be
  read, the computer counts as locked.
  Push-to-talk opens the microphone while the key is held and sends the
  server a "push-to-talk pressed / released" voice message, so the server
  listens without the wake word and ends the request at release
  (decision 1621). The message goes through the same queue as the
  microphone frames: pressed before the first frame, released after the
  last one that was ready, and the microphone closes at release. Several
  held keys and the bound command together make one hold: one pressed at
  the first and one released when none is left. A bound command sends it
  too (decision 1984), and the desktop sends pressed again when the
  connection comes back, or the first sign-in finishes, while the key is
  still held (decision 1985). A hold that ends because the computer locks
  or the keys are changed is sent as cancelled and dropped (decision
  1981). A bound command that is on stays on when the keys are changed,
  and starts a new hold. With listening always on, the microphone stays
  open at release and nothing else changes.
  A call started with a button opens the microphone at once, without
  push-to-talk or always listening. It closes when the call ends, however
  it ends: End, the server closing or refusing the call, a lost
  connection, or the page going away. Locking the computer ends the
  call, on the server too, and the page shows it as ended; after unlock
  a person starts a new one (decision 2193).
  When the server [listens on after an
  answer](../voice/summoning.md#how-a-conversation-closes), the microphone
  opens as its `voice.state` says `follow_up`, also when only a key
  started the conversation, and stays open until the state is `idle`, so
  the person can talk over the next answer too. A lock, End and a lost
  connection close it. While the lock state is not
  known the microphone is closed, but the call stays. After the call the
  microphone does what the push-to-talk keys, the bound command and
  always listening ask for. A call is not a hold: it sends no push-to-talk message.
  The listening switch and the push-to-talk keys sit on a page in the
  Voice group of the settings below. The three commands of the setting
  are called by that screen, and there is no other way to switch
  listening on.
  Each person chooses. See [voice](../voice/README.md). A conversation is
  in [the assistant's window](#the-assistants-window), not in the launcher.
- **Settings:** the settings of this device have
  [a window of their own](#the-main-window), opened from the launcher and
  from the tray icon. They are laid out like the
  [admin panel](web-admin.md), with a side bar and a search field. Changes
  are saved with the Save bar. A person's own settings open in the admin
  panel, through a link that is already signed in: "Admin panel", an action
  of the launcher.

### The assistant's window

The assistant has a window of its own in three sizes: the bar, the small
window and the large one. How they look, and what each does, is in
[the visual design](../../visual/desktop.md#the-assistants-window).

- **It is one window with one page.** The page is made hidden when the app
  starts and lives as long as the app. A size is a new size of the same
  window, and closing hides it. So a conversation goes on while the size
  changes, and while the window is closed when the person chose that.
- **This page owns the conversation, and Chat elsewhere only shows it:** in the
  launcher, and in the main window where that has the areas. Their ways to
  start a conversation, such as the microphone in Chat, open this window. A
  card that is pressed in Chat is answered by this page, once, and is off in
  both. New values of a card wait for a finger in either window. When the
  page is gone, the call it had is ended on the server too.
- **A press on a card in Chat is never lost in silence.** It has a number,
  and this page confirms it and takes it once. Without that within 2.5
  seconds the card says "Not sent. Try again." and can be pressed again. This
  page does not take a press that is older than 1.5 seconds, so one that was
  called not sent does not go later.
- **What the two windows tell each other about the conversation names the
  sign-in it came from.** A window with another sign-in drops it, and both
  drop the conversation when the sign-in changes.
- **A conversation is on from the moment that the server or this computer
  listens,** before any words are recognised.
- **Ending really ends the listening:** a held talk key and the toggle let go
  of the microphone and the server is told, and only then does the window
  hide. The server hears that the key was let go before it hears the end.
  Listening always goes on, for the next wake word.
- **Closing works when the page hangs.** The page takes each request of the
  desktop to close. Without that within 1.5 seconds the app itself ends the
  listening and hides the window.
- **A conversation starts only while it is still wanted:** once the window
  shows, and within 15 seconds after the click. Closing the window, or a
  window that cannot show, cancels it.
- **What the page holds is of one person.** When the server no longer knows
  the device, or another person is signed in, the window hides and the
  words, the drafts, the cards and the music of that person are dropped.
- **It does not open while the computer is locked.** One that is open stays,
  behind the lock screen.
- **The page may call only the commands it uses,** as the page of the
  notification cards. It shows words and cards that come from outside. It
  cannot send events to other windows either: one command passes on the few
  messages there are, and the app says who sent them and who hears them.
- **A household computer has no such window.** It keeps the assistant in its
  full screen. The same holds when the window cannot be made.
- **The window keeps its corner at the top right** when its size changes. It
  opens at the top right of the screen with the pointer. On Wayland the
  desktop places it, and may not keep it on top.
- **A window that comes by itself does not take the keyboard,** though a
  person can go to it. This is the bar: after the window was closed in a
  conversation, and as the sign that the assistant hears the person while the
  window is closed. It is not the size used last.
- **The bar as the sign** comes at once for a talk key, which this computer
  knows of itself, and for the wake word as soon as the server says that it
  listens. It stays while the assistant thinks, speaks and waits for a
  follow-up, and goes 0.7 seconds after the listening ends, so it does not
  blink in between. It goes too when the conversation is still open for the
  next wake word, and when another application that records stops the
  listening (decision 2442). A typed question and a spoken notification do not
  show it. When the page loads again the window hides, and the bar does not
  come back for the rest of that answer.
- **Both windows show the same conversation,** and the assistant picked in one
  shows in the other. One window sounds at a time: music that starts in one
  stops in the other. A card plays by itself once, in one window: its music
  in this one, or in the main window while that is open with the areas.
- **The choices are kept on this computer:** `assistant_window_choices` has
  one row for the window as a whole, and `assistant_window_sizes` a row for
  each size, with whether it stays on top and when it was used last. Signing
  out keeps them.
- **It has no title bar.** It is moved by any part that is not a button.
- **Known limits:** the large window opens in its own size again, not in the
  one a person dragged it to. When Chat is open in both windows and a video
  card arrives, each may stop the other, and a person presses play.

### Starting at login

On a person's own computer the app starts at login (decision 2370). On Linux
it writes `app.heem.client.desktop` into the person's `autostart` folder, once
a person is signed in, and the desktop starts it with `--in-tray`.

- **That file is the switch.** The setting in Heem and the one in the
  desktop's own settings are the same one, and nothing about it is kept in
  the device store. Off is written as `Hidden=true`. A file that is deleted is
  written again at the next start of the app, so switching off is the way to
  stop it. The settings read the file again when they open or come back to the
  front, and write it only when the person moves this switch.
- **When the app has another path,** as after an update of the AppImage, the
  file is changed at its next start. A command the person wrote stays.
- **`--in-tray` opens no window** while a person is signed in. Starting the app
  again opens [the launcher](#the-main-window).
- **At login the sound server may still be starting.** The app does not wait
  for it: it finds the speaker and the microphone when they come.
- **A development build writes no file,** and a household computer has none:
  when a person's computer becomes one, the file goes, unless the person
  changed it.

### Notifications

A notification appears outside the launcher, at the top right of the
screen, as a card. Several stack downward in a window of their own, the
newest on top. A card leaves by itself after about 8 seconds. One that
needs an answer stays until it is answered or dismissed. The card does
not take the keyboard, so it must never take focus from what the person
is typing in. Either way the notification is in Notifications
afterwards. As long as the app runs, a card and its sound come also when
the main window is closed.

- **The cards show on one screen:** the one with the pointer when the
  first card comes. They stay there until the last one is gone.
- **Cards show over a full-screen application,** such as a film, with
  their sound. A light window manager, such as openbox, may still put the
  application over them. The app does not force its window on top there:
  that would cover a simple lock program too.
- **While the computer is locked no card shows.** The sound comes at
  once, and the card shows after the unlock, for its full 8 seconds. A
  lock state that cannot be read does not hold a card back.
- **The window of the cards** is a page of the app's bundle, made hidden
  at the start. On X11 the app places it, as a window of the type
  notification. On Wayland it is a layer surface, through the system's
  `libgtk-layer-shell`, which is loaded only there. The page keeps which
  deliveries it showed, so nothing shows or sounds twice. What comes
  before the page is ready is kept for it.
- **A household computer** has no such window: it shows the cards in its
  full screen, and the app ends when that is closed.

A timer or an alarm that rings on this desktop while the window is
hidden, or while another area is open, shows such a card with the alarm
sound, and nothing more. The card stays, and the sound repeats, until
the ring is stopped, snoozed or cancelled on any device. When nobody
stops it, the sound ends after 5 minutes, on every desktop the same, and
the card stays. A click on the card stops the ring. A setting of the
device makes a click open Timers instead (decision 2248). A timer that
still rings when the app starts shows its card again, with the alarm sound
for 5 minutes at most (decision 2278); the sound is not built yet (#829).

**On GNOME with Wayland our GNOME extension places the window** at the top
right, above every other window and on every workspace, and keeps it off
the keyboard (decision 2276). See
[the windows on GNOME](#the-windows-on-gnome).

On GNOME without the extension, and on a Wayland desktop without
`libgtk-layer-shell`, the cards show only in the
main window, and a ringing timer is a system notification whenever the
main window is not in front. A click on it does the same as a click on the
card, and closing it stops the ring. When the desktop closes it by itself,
it shows again.

#### While the screen is shared

Cards hide their text by themselves while the screen is shared or
recorded, where the app can notice it. Where it cannot, a switch hides the
text (decision 2277).

- **The person chooses what a card shows then** (decision 2379):

  | Choice | A card shows |
  |---|---|
  | Who and which app (from the start) | "Signal", without the text. A ringing timer is "Timer", without its label |
  | Only "New notification" | The same words on every card |
  | Nothing until sharing stops | No card. They come after it, each for its full 8 seconds |
  | Everything | Nothing is hidden |

- **The switch "Hide the text of cards"** makes the cards act as if the
  screen is shared. It stands in the settings and in the tray menu
  (decision 2380). It stays as it is after a restart of the app. With the
  choice "Everything" there is nothing to hide, so the switch is off and
  the tray has no line for it. (A reading, to confirm.)
- **The settings say what this computer notices.** Both are in the group
  "Notifications", act at once, and are kept on this computer only
  (`shared_screen_card_choices`). A sign-out keeps them.
- **It is not known which screen or window is shared,** so the cards hide
  on every screen, also when one window is shared.
- **When it is not certain, they hide:** on a desktop that always notices
  it, while PipeWire does not answer. On another desktop they would then
  never show their text, so there only the switch counts.
- **It also holds for a card that stands there already,** for the opened
  list of cards, and for the system notification of a ringing timer, which
  is taken back and comes again with other words. A click on a ringing
  timer still stops it.
- **The first moment of a share cannot be closed from outside the
  desktop.** The app hides at the first sign from PipeWire, before it
  checks what it is, and shows the text again when it was nothing. The
  others can still see the text for the fraction of a second that takes.
  On GNOME the extension hears of the share from GNOME itself and takes
  the cards out of sight for 2 seconds, in which the app hides the text.
  What may be left there is a picture that was already being drawn.
- **An answer of PipeWire gets no older than about 20 seconds.** One that
  does not come within 1 second, or is not whole, is no answer: "not
  shared" then becomes "not certain". "Shared" stands until an answer says
  otherwise, and an answer to a question from before the newest sign does
  not.
- **A webcam that starts looks like a share at first.** A card then hides
  its text, or goes with the choice "Nothing", for the moment the check
  takes.
- **With "Nothing", a timer still rings with its sound.** It is stopped in
  the launcher or on another device. (A reading, to confirm.)
- **Only cards hide.** The launcher and the main window show their
  notifications in full: the person opens those. (A reading, to confirm.)
- **The card "Microphone muted"** has nothing private and stays as it is.

How the app notices it (`linux/shared_screen.rs`): on Wayland an
application gets the picture of a screen as a video stream of PipeWire,
which the desktop makes. The app asks PipeWire's own program `pw-dump`,
which comes with PipeWire. Without that program there is only the switch.

| Desktop | Notices |
|---|---|
| GNOME and KDE on Wayland | Always: there is no other way to get the picture |
| Sway, Hyprland, niri and COSMIC | Mostly: what goes through the portal. A program can also copy the screen directly there, such as `wf-recorder` |
| X11 | Hardly ever: every program can read the screen, and nobody sees it |

The small live pictures in KDE's task bar are such streams too. They do not
count.

The opened list of cards closes with "Show less", or by itself 8 seconds
after the pointer left it (decision 2279). A click outside it never
reaches the app, and the window never has the keyboard, so Esc does not
close it.

When an admin removes this desktop, or somebody signs in anew, every card
goes at once. A removed desktop rings nothing, until the next sign-in.

A clipboard item that another device sends here shows a card that names
that device, such as "Phone sent you an item.", with the notification
sound. A setting of the device turns that sound off.

Notifications is a view of the launcher, opened like any other, and its
rows are used with the keyboard like any list. It shows the delivered
notifications also after a restart. The device keeps them without an
age limit: a notification goes when the server removes it, and all go
when the synced state is emptied. The page with every button, such as
Review and Move to, opens from it. It has three sections:
what needs attention, what is being worked on, and what is settled. The
actions of a row are such as reply, acknowledge, delete and snooze, with
snooze until tomorrow morning on Ctrl L and until a time to choose on
Ctrl Shift L. The model is in
[notifications and routing](../server/notifications-and-routing.md).

### Muting the microphone

A person mutes the microphone with a key, from the tray menu, from the
launcher or with `heem-client --toggle-mute`. It mutes the microphone
only: the assistant can still speak.

- **Muted goes before everything.** The microphone stays closed for always
  listening, a held push-to-talk key, a call and a recording of the
  person's voice.
- **The mute is checked where sound is taken in,** so it holds at once, also
  while the app is busy or is still opening the microphone. "Muted" shows
  only when the microphone is let go and nothing it heard is still on its
  way out. A mute asked for with `--toggle-mute` at the start of the app
  holds before the microphone can open.
- **Only the key and `--toggle-mute` turn the mute around.** A control with a
  word on it does what the word says: "Mute the microphone" in the tray menu
  never unmutes, also when the mute has changed since the menu was drawn.
- **What was said before the mute still counts,** as in a call (decision
  1493). A request with the push-to-talk key that was not finished is
  dropped.
- **The tray icon is a red slashed microphone while muted** (decision
  2342). Muting shows no card. The launcher has "Microphone muted" on top,
  where Enter unmutes, and the Listening page says it in a banner.
- **Holding the push-to-talk key while muted** opens nothing, and a card
  says "Microphone muted" (decision 2343). The card goes away when the mute
  ends. The microphone stays closed when it is unmuted with the key still
  down.
- **In a call it shows as the call's own mute,** and the Mute button of the
  call ends it. A call that starts while muted is muted from the start.
- **The app tells the server of every mute, never the page:** of the
  microphone, and of the call with its own Mute button. One sender keeps them
  in order, so an older unmute cannot undo a newer mute. The server holds the
  mute of the conversation, and the page shows what the server says.
- **While only the conversation is muted, the microphone is closed too:** no
  sound leaves the computer, also not for a held talk key. The page says
  "Muted" once what was recorded has gone out. The microphone opens again
  when the server says that the conversation is unmuted, or when the
  conversation ends. A recording of the person's voice waits for that too.
- **It is not kept.** The app starts unmuted (decision 2344).

### Other applications that record

Always listening, and listening on after an answer, wait while another
application records from the microphone, on a person's own computer. A
household computer does not
check this. Why, and what still works meanwhile, is in
[summoning](../voice/summoning.md#ways-to-start-talking-on-a-desktop).

- **On Linux the client asks the sound server,** twice a second and only
  while always listening is on or a conversation is, over the PulseAudio protocol. PipeWire
  speaks it too (`pipewire-pulse`), and it lists the applications that
  use PipeWire directly as well.
- **These do not count:** Heem's own recording, a recording that is
  paused, one of the sound the computer plays, the volume meters of the
  sound settings, and the inner side of a noise filter. An application
  that records through the filter counts by itself.
- **Known limit:** a `PULSE_SERVER` variable that points to a sound server
  that is gone keeps always listening off.
- **The Listening page names the application:** "Always listening is
  paused: Firefox uses the microphone."
- **(reading)** When the sound server cannot be asked, always listening
  stays off and the page says so, as when the lock state cannot be read.
- **Windows and macOS have no check yet,** as they have no lock check, so
  always listening does not work there. Windows can list the active
  sessions of the capture devices with their process
  (`IAudioSessionManager2`). macOS 14 and later list the processes that
  record (`kAudioHardwarePropertyProcessObjectList` with
  `kAudioProcessPropertyIsRunningInput`).

### A microphone or a speaker that is gone

A person never talks to a computer that hears nothing, or waits for an answer
that nobody can hear, without knowing it.

- **A microphone is missing when no sound came from it for 2 seconds** while it
  should be open. So it is the same for one that is unplugged, one that a
  video call holds, and one that opens and stays silent. The time adds up over
  short presses of the talk key.
- **It never gives up.** It tries again after a quarter of a second, then
  after longer waits, up to every 8 seconds. One that is plugged in is found
  without a press. A chosen microphone that is gone gives way to the
  system's default, and is used again the next time the microphone opens.
- **It shows wherever the listening shows** (decision 2427): "No microphone"
  with a red dot in the assistant's window and its bar, "Listening is off: the
  microphone is not available" in the tray, and "The microphone is not
  available. Trying again…", the words of the phone, on the Listening page and
  under Sound.
- **A household computer says it on its screen at rest too** (decision 2429),
  in one line, and only when a microphone worked there before. That is kept in
  the table `heard_microphones`.
- **A speaker that is gone is found again** in the same way, and at the next
  sound that is due. Meanwhile the window says "No speaker" while the
  assistant speaks (decision 2428), and Sound says it too.
- **(reading) Without a speaker an answer passes in silence** at its normal
  speed, and its text is in the chat. So the conversation goes on, and nothing
  old is heard later.
- **A headset that is pulled out** moves the sound to the loudspeaker, as the
  system does it, and the answer goes on out loud (decision 2426).
- **A timer that rings without a speaker** still shows its card, and is heard
  as soon as there is a speaker.
- **The answers go before the app's own sounds.** Each has a speaker of its
  own, and that of the own sounds opens only while the other works. So on a
  device that takes one stream only (ALSA without a mixer) the answers are
  heard and the own sounds are not.
- **Known limits:** a sound server that offers a stand-in for a missing
  device hides that it is gone. PipeWire has a "Dummy Output", and PulseAudio
  records what the computer plays when there is no microphone. With "Nothing
  until sharing stops", a timer that rings without a speaker has no sign.

### The tray icon

The client puts an icon in the system tray: the solid small form of the
logo, in one colour that follows the tray. It is drawn from the butterfly
figure, in the drawing "A Chibi Front" (decision 1793); the files are
`apps/client/src-tauri/icons/tray.svg` and `tray.png`. While the microphone
is muted it is `tray-muted.svg`. Its menu holds eight things: open the
launcher, open the assistant, mute the microphone, hide the text of cards,
the settings, whether it listens, the state of the connection, and quit. The
launcher and the mute name their key behind them, such as "Open the launcher
(Ctrl Space)".

(reading) The line about the listening says why the wake word does nothing:
"Listening", "Listening is paused by Zoom", or "Listening is off" with the
reason: muted, locked, a lock state that cannot be read, a microphone that is
not available, nobody signed in, home out of reach, or recorders that cannot be
read. It changes when they change.

## Glass over the desktop

The launcher is clear glass over whatever is behind it. How it blurs the
real desktop depends on the desktop. See [glass](../../visual/glass.md).

- **Blur inside the window is drawn by one canvas** that draws our
  backdrop, the figure and the blurred area under each glass panel, on
  the graphics card. CSS `backdrop-filter` is not used for the glass in
  the Linux desktop client: WebKitGTK draws it on the processor, and on a
  transparent window with an NVIDIA card it is unreliable. Glass over page
  content, such as a menu over a list, gets a thicker tint and no blur,
  because a canvas cannot read the page's other content in WebKitGTK. The
  weaker form of the glass is accepted for now: the flat tint where the
  blur fails. It is looked at again after the first builds. The figure
  has no simpler form; the same figure is drawn everywhere.
- **On Linux the real desktop behind the window** is blurred by a small
  crate of our own that asks the desktop for it, following the Tauri app
  Waypoint (Apache-2.0). It takes GTK's own Wayland surface and asks
  through `ext-background-effect-v1`, then through KDE's blur protocol,
  and on X11 under KDE through the KDE window property. Tauri does not
  offer it. The protocol is offered by GNOME 51, KWin 6.7, COSMIC 1.11,
  Hyprland 0.57 and niri 26.04, and not by Sway (verified from
  documentation). Nobody has confirmed a working blur this way, so the
  first build shows it (assumed). Where it works, the launcher is
  see-through and does not show our own backdrop.
- **Where the desktop cannot blur,** such as under Sway and on most of
  X11, the launcher shows our own backdrop. On Pop!_OS 22.04, the owner's
  machine (GNOME 42 on X11), no blur exists, so the launcher shows our own
  backdrop there. A person can switch on see-through without blur.
- **On macOS and Windows 11,** which come after the first release, the
  blur is Tauri's built-in window effects: macOS's standard blurred
  window material, and Acrylic on Windows 11. Acrylic redraws badly while
  a window changes size.
- **The glass stays as designed over any desktop.** Text can be hard to
  read over some windows, and that is accepted for now. Thickening the
  glass by what is behind it comes after the first release, if the client
  can find out how bright the windows are. That is a question in
  [glass](../../visual/glass.md#open-questions).

## Linux desktops

The desktop client does these things itself on X11, which the owner's
Pop!_OS 22.04 uses: the global shortcut, watching the clipboard, its own
notification windows at the top right, window control, and finding the
screen that holds the pointer. On Wayland each is different:

| Thing | On Wayland |
|---|---|
| Global shortcut | The GlobalShortcuts portal, on KDE, GNOME 48 and later, and Hyprland. Elsewhere (COSMIC, Sway, older GNOME) a command that the person binds in the desktop's own settings |
| Watching the clipboard | The data-control protocol, on KDE, Hyprland, Sway and niri; on COSMIC only when switched on |
| The stack of notification cards | Layer-shell, on KDE, Hyprland, Sway, niri and COSMIC. On GNOME our extension |
| Window control | Each desktop's own protocol or scripts |
| The screen that holds the pointer | Asking the desktop which screen has focus |

- **On GNOME with Wayland,** none of clipboard watching, window control or
  placement is open to an app. So we ship our own GNOME Shell extension
  for them, with a good way to install it from the app. A desktop client
  without clipboard history is broken.
- **On Wayland a copy syncs unless the password-manager hint check fails
  or marks it as a password.** The desktop cannot tie the hint and the
  copied text to one clipboard offer there, so a stricter check comes
  with this Linux glue. On X11 the owner of the clipboard is compared
  before and after. The application a copy came from is read from the
  active window on X11; on Wayland it comes with this glue too.
- **The extension supports every GNOME version the client runs on,**
  those before GNOME 45 as well as 45 and later. The two need separate
  builds of the extension, since the format changed in GNOME 45. The
  app unpacks the fitting build into the person's extensions folder,
  enables it, and asks the person to log out once, which Wayland needs.
  The extension and the app talk over D-Bus. On GNOME the app installs
  and enables the extension when it is missing or older than the app's own
  build: at start, or when the set-up ends, and only on a personal desktop.
  An app that starts as a household device disables and removes it. The
  settings show a short notice asking the person to log out once (decision
  1797).
- **Until the extension is there,** GNOME shows the system's own
  notifications. With the extension enabled, the app is the notification
  service on GNOME too: the extension hands the name
  `org.freedesktop.Notifications` to the app. Before GNOME 49, GNOME Shell
  releases the name. From GNOME 49 a separate GNOME helper process owns
  it, which the extension cannot release, so it ends that process, and
  starts it again when the extension is disabled. On GNOME 42 too a
  separate GNOME helper may own the name, so the extension hands over
  whatever owns it. (A reading of decision 727, to confirm.)
- **The extension supports a wide range of GNOME versions, older ones
  included,** because the owner uses an older GNOME. The build for GNOME
  before 45 is tested in a real older shell, not only syntax-checked.
  (A reading, to confirm.)
- **After the desktop carries out Open or Reply on the source of a
  captured notification, it closes the notification there,** so the
  application sees it as handled.
- **On KDE Plasma the app captures nothing for now.** Plasma owns
  `org.freedesktop.Notifications` and does not let another program take
  it, so Plasma stays the notification service (decision 1798).
- **The source application of a copy on Wayland and GNOME** is a
  follow-up step of Linux glue, after its first pull request (decision
  1603). **Window control on Wayland and GNOME** is a later step of
  Device control (decision 1796).
- **The command keys (the launcher and the mute) share one GlobalShortcuts
  portal session, and the push-to-talk keys have another.** All keys in one
  session is later work (#523); until then the command keys bind after
  push-to-talk at the start, and later binds take turns, since on GNOME two
  binds at the same moment lose the first one.
- **The push-to-talk key is registered through the GlobalShortcuts
  portal on Wayland, and through the Tauri global-shortcut plugin on
  X11.** Where the portal is missing, the registration fails and is
  logged, and the person binds the command above in the desktop's own
  settings.
- **The key of a command, picked as a push-to-talk key,** is not
  registered for push-to-talk: the launcher or the mute keeps its key. The listening
  settings page shows the plain "not registered" status it already has,
  with no message of its own.
- **The bound command toggles the microphone.** A bound command runs
  once on press and cannot tell press from release, so it cannot hold the
  microphone open. The first run opens the microphone and the next closes
  it. The command starts the app again, and the new start reaches the
  running app through the Tauri single-instance plugin and quits. The
  command is `heem-client --toggle-microphone`. It latches the microphone
  open like a held push-to-talk key: always listening is not affected,
  and locking the computer closes it again, so it does not reopen at
  unlock.
- **The bound command also sends the push-to-talk message.**
  The first run is pressed and the second run is released, and the answer
  comes after the second run (decision 1984).
- **Where the app cannot set the push-to-talk key itself,** the listening
  page shows the error banner. The Push-to-talk group always shows the
  command `heem-client --toggle-microphone` with a Copy button and the
  line "Add this command as a shortcut in your desktop's keyboard
  settings. Each press turns the microphone on or off.", also where the
  app can set the key itself.
- **A push-to-talk key needs a modifier** (Control, Alt, Shift or Super),
  so typing cannot open the microphone. Only F1 to F24 may be used alone.
- **Several push-to-talk keys may be set,** each a row of its own. On
  Wayland each key is a shortcut of its own in the portal; the keys are
  taken in the app and passed to the portal as the suggested keys, and
  the system's own dialog confirms or changes them. When the system
  changes a key, the page shows the key the system reports; the stored
  row keeps the suggested key as its identity and stores the system's
  key beside it (`push_to_talk_shortcuts.system_key_description`).
- **The app writes its own desktop file.** The GlobalShortcuts portal on
  GNOME only accepts an app that it finds by its desktop file. The `.deb`
  installs one. Without it, as with the AppImage, the app writes
  `~/.local/share/applications/app.heem.client.desktop` at start-up when
  it is missing, with its icon. From an AppImage, that file names the
  AppImage itself.
- **Every window has the app id `app.heem.client`,** the name of that
  file, so that a Wayland desktop finds the icon. On X11 it is their
  `WM_CLASS`. The entry a person sees in the menu is `Heem.desktop`, which
  names the id in `StartupWMClass`.
- **A left-over desktop file of the app is put right.** When the file in
  the person's folder is exactly as the app wrote it and its program is
  gone, the app removes it if the `.deb` installed one, and writes it
  again if not. A file that a person changed stays.

### The windows on GNOME

On GNOME with Wayland the extension keeps windows of the app in their
place, from version 2 on. The app calls its D-Bus method `KeepWindow` with
the title of the window and a rule. The extension touches only windows with
the app id `app.heem.client`.

| In the rule | What it does |
|---|---|
| `distance_to_top_right` | Places the window that far from the top right of the free area, on the screen with the pointer. It stays on that screen, and in the corner when its size changes |
| `above` | Above every other window, a full-screen one too |
| `on_every_workspace` | On every workspace |
| `takes_keyboard` | When false, the window never keeps the keyboard, also after a click |
| `in_window_lists` | When false, GNOME 49 and later leaves it out of the overview and the window switcher |
| `hides_when_sharing_starts` | Out of sight for the first 2 seconds of a share or a recording |

- **One rule for each window,** so another window of the app can use the
  same method without a new version of the extension.
- **A rule holds only for windows of the process that gave it,** so another
  program cannot change where the cards stand. In a sandboxed package, such
  as Flatpak, a call on the bus comes from another process than the window,
  and no rule would hold. The app ships as a `.deb` and an AppImage, which
  have no sandbox.
- **From GNOME 49 the window of the cards never gets the keyboard.** An
  older GNOME gives it to every new window. The extension gives it back in
  the same moment, so no key is lost.
- **GNOME switches extensions off while the computer is locked.** The app
  gives the rule again each time the cards show, and waits up to 4 seconds
  after an unlock.
- **When the extension is switched off while the app runs,** the cards do
  not show until the app starts again, since they would take the keyboard.
  They are in Notifications. A ringing timer is then a system notification.
- **An older extension is brought up to date at the start of the app.**
  GNOME on Wayland loads it at the next sign-in to the computer. Until then
  it is as without the extension, and the top of the settings says: "Log
  out of your computer and in again, once." with the reason.
- **Known limits:** a card does not show over GNOME's overview, and GNOME
  before 49 lists it in the window switcher while it shows.

## Requirements

- **Speed is the key property.** It starts fast, and everything we control
  feels instant. Only AI, background work and outside services may take
  longer. See the speed targets below.
- **Scale.** Long lists, such as hundreds of thousands of items, with
  fast search. The numbers are examples.
- **Setup.** A light first-run setup that infers as much as possible from
  the machine. It uses the same panes as every new device. See
  [pairing](../server/pairing.md).
- **Platforms.** Linux first, on most desktops, on both X11 and Wayland.
  The owner's machine runs Pop!_OS from before the COSMIC desktop. It has
  the oldest WebKitGTK of the distributions checked, 2.50.4, which looks
  frozen. macOS and Windows come after the first release.

## Without the server

The launcher, window control, the local clipboard history and anything
already synced keep working. The assistant, voice and anything that
involves another device wait for the server, and show that they are
waiting.

## Where its data lives

| Data | Lives |
|---|---|
| Launcher index, keyboard shortcuts, window control | On the desktop |
| Clipboard | Captured locally, stored on the server, indexed locally |
| Notifications, settings | On the server, cached locally |

With the server down, it keeps working from its cache. Lists and timers
work in full and sync later, see
[A2UI](../a2ui.md). A changed setting waits and is sent later, see
[data and sync](../server/data-and-sync.md). Other server data is
read-only.

The app bundles no figures: each is fetched once from the server and kept
(decision 1413).

## The UI

The UI is TypeScript, drawn with the shared component library, in a
Tauri 2 window. The Rust core runs natively inside the Tauri project,
which is also the phone and tablet app. See [the clients](README.md).
On Linux Tauri draws with the system's web engine, WebKitGTK. Electron
is a possible fallback on the Linux desktop; it can still run the Rust
core.

The figure is drawn with three.js and `@pixiv/three-vrm`, as in every
client. See [the figure framework](../figure/README.md).

### The set-up and chat window

- **The window is 960×640 with the normal window frame,** for now. It
  holds the set-up and the chat. A person can resize it; this is built
  before the first release. The launcher's sizes are set when the
  Launcher package builds it.
- **With several assistants assigned, the desktop supports them the way
  the phone does,** not only one: the name in the top bar opens a menu of
  them. See [the talking screens](../../visual/talking-screens.md).
  `useShownAssistant` decides which one the desktop, the phone, the
  tablet and the launcher show.
- **Which assistant the app starts with is a setting of the device,**
  "Assistant at start" in the Look group: the last one picked, which is
  the default, or one chosen assistant. A change holds from the next
  start.
- **Which assistant the push-to-talk key talks to is a setting too,**
  "Talks to" on the Listening page: the last one picked, which is the
  default, or one chosen assistant. A conversation that is open keeps its
  own assistant. See
  [summoning](../voice/summoning.md#push-to-talk-with-the-message).
- **Both rows show only on a device with several assistants.** The last
  one picked is the one a person last chose in the menu, not the one the
  app started with.
- **An assistant that is taken off the device** gives way to the oldest
  one that is left.
- **The set-up has no microphone toggle.** A desktop's microphone can
  disappear, so when a person starts talking to the assistant, the device
  checks whether it has a microphone and shows a warning or an error when
  it has none.
- **The search for servers keeps running while the server step is
  open.** Servers appear in the list as they are found and disappear
  when they go away. While no server is found yet, the step shows
  "Looking for servers" with a loader, and the "Type the address" link is
  there from the start. When the chosen server goes away, the choice is
  cleared and Continue turns off until a server is chosen again or an
  address is typed; a typed address is kept. A server whose record has a
  readable `v` and whose protocol major differs is listed dimmed, not
  choosable, with the note "Needs an update". A record with no `v`, or a `v` that is not a
  number, is listed as normal; `session.hello` checks the version.
  Continue on the last pane is on at once, and the room suggestions fill
  in when the server's answer arrives. Registering before the list has
  arrived waits for it at most 10 seconds, asking once more; without a
  list the pane shows "Could not get the household's rooms. Try again."
  and nothing is registered. See
  [pairing](../server/pairing.md#the-five-steps-of-setting-up-a-device).

### The shared screens

- **The page reads the data the device holds through messages between
  the page and the core.** Settings, timers and reminders, and people
  and photos are asked for with messages in a protocol file of their
  own, and the core answers from the device store. It works offline. A
  small contract pull request comes first. See
  [settings](../server/settings.md#saving-a-change).
- **The shared Overview replaces the Notifications view of the app, and
  the shared Chat replaces the client's own chat screen.** The
  notification cards stay. `NotificationsView` and `chat/ChatScreen` are
  removed.
- **Until the setting "Desktop listening" is built, a call runs with the
  microphone off** (decision 1469). In the proof, the reply and the
  figure's movement come from a turn typed in the folded chat.
- **The bar shows the four default areas (Overview, the assistant,
  Timeline and Chat) and All,** taken from `defaultBarKeys`. The pinned
  areas setting is read later.
- **The page gets the assistant's figure package from the core.** It
  asks with `device_copy.figure_package_read { assistant_id }`, answered
  with `device_copy.figure_package { assistant_id, figure?,
  package_base64? }` (none when no package is kept), so it works offline
  and the same on the phone. `figure` names the figure, its version, the
  hash of its package and the choices made for its options. When only a
  choice changes, the page is told too and draws the figure again.
- **The device takes a person's name and accent from the server's
  account.** The server asks with `people.household_read`, open to any
  signed-in device, and answers with `people.household { people: [{
  person, name?, accent?, has_photo }] }`: every household member not
  removed. The core's `device_copy.people_read` answers from it, kept in
  memory; before an answer it knows only its own person. A person
  without a photo shows the initial of their name in the ring. See
  [identity and sharing](../server/identity-and-sharing.md).
- **The real app is proven by scripted runs on sealed test desktops,**
  `scripts/linux-glue`, started by hand, with the outcome in the pull
  request. CI keeps only the release-fakes check and the unit tests.

### Connecting to a server

- **The UI sends the address to the core** as `session.connect { address,
  server_key_fingerprint? }`. The core handles this message itself and
  never sends it to the server.
- **Trust is on first use.** When a person types an address and there is
  no key fingerprint yet, the key seen at the first connection is pinned.
  It is kept once the server has welcomed the device. An address that is
  kept already, of the set-up or told by the server, keeps its key,
  however the person writes it: with or without the default port, in
  capitals or with a last dot.
- **The core sends `session.hello`,** with the stored credential. The UI
  does not.
- **The desktop keeps the server address and the pinned key** in a
  private file `server.json` (mode 0600) in the app's data folder. The
  credential is not in that file: it lives only in the device store's
  sign-in table. The operating system's secure storage comes later.
- **The core tells the host the pinned key at connect time,** and the host
  sets the pin on the network.
- **The address in `server.json` is the one of the set-up.** It stands for
  the server. The connection goes to whichever of the server's addresses
  works; they are in the table `server_addresses`. See
  [networking](../server/networking.md#finding-home-at-home-and-away).
- **When none of them answers,** the desktop searches the home network for
  the server's key for 3 seconds, at most once a minute. That finds a
  server that got another home address while the desktop was off. A phone
  has the server's `.local` name for that.
- **A failed connect says what was wrong:** `session.connect_failed` has a
  `failure`, which is `address_invalid`, `unreachable`, `not_heem` or
  `other_server`. It has none when a connection that was made is lost.

## Verified and assumed

Verified on 28 and 29 November 2026, from documentation, source code and
issue trackers:

- The Wayland protocol `ext-background-effect-v1` is supported by KDE,
  GNOME, Hyprland, COSMIC and niri, and not by Sway.
- WebKitGTK blurs on the processor (WebKit bug 240865). On a transparent
  window with an NVIDIA card it is unreliable, and the workaround for the
  blank window switches the blur off (WebKit bug 303811).
- Tauri's own global-shortcut plugin is X11 only. The portal works on
  GNOME 48, KDE and Hyprland.
- WebGL 2 can fall back to software drawing with no error, and the page
  cannot read which card it has.
- One Tauri app, Waypoint, blurs the desktop behind its window from Rust
  (pull request 181, October 2026). It is not confirmed as tested on KDE.
- An empty Tauri app on Linux starts in 0.7 s and uses about 250 MB at its
  peak, by Tauri's own benchmark.

Verified on 2 December 2026, on the owner's machine (Pop!_OS 22.04,
GNOME 42 on X11), from his screenshot of release candidate v0.0.1-rc.2:

- A see-through (transparent) Tauri window works there: the desktop shows
  around the launcher.
- CSS `backdrop-filter` blurs the figure's WebGL canvas there.
- That page ran at 60 frames per second (95th percentile frame time
  17 ms), and the trial app of that time read 624 ms from the start of the
  program to just after its first frame.

Verified on 2 December 2026, on the same machine, with release candidate
v0.0.1-rc.3:

- With the see-through background on, the applications behind the trial
  app of that time stayed sharp in both ways of drawing, CSS
  `backdrop-filter` and one canvas. Only what the window itself draws was
  blurred.
- The owner found that the canvas glass looks better than the CSS glass
  on our own elements.

Assumed, needing a build to confirm:

- The speed of the canvas glass on a real graphics card is not measured.
  Which graphics card the owner's machine has is not known; WebKit hides
  its name.
- The launcher appears within 100 ms and its results update within 50 ms
  over a long list, such as 100,000 items.
- The blur is fast enough within the 100 ms of the launcher.
- X11 can blur behind a window only under KDE.
- The crate that asks the desktop for the blur works. Nobody has confirmed
  it.

Verified from documentation on 30 November 2026:

- GNOME 45 moved extensions to ES modules, and one extension cannot
  serve both sides of that change. An extension loads in the next
  session. See
  <https://gjs.guide/extensions/upgrading/gnome-shell-45.html>,
  <https://blogs.gnome.org/shell-dev/2023/09/02/extensions-in-gnome-45/>.
- The Kando project ships an extension with its app this way. See
  <https://github.com/kando-menu/gnome-shell-integration>.

## Speed targets

These are targets to tune against, measured with a simple benchmark. They
are not gates.

| Moment | Target |
|---|---|
| The launcher appears after its shortcut | 100 ms |
| Results update after a key press, over a long list, such as 100,000 items | 50 ms |
| Cold start of the client | 1 second |

The list's size, 100,000 items, is an example and not a requirement. It
may be lowered.

## Open questions

- What becomes of an answer while there is no speaker?
  Reading: it passes in silence at its normal speed, and its text is in the
  chat. Nothing that was missed is said again.
- Does a person's own computer say that its microphone is missing when it
  never had one?
  Reading: only when the person asks for one: with always listening on, at a
  push-to-talk key or in a call.
- What does the switch that hides the text of cards do when the choice is
  "Everything", and after a restart?
  Reading: with "Everything" it does nothing, so it is off and not in the
  tray. After a restart it is as the person left it.
- With "Nothing until sharing stops", does a ringing timer show?
  Reading: no, only its sound. It is stopped in the launcher or on another
  device.
- Do the notifications in the launcher and the main window hide their text
  too while the screen is shared?
  Reading: no, only the cards, which come by themselves.
- Can a person record their voice while the microphone is muted?
  Reading: no, and the page says why, with a button to unmute.
- Can a household computer be muted with the shortcut?
  Reading: no, it has no tray icon and no launcher to show it and end it.
- What if the computer cannot tell whether another application records?
  Reading: always listening stays off and the Listening page says so, as
  when the lock state cannot be read.
- What does decision 727 mean by "until then GNOME shows the system's
  notifications"?
  Reading: with our GNOME extension enabled, the app is the notification
  service on GNOME too. The extension hands the name
  `org.freedesktop.Notifications` to the app. Before GNOME 49, GNOME
  Shell releases the name. From GNOME 49 a separate GNOME helper process
  owns it, which the extension cannot release, so the extension ends that
  process, and starts it again when the extension is disabled. On GNOME 42
  too a separate GNOME helper may own the name (review finding), so the
  extension hands over whatever owns it.
  Reading: the extension supports a wide range of GNOME versions, older
  ones included, because the owner uses an older GNOME; the build for
  GNOME before 45 is tested in a real older shell, not only
  syntax-checked.
