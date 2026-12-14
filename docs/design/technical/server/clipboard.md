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
  detects them.
- **Each item records where it was copied and when,** so that a client
  can show its source and time. The desktop records the application the
  copy came from.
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
  short notice. The launcher shows that notice when an item is sent to
  the desktop.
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
  The history limit is forever (the default), 1 month or 1 year. Copies
  from a password manager are synced: off. The size limit is 50 MB. No
  one's history is shown.
  Feedback (owner, 2026-12-09): design it before implementing, using
  existing components and existing views as examples. The page is
  reworked after the design is approved. This is design work for a design
  thread the owner starts.
- On Wayland the desktop cannot read which application a copy came from,
  so the source is left empty there; on X11 it is read from the active
  window.
  Suggested answer: the Wayland and GNOME source comes with Linux glue (the
  GNOME extension and the compositors' window protocols).

- The short notice when an item is sent to the desktop shows only in the
  launcher's clipboard view, because the desktop has no way yet to show a
  notice of its own while the launcher is closed.
  Suggested answer: show it as a desktop notification card once the
  desktop shows local notices; until then the launcher notice stands.

- The `clipboard.sent` event does not say which device sent the item, so
  the arrival notice names the device the item was copied on.
  Suggested answer: add the sending device to `clipboard.sent`.

- The desktop can paste an image only when it is a PNG; an image that
  another device uploaded in another format cannot be pasted.
  Suggested answer: the desktop converts PNG and JPEG images before
  pasting.

- Copies from a password manager are not synced by default. Is there a
  setting to sync them, and where? The Clipboard package builds no such
  setting.
  Suggested answer: a household setting on the Clipboard admin page, built
  with that page's design.

- On Wayland the desktop cannot tie the password-manager hint and the
  copied text to one clipboard offer, so a password-manager copy that is
  swapped for an unmarked one and back during the check could sync. On X11
  the owner of the clipboard is compared before and after. Keeping every
  Wayland copy local would stop clipboard sync on Wayland.
  Suggested answer: on Wayland a copy syncs unless the hint check fails or
  says it is a password; a stricter check comes with Linux glue.
