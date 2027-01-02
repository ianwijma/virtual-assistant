# Server

The overview of the server: what it is responsible for and which documents
describe each responsibility. Part of
[the technical design](../README.md).

Status: draft.

## What the server is

The server is the hub of the system and its core. It runs on a box in the
home, on the home network, and needs no internet. It is written fresh in
Rust as one self-contained binary that also runs on low-power ARM.

Every other part is a device of the server: the desktop client, the phone
and tablet app, the admin panel and the web app.

## Responsibilities

| Responsibility | Document |
|---|---|
| The connection to every device and the messages on it | [protocol.md](protocol.md) |
| How a device finds the server and joins it | [pairing.md](pairing.md) |
| Signing in with a Google account | [google-sign-in.md](google-sign-in.md) |
| Storing data and syncing it to devices | [data-and-sync.md](data-and-sync.md) |
| People, devices, roles and sharing | [identity-and-sharing.md](identity-and-sharing.md) |
| Settings: scopes, which wins, saving a change | [settings.md](settings.md) |
| Wallpaper galleries for household tablets | [wallpapers.md](wallpapers.md) |
| Notifications and their routing | [notifications-and-routing.md](notifications-and-routing.md) |
| Approvals and questions from an assistant | [approvals.md](approvals.md) |
| The glance bars of an idle household tablet | [glance-bars.md](glance-bars.md) |
| The AI providers behind assistants | [ai-providers.md](ai-providers.md) |
| How much of the outside services is used, and warnings | [usage-limits.md](usage-limits.md) |
| The harness: how a model calls tools and remembers | [../harness/README.md](../harness/README.md) |
| Home network, remote access and certificates | [networking.md](networking.md) |
| Assistants, summoning and speech | [../voice/README.md](../voice/README.md) |
| Feedback: bug reports and feature suggestions | [feedback.md](feedback.md) |
| Email | [email.md](email.md) |
| The digest email: what a person missed | [digest-email.md](digest-email.md) |
| Clipboard history and sharing | [clipboard.md](clipboard.md) |
| Lists, and remembering on request | [lists.md](lists.md) |
| Timers, alarms and reminders | [timers.md](timers.md) |
| Equipment: what the household owns | [equipment.md](equipment.md) |
| Credentials and other secrets | [vault.md](vault.md) |
| Modules: the sets of tools given to assistants | [../modules/README.md](../modules/README.md) |
| Screens sent to devices | [../a2ui.md](../a2ui.md) |

## One server per household

A household has one server. Another household, or a workplace, runs its
own separate server, and a person has an account on each. Linking servers
together is not needed for now.

## Rules for the server

- **It is the default home for data.** See
  [data-and-sync.md](data-and-sync.md).
- **Devices never wait for it.** A device with local storage works from
  its local copy and syncs in the background. The
  [admin panel](../clients/web-admin.md) keeps no data and needs the
  server.
- **Features live here, not in modules.** Storage, settings, sync and
  sign-ins to outside services are part of the system. A module only adds
  tools an AI agent can call.
- **Every setting has a screen** in the
  [admin panel](../clients/web-admin.md). There are no configuration files
  for users. Settings have three scopes and are saved with one Save. See
  [settings.md](settings.md).

## Where it keeps its files

- **One data folder** holds everything the server keeps: the database,
  the vault file, the certificate authority and the server's key.
- **The folder is named when the server is started,** with `--data-dir`
  or `HEEM_DATA_DIR`. When it is not named, it is `/var/lib/heem`.

## What it runs on

For the first release the server runs on Linux, on both ARM and x86
processors. That covers small boards such as a Raspberry Pi, and ordinary
home servers and mini PCs.

macOS follows after the first release, so that a person can run the
server on the computer they work on. Nothing in the server may be built
in a way that only works on Linux.

## Installing and updating

The server comes in two forms: a single self-contained program that runs
as a service, and the same thing as a container image.

- **The server finds new versions** on the project's GitHub releases
  page, and tells the admins. It looks once a day, and also when it
  starts and after an admin has skipped a version.
- **The server never updates itself unasked.** An admin gets a
  notification that an update exists and accepts it. This leaves room to
  make a backup first.
- **The admin may choose which version to move to.** The newest is
  suggested.
- **An admin can ignore one version.** The next release is announced
  again.
- **The notice is a notification to every admin,** through
  [notifications and routing](notifications-and-routing.md), with the
  actions Accept and "Skip this version"; skipping sets the ignored
  version. The package Updates and backups builds it (decision 1618).
- **How the update is carried out depends on how the server runs:**

  | Form | How it updates |
  |---|---|
  | The program | It replaces itself with the accepted version and restarts, as below |
  | A container | It does not update itself. The container is updated with the admin's own container tools |

- **A server in a container does not tell the admins about a new
  version** in the first release. It cannot install one, so Accept would
  fail.
- **A server that runs a stable release is offered stable releases
  only.** A server that runs a release candidate is offered both.
- **The public release key and the address to look for releases are built
  into release builds.** Two environment variables can replace them.
- **The first release has no release key,** so its packages are not
  signed. The server accepts only a signed update. It therefore does not
  look for updates in the first release, and an admin replaces the
  program by hand. Looking for updates starts with the first release that
  is signed.
- **Versions sit side by side,** with a "current" and a "previous" link.
- **On an accepted update the server** checks the signature of the
  download, stops accepting writes, makes a copy of the database, switches
  the link and restarts (through systemd).
- **Writes are accepted again** once the new version is ready, or once the
  old version and its database are restored. So no acknowledged write is
  lost on a rollback.
- **The copy is a consistent snapshot,** made with SQLite's backup API or
  `VACUUM INTO`, and not a file copy. In write-ahead mode a plain copy of
  a running database can be incomplete.
- **The new version reports ready only after its migrations have run.**
  If it fails to start three times, the previous version and the database
  snapshot are put back, and the admins are told.
- **A small supervising step puts them back,** since the new server cannot
  be relied on to do it. The old version stays side by side, and the step
  switches back to it and restores the snapshot.
- **The database copies made before updates are kept,** so that a fault
  found days later can still be rolled back to a known working state. A
  broken database with no way back must never happen.
- **The admin panel has a backup overview of these copies.** It shows
  when each copy was made, for which version, and its size. An admin
  removes a copy there. A copy is removed by itself after 90 days; an
  admin can set another period, or switch the removal off. The admin's
  own backups are apart from these, and the server never removes them.
- **The copies are known from the data folder.** The server reads the
  folder each time and does not keep a list of its own, so the files are
  the truth and the list survives a restore of the database. A version
  that an admin has ignored is a setting. It is kept in a table of the
  update part's own, as is the removal period, not in the settings
  catalogue.

- **An update can be started by a script,** not only from the
  [admin panel](../clients/web-admin.md). An admin can then script "back
  up the machine, then update", for example with a call to Proxmox or a
  hosting provider first.
- **Updating the server warns first** when it will need newer apps. See
  [protocol](protocol.md).

## Backups and the audit log

- **A full backup of the system is made outside it,** with whatever the
  admin already uses to back up a machine. The server does not make one
  itself.
- **Settings are put back from an audit log, not from snapshots.** The
  database snapshot made before an update is a separate thing, for
  [updates](#installing-and-updating) only. Every change to a setting is
  in the log: who changed what, when, and from what to what. When someone
  breaks their settings or an assistant, an admin uses the log to put
  things back, for that one person. The log covers changes made from any
  client and by anyone. A single change can be undone from it, by an
  admin, or by the person themselves for their own changes.
- **Undo is offered only where a change can be put back safely.** Each
  entry says whether it can be undone. A changed setting, an accent,
  pinned areas and a renamed thing can. Removing a person or a device,
  an approval, anything that was sent and deleted data cannot, and the
  entry says why. The log is filtered by person, by kind of change and by
  date.
- **Undo is always offered for a change that can be undone,** also when
  the thing has been changed again since. It sets the field back to the
  value it had before that change, as the log holds it. An Undo is itself
  a change in the log, and can be undone.
- **Only admins open the request timeline,** which shows each request
  step by step, with what was asked, what was answered and the tools that
  were used. It also records a screen that an assistant composed.

## Verified and assumed

Verified from documentation, not built: the `self_update` and
`self-replace` crates replace a running program, and systemd can be told
when a service is ready (`sd_notify`).

## Open questions

- What does an unsigned first release mean for updates from the admin
  panel?
  Reading: the server keeps accepting only signed updates, so it does not
  look for updates in the first release. An admin replaces the program by
  hand until a release is signed.
