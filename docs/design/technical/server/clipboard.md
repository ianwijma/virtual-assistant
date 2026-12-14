# Clipboard

Clipboard history on a device, and a clipboard shared between a person's
devices. Part of [the server design](README.md).

Status: draft.

## Design

The clipboard is a feature of the system. A
[module](../modules/README.md) can give assistants tools to use it.

- **Capture and paste are local and instant.** Sync follows in the
  background.
- **Shared between a person's devices, and on by default.** The clipboard
  history is one synced list. What is in the cloud syncs to every device,
  and a new item appears on the person's other computers in the same
  order. Differences are merged by time and synced back. Another
  desktop's system clipboard is not replaced unasked. The person searches
  the clipboard (the whole history), and Enter on an item restores it to
  the system clipboard so it can be pasted as usual.
- **Clipboard content is sensitive.** It is protected by disk
  encryption, like the rest of the server's data. See [vault](vault.md).
  Sealing it so that only the person's own devices can read it is put
  off until after the first release.
- **An assistant asks before it searches the clipboard or uses a result
  from it,** and explains why. The person can say yes by voice or on
  screen. The tool that searches the clipboard is built in the Clipboard
  package and asks through Approvals.
- **The admin panel does not show other people's clipboard history.** It
  is treated as private. An admin who really wants to can still find it
  in the database, but there is no screen for it.
- **Text syncs at once; a large item is fetched when needed.** An image
  or a file is uploaded in the background. Another device
  downloads it only when the person picks it. An item above a size limit,
  such as 50 MB, stays on the device it was copied on. Large files are
  kept in the data folder, with their record in a table. Images and files
  are built in the Clipboard package.
- **Text and HTML above 8 MiB are not synced in a message of the
  connection.** A copy travels in one message, whose frame limit is
  16 MiB, so such a copy stays on its device. Images and files have a
  transfer path of their own, built in the Clipboard package. That work
  also sends the history limit to the devices, so that rows kept only on
  a device honour it.
- **History is kept forever by default.** A limit can be set.
- **Expiry deletes the item and appends a `clipboard.deleted` event.**
  Devices and a newly paired desktop drop the item. The text of the
  original `clipboard.copied` event stays in the server's event table,
  and in the saved log events of each device that received it (the
  device store's `saved_log_events`). Erasing old event payloads, on the
  server and on the devices, comes with a later clean-up of the event log
  for every kind, not in the Clipboard package. See
  [data and sync](data-and-sync.md).
- **History is stored on the server.** The device keeps a local index for
  search, and the server can search it too. Search uses SQLite's
  full-text index with a trigram index for clipboard text. See
  [data and sync](data-and-sync.md).
- **Password-manager copies are not synced** by default. The desktop
  detects them. Whether they sync is a setting of each device, "Sync
  copies from a password manager": a switch in the device's settings,
  off by default, not on the Clipboard admin page. On Wayland the desktop cannot tie the hint to the copied text,
  so a copy syncs there unless the hint check fails or marks it as a
  password. A stricter check comes with Linux glue.
- **Each item records where it was copied and when,** so that a client
  can show its source and time. The desktop records the application the
  copy came from: read from the active window on X11. On Wayland the
  source is empty until the Linux glue (the GNOME extension and the
  compositors' window protocols) provides it.
- **A person can pin an item to keep it.** A pinned item is stored and
  synced like any other, and a limit on history does not remove it.
- **The actions on an item are the same everywhere:** copy, open, save to
  a file, pin, send to a device, delete, and copy as plain text for
  text. A client offers the ones that fit it. The launcher has all of
  them, built in the Clipboard package. See
  [desktop](../clients/desktop.md) and [mobile](../clients/mobile.md).
- **Send to a device** carries an item to another of the person's
  devices on request, besides the automatic sharing of the newest item.
  The item is put in the clipboard history of the other device, with a
  short notice. `clipboard.sent` carries the sending device, which the
  server fills, so the notice names the device that sent the item. The
  launcher shows the notice when an item is sent to the desktop. Once the
  desktop shows local notices it is a desktop notification card.
- **The desktop pastes PNG and JPEG images.** It converts the image to
  what the system clipboard needs before pasting.
- **The Android app writes an item that arrives from another device to
  the phone's clipboard at once,** also in the background. A setting
  changes this to a notification the person taps. From the phone to
  other devices needs an action by the person: sharing to Heem, a "Send
  clipboard" button in the app's notification, or the app reading the
  clipboard when it is opened. Sensitive items are marked so that
  Android hides their preview. The phone app's packages build this.
- **On the desktop the launcher shows a preview of the highlighted item.**
  The clipboard is the only view with a preview for now.
- **On a phone a touch on an item copies it to the phone's clipboard,**
  and holding it opens the item with what else is known about it.
- **Phones** cannot read the clipboard in the background. They use a share
  action, a shortcut or a keyboard.

## Requirements from the desktop brief

- Each item has a rich representation of what was copied. Copied HTML is
  drawn, in a safe way.
- Hundreds of thousands of items, such as years of history, with search
  that stays fast.
- Restoring an item to the clipboard never blocks the application the
  person is in, and the person is told when it is done.

## Copied HTML

- **The HTML is cleaned in Rust first.** Scripts and other dangerous
  parts are stripped, and remote resources, such as images and style
  sheets, are removed or blocked before the preview is drawn. Remote
  images show as placeholders.
- **It is shown in a sandboxed frame:** nothing inside it can reach the
  app or run scripts.
- **The preview document carries a restrictive content security policy,**
  on every client, so that nothing loads from the internet. A sandboxed
  frame alone does not stop that.
- **In Tauri the frame is served from its own address with its own
  content policy.** An inline frame would inherit the app's policy and
  lose the copied styles. This is verified from documentation, not built.

Assumed, needing a build to confirm: the same holds in every engine.

## Verified and assumed

Verified from documentation and source code on 30 November 2026:

- Android allows writing the clipboard without focus and has blocked
  reading it from the background since Android 10. KDE Connect works the
  same way. See
  <https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/services/core/java/com/android/server/clipboard/ClipboardService.java>,
  <https://developer.android.com/privacy-and-security/risks/secure-clipboard-handling>.

## Open questions

- The Clipboard admin page is not designed. A page built on a reading
  stays in pull request #168 as a placeholder: household defaults only.
  The history limit is forever (the default), 1 month or 1 year. The size
  limit is 50 MB. No one's history is shown.
  Feedback (owner, 2026-12-09): design it before implementing, using
  existing components and existing views as examples. The page is
  reworked after the design is approved. This is design work for a design
  thread the owner starts.
- When something is copied on one of a person's desktops, does the newest
  item replace the system clipboard of their other desktops, or does it
  only come first in their clipboard history? The design says the newest
  item is pushed to the other devices. The Clipboard package builds the
  second: it comes first in the history, and Enter in the launcher copies
  it.
  Suggested answer: only first in the history. Another desktop's system
  clipboard is not changed unasked, as with Send to a device (decision
  552).
- Images and files on the clipboard: an image or a file is uploaded in
  the background and fetched when picked, and an item above about 50 MB
  stays on its device. The Clipboard package builds text and copied HTML
  only.
  Suggested answer: a later clipboard package builds images and files.
- Copies from a password manager are not synced by default. The
  Clipboard package has the flag in each copy but the desktop does not
  yet detect such copies.
  Suggested answer: detection comes later, with Linux glue, which watches
  the clipboard on each desktop.
- Each item records where it was copied. The Clipboard package records
  the device and the time; the application it came from is left empty on
  the desktop.
  Suggested answer: the application name comes later, with Linux glue and
  window control.
- An assistant that searches the clipboard, after asking. The Clipboard
  package builds no assistant tool.
  Suggested answer: a later module package gives assistants the clipboard
  tool, using Approvals.
- The Android behaviour of the clipboard: writing an arriving item at
  once, the notification setting, sharing to Heem and the "Send
  clipboard" button. The Clipboard package builds none of it.
  Suggested answer: the phone app's packages build it.
- The launcher's other clipboard actions (pin, send to a device, delete,
  open, save to a file, copy as plain text) and the short notice when an
  item is sent to the desktop. The Clipboard package builds them in the
  server and the core, and in the launcher only copying on Enter.
  Suggested answer: a later clipboard package adds them to the launcher.
- How does a clipboard history limit reach the event log and the devices?
  The design says a limit can be set but not how expiry travels. The
  Clipboard package deletes the expired, unpinned items on the server and
  appends a `clipboard.deleted` event for each, so devices and a newly
  paired desktop drop them. The text of the original `clipboard.copied`
  event stays in the server's event table, and in the saved log events of
  each device that received it (the device store's `saved_log_events`).
  Suggested answer: erasing old event payloads, on the server and on the
  devices, comes with a later clean-up of the event log for every kind,
  not in this package.
- Reading: the design states that an item above a size limit, such as
  50 MB, stays on the device it was copied on. A copy travels in one
  message of the connection, whose frame limit is 16 MiB, so the Clipboard
  package keeps copies above 8 MiB on the device only and does not sync
  them.
  A history limit does not remove such a copy, because the limit is kept
  on the server and the device does not know it.
  Suggested answer: keep the 8 MiB sync limit until images and files get
  their own transfer path (see question 31); that package also sends the
  history limit to the devices.
