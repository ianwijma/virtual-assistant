# Data and sync

Where each kind of data lives and how it moves between the server and
devices. Part of [the server design](README.md).

Status: draft.

## Where data lives

The server is the default home for everything. Something lives on a device
only if it is tied to that machine or must respond within a frame.

| Data | Lives | Notes |
|---|---|---|
| People, roles, shares, routing, settings | Server | The desktop client and the phone and tablet app keep a saved, read-only copy; a setting changed offline waits in the outbox. The admin panel loads system settings from the server each time |
| Credentials held by the server | Server | Not copied to any device |
| A person's photo and the pictures of wallpaper galleries | Server | The desktop client and the phone and tablet app keep the pictures they show; the admin panel may keep only the signed-in person's own photo. See [wallpapers](wallpapers.md) |
| Notifications | Server | A desktop is a source and a display |
| Clipboard | Captured on the device, stored on the server | The device keeps a local index |
| New email | Server | Kept for a week by default |
| Launcher index, keyboard shortcuts, window control | Desktop | Tied to the machine; shortcuts are per device |

## Local first, then sync

Every action on the desktop client and the phone and tablet app, the
clients that store data, follows the same path, so the server is never on
the fast path. The admin panel stores nothing in the browser: a save there
waits for the server's acknowledgement.

1. Write to the local store and update the screen at once.
2. Put the change in a local outbox.
3. Send the outbox to the server in the background.
4. If the server cannot be reached, the outbox waits and empties on
   reconnect.
5. When the server confirms a change, the change loses its "Waiting to
   send" mark. Nothing else is said.

A change that waits is marked on the device, and the top bar counts the
changes that wait. A page of settings is saved as one batch from a Save
bar. See [settings](settings.md).

**The desktop client and the phone and tablet app keep a saved copy** of what they follow, and it knows when
that copy was last brought up to date. The client works from it while
home cannot be reached.

**That time is kept in the device store,** in the table
`saved_copy_freshness` (`id INTEGER PRIMARY KEY CHECK (id = 1)`,
`up_to_date_at_ms INTEGER NOT NULL`), which holds at most one row. It is
written when the connection ends, and once a minute while connected, for
an app that is killed. It is emptied together with the sync state.

**The outbox keeps when each change was made,** in the column
`outbox_changes.made_at_ms INTEGER NOT NULL`. Rows from before the column
are dropped.

On the Tauri clients the saved copy, the outbox and the read positions are
kept in the device store (SQLite, `apps/client/src-tauri/src/storage`),
which the app opens in its data folder at start. The app builds its core
with the sync client and hands it the device store's typed stores. A
small change in `crates/bridge` lets `RelayCore` take the sync client
(`RelayCore::with_sync`). The relay then runs the device's side of sync on
each connection: once the session is signed in (a welcome that names the
device, or the grant of a sign-in) it sends `sync.follow` and the outbox
as one `sync.push`, stores `sync.events`, answers `sync.read_to`, and
clears the outbox on `sync.push_result`.

**The device store's sync state belongs to one server and one sign-in.**
The saved events, the read positions and the outbox are emptied when the
device forgets its sign-in, and when it pairs with a server whose address
or pinned key differs from the stored one. Otherwise changes made for one
household would be pushed into another, and the new server's events at or
below the old read position would be skipped. The same server and key keep
the state. The package "Device store wired in the client" builds it.

**On a device, each functionality keeps dedicated tables with proper
columns.** The core's storage ports are five typed stores: the sync
client's outbox, read positions and saved events, and the bridge's
sign-in details and last page. Each keeps its state in a table of its
own on the device. There is no generic key-value table; a generic
key-value store is allowed only for a cache.

**Lists are kept on a device in tables of their own,** so that they are
there while home cannot be reached. They sit in the device store, in
`apps/client/src-tauri/src/storage`, and are added in a small pull
request of their own from the lists work, since the Device store package
owns that folder. The table names are chosen in the build. The A2UI
renderer and bundled layouts package copies synced list changes into
these tables, and adds a device-copy read for lists.

**Nothing that must survive a restart is kept only in memory in an
app.** The in-memory fakes exist for tests only and are never the store
of a running Tauri app. The browser fills the same typed stores in with
its tab storage, and the small page-only `sessionStorage` keys in the
bridge and the admin panel stay.

## The sync model

- One append-only event log per person, with sequence numbers.
- Each device remembers how far it has read and catches up from there.
- Most data is only ever added (clipboard items, notifications),
  so there are few conflicts.
- Settings, names and anything else that can be changed in place follow
  the rule below.

## Two changes to the same record

- **The first change stands.** When two people change the same record,
  the second person gets an error that says someone else changed it, and
  what the value is now.
- **A change an assistant makes through its tool is a fresh change.** The
  tool acts on the server's current state, so the change is accepted now
  and needs no version. Only a device's change must carry it.
- **The first change is the first to reach the server.** It is not the
  first one made, since a device's clock cannot be trusted and a device
  can be out of reach while a change is made.
- **A change says what it was based on.** It carries the version of the
  record as the device last saw it. If the server holds a newer version
  when the change arrives, the change is refused. Otherwise it is
  applied and the record gets a new version.
- **A refused change is not applied and is not merged.** The device drops
  its "Waiting to send" mark and shows the error. When the change had
  waited and the device reconnects, the refusal is also an item in
  Notifications under needs attention, with the person's own value and
  the one that stands. See
  [notifications and routing](notifications-and-routing.md). A bug report
  or a suggestion that waits is not a change to a record: when it is
  refused it keeps waiting. See [feedback](feedback.md).
- **One refused change does not stop the others of a batch.** The rest
  are applied and the refused one is reported. See
  [settings](settings.md).
- **A change that makes a record says so.** It is refused, with the
  value that stands, when the record is already there. A change that
  only adds to a record, such as an item to a list, carries no version
  and is always applied when the sender may make the change and the
  record's key and the event's kind name the same subject. Otherwise
  that change is refused with its reason.
- **Data that is only added** has no conflicts. See the sync model.

## Removing data

Removing a person is a soft deletion. Their data is marked as removed and
is never erased. See [identity and sharing](identity-and-sharing.md).

## When home cannot be reached

- A device with local storage keeps working from its saved copy, and says how old the copy
  is, with a button to try again.
- **What can wait is kept and sent later.** A change to a setting, and a
  timer, which runs on the device. Both look as usual, marked "Waiting
  to send".
- **What needs the server does not work,** such as asking an assistant
  or sending something to another device. An assistant that is opened
  says that it cannot reach home.
- How a device finds home on each network is in
  [networking](networking.md).

## How long history is kept

History is kept forever by default: clipboard items, notifications and
other events. Settled things in Notifications are the exception: they
are kept for a month by default, see
[notifications and routing](notifications-and-routing.md). A person or an admin can set a limit per kind, such as 90
days for the clipboard. The household's retention settings are listed in
[settings](settings.md).

An expired item is deleted and a deletion event is appended, so devices
drop it. The payload of the original event stays in the server's event
table, and in the saved log events of each device that received it.
Erasing old event payloads, on the server and on the devices, comes with a
later clean-up of the event log for every kind. See
[clipboard](clipboard.md).

## Nothing is migrated

The system starts empty. No data is brought over from the earlier voice
assistant.

## Data that several people can see

- Besides one log per person, there is **one log for the household**.
- **Every event belongs to exactly one log:** its owner's, or the
  household's. A shopping list's events are in the household log. The events of
  a person's notification are in theirs. The exception is the small public part
  of a person's profile, the name, photo and accent: it is kept in the
  household log, so that a household device can show it.
- **A share does not copy anything.** When a person shares an item with
  someone, the events stay in the owner's log, and a share record says
  who else may read them.
- **A share that starts later brings the history.** When a share
  starts, the server sends the whole history of the shared record once,
  in a `sync.events` message for the owner's log. A device stores
  events by their position, so one that comes twice does no harm.
- **A device follows several logs,** each with its own position:

  | Device | Follows |
  |---|---|
  | A personal device | Its person's log, the household log, and what is shared with that person |
  | A household device | The household log only |

- **Ending a share** tells the other person's devices to drop what they
  held of it. The server adds an event `share.ended` to the log of the
  person the share was with, naming the owner and the record. A device
  that reads it drops its copy of that record's events.
- **Notification routing-rule events go only to admins' sessions.** The
  server does the routing, so a member's devices get none of them, though
  the rules sit in the household log (decision 1540).
- A household device gets a person's own data only for the length of a
  request that person made with a recognised voice. It does not keep it.

## The database

- **The server uses SQLite,** built into the server program (the
  `rusqlite` crate, bundled), as one database file in write-ahead mode.
  Nothing extra is installed, updating stays "replace one program", it is
  light on a small box, and the core in the apps already uses SQLite.
- **Search uses SQLite's full-text index (FTS5),** with a trigram index
  for clipboard text. Semantic search is left until after the first
  release.
- **Following several logs is one events table,** keyed by log and
  sequence, and one position per device per log.
- **Stored means a database table.** What the server keeps is stored in
  tables of its own, one or several per subject, so that a restart loses
  nothing. The events table only records that something happened. It is
  not where things are stored. Memory is for what is sent and forgotten,
  where losing it on a restart does no harm.
- **Tables are modular, like the code.** A table is shaped so a later
  feature can add to it without rebuilding it. Where there may be more
  than one of something later (the answers to a notification, the phrases
  of an assistant), it gets a table of its own with a row each, not a
  single column. A module keeps its own tables. Another module refers to
  them by key and adds its own table, not columns in someone else's.
- **Each subject keeps its state in its own tables, and they are the
  store.** The log records each change and carries it to the devices. A
  change is written to the tables and to the log in one transaction.
- **A person's notification is an example.** The notifications tables
  hold the item, who has seen it, who it reached, its deliveries and
  what waits for a device. An event in the person's log tells their
  devices. A notification held back by quiet hours is still in its table
  after a restart, and is delivered when the quiet hours end.

## The messages

Sync uses these messages, in the envelope of
[the protocol](protocol.md#the-envelope).

- Once the session is signed in (a welcome that names the device, or the
  grant of a sign-in) the device sends `sync.follow` with its position in
  each log it holds.
- The server decides which logs a device may follow, and sends
  `sync.events`, the new events of one log in order.
- The device answers `sync.read_to` when it has stored them.
- A change from the outbox travels in `sync.push`. Each change carries:
  - a random id the device made (a UUID), so that a change sent twice is
    applied once;
  - the log it belongs to;
  - the kind of event as a name, such as `list.item_added`;
  - its data as free JSON;
  - when it changes something that exists, a record key that names the
    record and the version it was based on.
- A record's key starts with the same word as the kind of its events, as
  lists do: `list:…` with `list.item_added`. The server refuses a change
  whose key and kind name different subjects. The permission area comes
  from that word, so a change cannot name the record of a protected
  area under the kind of an allowed one. See
  [identity and sharing](identity-and-sharing.md#who-may-change-what).
- The server answers each push with one `sync.push_result`: the accepted
  changes with their sequence numbers, and the refused ones with the
  reason and, for a conflict, the value and version as they are now.
- When a push holds several changes and some are not allowed, the
  allowed ones are stored and only the others are refused, each with its
  reason.
- The version of a record is the sequence number of the event that last
  changed it.

## Verified and assumed

Assumed, needing a build to confirm:

- Full-text search stays fast over years of history on a small box.

## Device tables for timers

A device keeps timers in the device store tables `timers` and
`timer_repeat_days`, not only in the saved sync events. They are added in
the package "Timer and list messages", in a small pull request of their
own. See [timers](timers.md).

## Open questions

The research is in
[shared tables](../../../reference/shared-tables.html).

1. Do the server and the devices use the same tables, kept equal by one
   row sync, in place of the event log that each feature folds into tables
   of its own?
   Suggested answer: yes. Changed rows go from the server to every device
   that may see them. A device keeps sending what the person did, not
   rows, and the first change stands as it does now. Lists are built
   first, as the test.
2. Is the row sync built before or after the first release?
   Suggested answer: the sync part and Lists before it, since nothing has
   to stay compatible yet. The other data is decided after Lists.
3. Do the pages of the admin panel update by themselves through the same
   row sync?
   Suggested answer: yes. A page follows the tables it shows and keeps the
   rows in memory. Nothing is stored in the browser.
4. Does the event log go once all data has moved to the row sync?
   Suggested answer: yes. The audit log and the history of settings have
   their own tables and stay.
