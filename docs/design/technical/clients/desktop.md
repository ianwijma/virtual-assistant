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

## Accounts

A computer can hold more than one account. A person switches between them
with a passcode, which is also asked for when the client starts and when
the computer is unlocked. The accounts can belong to different people in the
household, or to one person on different servers, such as a home server
and a work server. See
[identity and sharing](../server/identity-and-sharing.md).

The switch shows the people as their photos, each in a ring in the
person's accent, and then asks for the passcode. The accounts are those
signed in on that computer, taken from the people of the server, and the
passcode is kept on the computer as a hash. See
[identity and sharing](../server/identity-and-sharing.md).

## The launcher

The launcher is a window of its own. It does not fold with the width like
other screens. It has its own sizes.

- **Opening.** It opens on the screen that holds the pointer, centred. It
  is drawn and takes typing at once, and appears with a very short
  animation of about 80 ms that never delays input.
- **Closing.** It closes on a click elsewhere, in every view, the
  settings included. With unsaved changes in the settings it asks first:
  Save, Discard or Stay.
- **Memory.** Opened again within about a minute, it shows the view and
  the state it was closed in, such as the settings page that was open.
  After a minute it returns to its neutral state. The client keeps this
  in memory only.
- **Layouts.** The content decides the layout. A view with a preview is
  wide, with the list on the left and a preview of the selected row on
  the right. A plain list of actions is narrow. The window changes width
  with a short animation and stays centred. For now only the clipboard has
  a preview. The launcher keeps several kinds of view, so that a later
  feature can use the one that fits it.
- **Density.** It uses the compact density.

### Chips

Under the search field is a row of chips: the person's four areas and
"All". A chip opens its area. Tab moves to the next chip and Shift with
Tab to the one before. The four areas are set on this device.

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

Talking to an assistant is an action like any other, chosen from the
list. It has no shortcut at first. Tab is not its key, since Tab moves
between the chips.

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

- **Launcher:** start applications and reach everything else.
- **Window control:** control the windows of other applications.
- **Clipboard:** history, search and sync. See
  [clipboard](../server/clipboard.md). Its preview is the only one for
  now.
- **Notifications:** see and act on notifications. The desktop is the
  notification service of the machine: it shows local notifications at
  once and forwards them to the server. See
  [notifications and routing](../server/notifications-and-routing.md).
- **Assistant:** the desktop is a voice device by default. A person can
  summon an assistant by wake word, by a shortcut or a launcher action,
  let it listen always, or type to it. A shortcut mutes the microphone
  for the assistant.
  The wake word is detected on the server, so the desktop streams its
  microphone while listening is on.
  Each person chooses. See [voice](../voice/README.md). While a person
  talks, the launcher widens: the character stands on the left at about a
  third of the width, and the conversation and the field to type are on
  the right.
- **Settings:** the settings of this device are a view of the launcher,
  opened from the launcher and from the tray icon. There is no separate
  application. They are laid out like the
  [admin panel](web-admin.md), in three columns, with a search field,
  and a larger window than the launcher's list. Changes are saved with
  the Save bar. A person's own settings open in the admin panel, through
  a link that is already signed in.

### Notifications

A notification appears outside the launcher, at the top right of the
screen, as a card. Several stack downward in windows of their own, the
newest on top. A card leaves by itself after about 8 seconds. One that
needs an answer stays until it is answered or dismissed. The card does
not take the keyboard, so it must never take focus from what the person
is typing in. Either way the notification is in Notifications
afterwards.

Notifications is a view of the launcher, opened like any other, and its
rows are used with the keyboard like any list. It has three sections:
what needs attention, what is being worked on, and what is settled. The
actions of a row are such as reply, acknowledge, delete and snooze, with
snooze until tomorrow morning on Ctrl L and until a time to choose on
Ctrl Shift L. The model is in
[notifications and routing](../server/notifications-and-routing.md).

### The tray icon

The client puts an icon in the system tray: the solid small form of the
logo, in one colour that follows the tray. Its menu holds four things:
open the launcher, the settings, the state of the connection, and quit.

## Glass over the desktop

The launcher is clear glass over whatever is behind it. How it blurs the
real desktop depends on the desktop. See [glass](../../visual/glass.md).

- **Blur inside the window** is CSS `backdrop-filter`, drawn by the
  system's web engine, WebKitGTK, on the processor. On a transparent
  window with an NVIDIA card it is unreliable, and the flat tint shows.
  The glass and the figure have weaker forms for this, switched by a
  setting.
- **On Linux the real desktop behind the window** is blurred where the
  desktop supports the Wayland protocol `ext-background-effect-v1`. KDE,
  GNOME, Hyprland, COSMIC and niri support it, and Sway does not. Tauri
  does not offer it, so the client needs a small piece of Wayland code of
  its own. One Tauri app does this from Rust: it takes GTK's own Wayland
  surface and asks through the protocol, KDE's own protocol and the KDE
  X11 property. We have not built it.
- **Where the desktop cannot blur,** such as under Sway and on most of X11,
  the launcher shows our own backdrop at first. A person can switch on
  see-through without blur.
- **On macOS and Windows 11,** which come after the first release, how
  the desktop behind the window is blurred is not yet looked into.
- **The glass stays as designed over any desktop.** Text can be hard to
  read over some windows, and that is accepted for now. Thickening the
  glass by what is behind it comes after the first release, if the client
  can find out how bright the windows are. That is a question in
  [glass](../../visual/glass.md#open-questions).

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
  The owner's machine runs Pop!_OS from before the COSMIC desktop. macOS
  and Windows come after the first release.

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

With the server down, it keeps working from its cache, read-only for
server data.

## The UI

The UI is TypeScript, drawn with the shared component library, in a
Tauri 2 window. The Rust core runs natively inside the Tauri project,
which is also the phone and tablet app. See [the clients](README.md).
On Linux Tauri draws with the system's web engine, WebKitGTK. Electron
is a possible fallback on the Linux desktop; it can still run the Rust
core.

## The first build task

The first build task is the launcher, with the glass and the figure, in
Tauri 2 on the owner's own Linux machine. Its aim is to see the weaker
forms of the glass and the figure before more is built on it. A long
list is part of the task too. The weaker forms are accepted for now: the
flat tint where the blur fails, and a simpler figure as a setting. They
are looked at again after the first builds. The owner's
machine has the oldest WebKitGTK of the distributions checked, 2.50.4,
which looks frozen.

The list's size, 100,000 items, is an example and not a requirement. It
may be lowered now that the UI is a web UI.

## Verified and assumed

Verified on 28 and 29 November 2026, from documentation, source code and
issue trackers:

- The Wayland protocol `ext-background-effect-v1` is supported by KDE,
  GNOME, Hyprland, COSMIC and niri, and not by Sway.
- WebKitGTK blurs on the processor (WebKit bug 240865). On a transparent
  window with an NVIDIA card it is unreliable, and the workaround for the
  blank window switches the blur off (WebKit bug 303811).
- WebGL 2 can fall back to software drawing with no error, and the page
  cannot read which card it has.
- One Tauri app, Waypoint, blurs the desktop behind its window from Rust
  (pull request 181, October 2026). It is not confirmed as tested on KDE.
- An empty Tauri app on Linux starts in 0.7 s and uses about 250 MB at its
  peak, by Tauri's own benchmark.

Assumed, needing a build to confirm:

- The launcher appears within 100 ms and its results update within 50 ms
  over a long list, such as 100,000 items.
- The blur is fast enough within the 100 ms of the launcher.
- X11 can blur behind a window only under KDE.

## Speed targets

These are targets to tune against, measured with a simple benchmark. They
are not gates.

| Moment | Target |
|---|---|
| The launcher appears after its shortcut | 100 ms |
| Results update after a key press, over a long list, such as 100,000 items | 50 ms |
| Cold start of the client | 1 second |

## Open questions

- How do notifications, clipboard access, global hotkeys and window
  control work across Linux desktops on X11 and Wayland? This is research
  still to do, and the limits on Wayland are a known risk. It includes
  two things that Wayland keeps from an ordinary window: placing the
  stack of notification cards at the top right, and knowing which screen
  holds the pointer.
- How does our own Wayland code reach the GTK window that Tauri makes, to
  ask for the blur behind it? One Tauri app, Waypoint, does this from
  Rust. It is not confirmed as tested on KDE. This is for research.
- Does the desktop of the owner's machine, from before COSMIC, support
  the protocol at all? This is for research.
- How is the desktop behind the launcher blurred on macOS and Windows 11
  in Tauri 2? This is for before those builds, after the first release.
- Can the glass be blurred on the graphics card in another way than CSS
  on Linux? The owner asked whether a canvas under or inside a glass
  component could draw the blur itself. That can only blur what we draw
  into the canvas ourselves, such as our own backdrop and the figure; a
  canvas cannot read the page's other content. WebGL on WebKitGTK can
  itself fall back to software drawing. Neither was researched. The other
  way is a shell with its own Chromium: the Tauri runtime with Chromium
  is in alpha and runs through XWayland only, and Electron is the
  fallback already named.
