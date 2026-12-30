# Data and sync

Where each kind of data lives and how it moves between the server and
devices. Part of [the server design](README.md).

Status: draft.

## Where data lives

The server is the default home for everything. Something lives on a device
only if it is tied to that machine or must respond within a frame.

| Data | Lives | Notes |
|---|---|---|
| People, roles, shares, routing, settings | Server | The desktop client, the phone and tablet app and the web app keep a saved, read-only copy; a setting changed offline waits in the outbox. The admin panel loads system settings from the server each time |
| Credentials held by the server | Server | Not copied to any device |
| A person's photo and the pictures of wallpaper galleries | Server | The desktop client, the phone and tablet app and the web app keep the pictures they show; the admin panel may keep only the signed-in person's own photo. See [wallpapers](wallpapers.md) |
| Notifications | Server | A desktop is a source and a display |
| Clipboard | Captured on the device, stored on the server | The device keeps a local index |
| New email | Server | Kept for a week by default |
| Launcher index, keyboard shortcuts, window control | Desktop | Tied to the machine; shortcuts are per device |

## Local first, then sync

Every action on the desktop client, the phone and tablet app and the
[web app](../clients/web-voice.md#while-home-cannot-be-reached), the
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

**The desktop client, the phone and tablet app and the web app keep a saved copy** of what they follow, and it knows when
that copy was last brought up to date. The client works from it while
home cannot be reached.

**That time is kept in the device store,** in the table
`saved_copy_freshness` (`id INTEGER PRIMARY KEY CHECK (id = 1)`,
`up_to_date_at_ms INTEGER NOT NULL`), which holds at most one row. The
copy is up to date on a connection from its `sync.followed` on, not from
the sign-in. The time is written then, once a minute while it is up to
date, for an app that is killed, and when such a connection ends. A
connection that ends before leaves the time as it was. It is emptied
together with the sync state.

**The outbox keeps when each change was made,** in the column
`outbox_changes.made_at_ms INTEGER NOT NULL`. Rows from before the column
are dropped.

**A refused change moves from the outbox to a table of its own,**
`refused_changes`, in one transaction, with one row per record. It holds
the name the person knew, the newest own value of each part they wrote or
chose, such as the name and the kind of a list, and, only when the record
changed first, the value and version that stand. A part goes when the
person gives it a new value, and the row when they choose, and with the
sign-in.

**"Use mine" makes the change again, with every part, in one
transaction with the end of the card.** It is based on the newest version
the device holds. When someone else changed what the card showed since,
it is based on the version of the card, so that the server refuses it
again and nothing is overwritten unseen. When the list moved to another
log since and holds another value there, the card shows that value first.
A change the record cannot take any more, such as a new name for a
countdown that is done, is only shown, with Dismiss.

**A newer value of the person's own stands above an older one.** An older
refused value gives way to a newer one that still waits or was stored.
When two values of one setting waited and the older is stored first, the
newer is sent again on top of it, and is no conflict.

**A timer shows, and rings, as it stands after a refusal.** Its row is
worked out again from the saved events, with the changes that still wait
on top, in the transaction that takes the refused change out of the
outbox. An occurrence this device rang already does not ring again.

**The rules of the saved copy are written once, and the place where it is
stored can be swapped** (decision 2628). The installed app and the web app
share the device store, `crates/device-store`: the same SQLite, tables and
rules. They also share the logic around it, `crates/device-copy`: it answers
the page, puts changes in the outbox and folds what the server sends. The
app or the web app fills in the rest, such as getting files from home and
the system clipboard. Under the store sits a provider that keeps the database. In the installed
app that is a file. In a browser it is the browser's own IndexedDB:

- The page reads the saved blocks into memory when it opens, and SQLite
  works there. Each save writes the blocks that changed, all or nothing.
- **A change counts only once it is stored.** Before that nothing says that
  it is saved, and nothing of it is sent. When the browser refuses the
  save, the change is undone and the page says so.
- **The newest tab has the copy.** Opening it takes the place of the tab
  before, also of one that the browser paused. The check sits in the same
  step as each save, so a tab that wakes up later cannot write over what
  the newer one stored. In a browser that does not undo a failed step
  reliably once it is handed over, such as Firefox, a tab that is paused in
  the middle of a save holds the newer tab up until it wakes. A tab also
  checks its place before it connects, and never connects again without it.
- **A copy that is damaged is not opened,** and the page is told so. It is
  cleared without being read, which also works when the storage is full.
- Pictures, figure packages and the contents of copied files lie next to
  the database, as in the installed app, so they are not all in memory.
- The admin panel does not load SQLite.

On the Tauri clients the saved copy, the outbox and the read positions are
kept in the device store (SQLite, `crates/device-store`),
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
the state. This is about pairing again. A signed-in device that reaches its
server at another address it knows is not pairing, and keeps everything. The package "Device store wired in the client" builds it.

**On a device, each functionality keeps dedicated tables with proper
columns.** The core's storage ports are five typed stores: the sync
client's outbox, read positions and saved events, and the bridge's
sign-in details and last page. Each keeps its state in a table of its
own on the device. There is no generic key-value table; a generic
key-value store is allowed only for a cache.

**Lists are kept on a device in tables of their own,** so that they are
there while home cannot be reached. They sit in the device store, in
`crates/device-store`, and are added in a small pull
request of their own from the lists work, since the Device store package
owns that folder. The table names are chosen in the build. The A2UI
renderer and bundled layouts package copies synced list changes into
these tables, and adds a device-copy read for lists.

**Nothing that must survive a restart is kept only in memory in an
app.** The in-memory fakes exist for tests only and are never the store
of a running Tauri app. The web app fills the same typed stores in with a
database in the browser that lasts when the tab is closed. The admin panel
fills them in with its tab storage, and the small page-only `sessionStorage` keys in the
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
  its "Waiting to send" mark and keeps the person's own value, in a table
  of its own, until the person chooses. It is a card in Notifications
  under needs attention, with the person's own value and the one that
  stands. The card is the same for a change that waited and for one that
  is refused at once. See
  [notifications and routing](notifications-and-routing.md).
- **Two refused changes to one record are one card,** with the person's
  newest value of each part.
- **A change refused because the person may not make it** shows the
  person's own value and Dismiss. The value that stands is not shown and
  is not kept on the device. A change that was stored before, and whose
  answer was lost, is accepted all the same.
- **When nobody changed the record,** such as a timer that rang, the card
  says "It changed before yours arrived." and "Keep what stands".
- **A record that was removed by the other person** stands as "Removed".
  "Use mine" adds it again with the person's value.
- **A refused line of a list that someone deleted** shows only what the
  person wrote, with Dismiss. Changing one line does not undo the delete:
  "Use mine" on the list's own card does.
- **A refused length of a countdown that is done by now:** "Use mine"
  starts a new timer of the person's length, counted from the press.
- **When a list is made private while a card about it waits,** the card
  shows only the person's own value from then on, with Dismiss. The other
  person's value goes from the card and from the device.
- **A refused button press, such as Pause on a timer, gets no card.** The
  record shows as it stands. A card is for a value the person wrote or
  chose, and for a removal.
- **A bug report or a suggestion that waits** is not a change to a
  record: when it is refused it keeps waiting. See
  [feedback](feedback.md).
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
  A long history takes several messages. The server remembers per device
  that the history arrived, so one lost with a connection is sent again,
  and sharing again after an end brings it anew.
- **A device follows several logs,** each with its own position:

  | Device | Follows |
  |---|---|
  | A personal device | Its person's log, the household log, and what is shared with that person |
  | A household device | The household log only |

- **A share covers what is in the record.** The share of a list, with the
  key `list:l1`, covers its items, with keys such as `list:l1/item:i1`.
- **The start of a share is told in both persons' logs,** the owner's and
  that of the person it is with, with an event `share.started`: the owner,
  the record, the person, and whether they may change it. The same event
  tells a change of what they may do.
- **Ending a share** tells the other person's devices to drop what they
  held of it. The server adds an event `share.ended` to both logs, naming
  the owner, the record and the person. A device of that person that reads
  it drops its copy of that record's events.
- **A change in somebody else's log is checked where it is written,** in
  the same transaction. One that arrives after the share ended, or from
  somebody who may only look, is refused.
- **A share ends when its list moves to the household.** Everyone has the
  list then. When it is made private again later, only its owner sees it.
  This `share.ended` says that the list moved to the household. The other
  person's device then keeps its copy until the household's log brings the
  list, so the list does not go for a moment.
- **A change of the household's people is told to every connected device,**
  with the people as they are now.
- **A share pauses while its owner is a removed person.** The others do
  not see the record in that time. It comes back when the owner is
  restored.
- **Notification routing-rule events go only to admins' sessions.** The
  server does the routing, so a member's devices get none of them, though
  the rules sit in the household log (decision 1540). A household device
  gets none either. The role counts at each read, so it holds at once for
  a person who becomes or stops being an admin. A new admin's device gets
  the rules that are written from then on, and the admin panel asks for
  the whole list.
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
- The device answers each `sync.events` with one `sync.read_to` when it
  has stored them, in the order they came.
- After the last page of the events there were at the follow, the server
  answers the follow with `sync.followed`, also when there were none. A
  device that handles it has everything from before it stored.
- A device that could not save or read a page ends that connection after
  about a minute, but not during a call or a voice recording, and follows
  again from what it stored. It does the same when a follow is not
  finished: no `sync.followed` and no page for about a minute.
- A change from the outbox travels in `sync.push`. Each change carries:
  - a random id the device made (a UUID), so that a change sent twice is
    applied once;
  - the log it belongs to;
  - the kind of event as a name, such as `list.item_added`;
  - its data as free JSON;
  - when it changes something that exists, a record key that names the
    record and the version it was based on;
  - `creates_record`, when it makes the record that its key names.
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

None at the moment.
