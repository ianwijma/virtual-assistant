# Identity and sharing

People, devices, roles, and who may see what. Part of
[the server design](README.md).

Status: draft. The earlier voice assistant had no users or roles, so this
is designed from scratch.

## People and roles

Every person has an account on the server, named by their email address.

| Role | What it is |
|---|---|
| Admin | Manages people, devices, assistants and the server |
| Member | An ordinary person in the household |

The first release has these two roles only. A restricted role, for
children, comes later. A guest is not a role: it is a voice the system
does not recognise.

**What a child may do,** once that role is added, after the first
release: a child may talk to the assistants, use the household's lists,
timers and broadcasts, and has their own chats. A child has no email, no
clipboard history and no settings beyond their own look, gives no
approvals, and cannot add devices or people. An admin can loosen each of
these per child.

An admin invites a person with an email address and a role. The person
signs in with a one-time code like anyone else.

Inviting an email address that already belongs to a person changes
nothing: the server answers with that person, and their role stays. A
removed person is not brought back by an invite; an admin restores them.

## A person's profile

A person's page holds their name, photo, email address, role, accent,
devices and assistants.

- **A photo can be uploaded.** It is shown small and round in a ring in
  the person's accent, with their name, wherever the person is marked:
  in the chip on a household device, and beside an item they added to a
  shared list. A person without a photo shows their initial in the ring.
  The photo is uploaded with `PUT /people/{person_id}/photo` and
  fetched with `GET /people/{person_id}/photo`, over the server's HTTPS
  listener, not in a protocol message. The request carries
  `Authorization: Bearer <device credential>`, which the server checks
  as it checks a device that reconnects, since it has no other HTTP
  sign-in yet. A person uploads their own photo, and an admin anyone's.
  Any active device of the household may fetch it. The body is the
  image: JPEG, PNG or WebP, at most 2 MB. The
  file is kept in the server's data folder and its row in the table
  `person_photos`. The person's record says whether a photo exists, so
  that a client knows to fetch it.
- **The name** is set on the person's page, with `people.set_name`; a
  blank name clears it. It has at most 80 characters, on one line; the
  server refuses another. It is kept with the person, in the `people` table,
  and the person's record carries it. It is the name in the chip of a
  household device. See
  [speaker identification](../voice/speaker-identification.md).
- **The people read** is `people.household_read`, open to any signed-in
  device, household devices too. It is answered with `people.household {
  people: [{ person, name?, accent?, has_photo }] }`: every household
  member not removed. A client uses it to show a person's name, accent
  and photo or initial.
- **The accent** is one of the built-in ones or the person's own, a pair
  of colours. It is set per person, and wins over the household's. A
  device's own accent wins over the signed-in person's (decision 2101).
  See [settings](settings.md).
- **A person changes their own page.** An admin may change everything
  on another person's page. An admin alone changes a role.
- **Name, photo and accent are shown on household devices,** so they
  are readable by the whole household, unlike the rest of a person's
  data. They are kept in the household log, so that a household device,
  which follows only that log, has them. The rest of a person's data
  stays in the person's own log. See [data and sync](data-and-sync.md).

## Signing in

**There are no passwords.** To sign in, a person enters their email
address, the server sends a one-time code to it, and they enter that code.
Every sign-in code is stored in a database table until it is used or runs
out, the emailed codes and the codes an admin issues alike, so a restart
of the server does not lose one.
The short passcode for switching accounts on a computer is a separate,
local thing.

- **The server sends the codes through a mail account the admin enters**
  during first-run setup. A relay hosted by the project may come later; it
  is not built first, because abuse could get it blocked for everyone.
- **The mail account uses encryption by default.** Its settings have a
  switch with which an admin turns encryption off, for any mail server,
  not only one on the same machine.
- **Without internet no email arrives.** A person can then sign in a new
  device with a code an admin issues for them. Without one, they cannot
  sign in until the internet is back. Devices that are already signed in
  keep working.
- **Only an admin makes a sign-in code for a new device,** in the admin
  panel. A signed-in app never shows a code for another device.
- **A code an admin issues** is valid for 10
  minutes, like an emailed code. It replaces a pending emailed one for the
  same address. When a code is asked for by email while it still works,
  the mail holds that same code.
- **A code works on a new connection too,** an emailed one and one an
  admin issues. A phone may drop the connection while its person reads
  the mail. The 10 minutes and the wrong tries belong to the code,
  whatever connection it is entered on. How often a code may be asked for
  and tried is in [pairing](pairing.md#limits-on-codes).

## Devices

There are two kinds of device:

| Kind | Example | Used by |
|---|---|---|
| Household | A tablet in the kitchen in kiosk mode | Everyone |
| Personal | A desktop or a phone | One person |

- **One app for both.** When the app is installed, the person chooses to
  set it up as a personal device or as a household device. Each choice has
  its own sign-in flow.
- A personal device is paired to one person.
- **A household device is usually a tablet.** A phone and a desktop may
  be one too. See [pairing](pairing.md).
- **A device's kind cannot change** after it was set up. The device is
  set up again, since personal and household devices follow different
  logs.
- **Only an admin adds a household device.** A device announces itself to
  the server it finds on the network, or is set up with an invite the
  admin created: a code or a QR code that can be saved and passed on, for
  example in a group chat. See [pairing](pairing.md). The device does
  nothing until an admin approves it. For each invite the admin can set
  how many devices it may add, 1 at first, and how long it is valid,
  unlimited unless set. An admin can withdraw an invite at any time.
  The request to join reaches every admin as an approval in
  [Notifications](notifications-and-routing.md).
- **A new device is set up in five panes,** with the same design as the
  first-run setup, and a sixth on a person's own phone, computer or web app
  for recording their voice, which can be skipped. See
  [pairing](pairing.md#the-five-steps-of-setting-up-a-device).
- **The page of a device** holds its name, its room and its kind (an
  admin changes the name and the room, never the kind), its
  vibration on a phone, the size of the chat's text, and what it is
  signed in as. The other settings of a device are in
  [settings](settings.md).
- **Several accounts on one device.** A computer can hold more than one
  account. Each account has its own passcode of four to six digits. It is
  asked for when switching to that account, when the client starts, and
  when the computer is unlocked. A person may choose to keep their
  account unlocked, so that the passcode is not asked at each unlock;
  this is off by default. The accounts can be different people in
  one household, or one person's accounts on different servers.
  Several accounts come after the first release; until then a computer
  holds one account (decision 1620).
- **The account switch** shows the people as photos in their rings, and
  then asks for the passcode. The accounts offered are those signed in
  on that computer, taken from the people of the server, so that a photo
  and an accent are already there. The passcode is chosen on that
  computer and kept there as a hash, never sent to the server, so the
  switch works while home is out of reach.
- A personal device still receives household events, such as a "dinner is
  ready" broadcast.
- A personal device can be a direct target, such as a call to one person's
  phone.

## Ownership and sharing

- Everything belongs to one person or to the household.
- **Private by default.** Nothing is shared until its owner shares it.
- **Household things are shared by default.** A shopping list is one list
  for the whole household. Personal sources, such as email, stay private
  until shared.
- **Who connected a source decides which it is.** A source a person
  connects through their own account, such as their email or a chat
  service, is private to them. A source an admin connects for the
  household is a household thing.
- **These are household things, shared with everyone by default:** lists
  (such as a shopping list or the pantry), timers and alarms, household
  devices and assistants, and announcements.
- A share can be to named people or to the whole household.
- **A shared item appears in two places** for the person it is shared
  with: among their own items, marked with who shared it, and in a view
  that lists only what is shared with them.
- A person who is given a share can see it, and so can an assistant acting
  for that person.
- The owner shares one item or a whole source.
- **The owner of a list chooses per person what they may do:** look, or
  also change. Somebody who may change it adds, ticks, edits and removes
  its items. The owner alone renames, deletes and switches the kind of
  the list.
- **Only the owner shares a list and takes people off it.** Somebody it
  is shared with cannot pass it on.
- **Somebody a list is shared with may take it off their own lists.** That
  ends the share with them. The list stays as it is for its owner.
- **The assistant asks before it shares a list with somebody.** It is a
  personal approval: only the owner gives it, and never on a household
  device. See [approvals](approvals.md).

## Guests and unrecognised voices

What an unrecognised voice may do is configurable. As a starting point it
can do things that touch nobody's private data: set a timer, ask a
general question, ask for a joke, report a bug.

- **A voice that is not recognised carries on as a guest,** unless
  guests are not allowed. Guests can be switched off for the household
  or for one device, and either switch is enough. Where guests are not
  allowed the assistant says that it cannot help. Guests are allowed at
  first, for the household and for a new household device, since the
  default assistant starts as a guest assistant.
- **A guest cannot add pictures to a gallery,** and changes no setting
  by voice. See [settings](settings.md).
- **A wrong match is reported,** by touch or by voice, not corrected.
  The conversation carries on as a guest. See
  [speaker identification](../voice/speaker-identification.md).
- **A guest always talks to a device that is set up.** A browser that is not
  set up reaches no assistant (decision 2583). See
  [pairing](pairing.md#the-web-app).

This is done with **guest assistants**. "Guest" is a setting of an
assistant:

- A guest assistant answers anyone, recognised or not. For an
  unrecognised voice it has only guest-level tools. When it recognises
  the speaker, it acts with that person's permissions, so it can answer
  "what is my name?".
- An assistant that is not a guest assistant gives an unrecognised voice
  a short refusal.
- There can be several guest assistants, each with its own wake words and
  modules. Examples are a "Hey Home" assistant for the house, and one
  whose wake word is "report feedback" and whose only job is to take a
  bug report or a suggestion.
- Every new household assistant starts as a guest assistant (decision
  2818). An admin can turn that off.

See [assistants](../voice/assistants.md).

## Households and servers

- A household has one server.
- A second household means a second, separate server. Support for linking
  several servers is not needed for now.
- A person keeps things apart by having an account on each server, such as
  a personal account at home and a work account on a work server, and
  switching between them on the device.

## Removing a person

Removing a person is a soft deletion: their data is marked as removed. It
is never erased, and the person can always be restored. An admin has no
way to erase it from inside the system. Their voice is kept too, and is
not used while they are removed. See
[speaker identification](../voice/speaker-identification.md).

The open connections of the person's devices are closed at once, as for
a removed device. A spoken conversation of theirs on a household device
closes at once too. That device's connection is closed as well, which cuts
an answer that still runs, and it connects again by itself.

## Admin access

- An admin can read all data for now. Clipboard history is the
  exception: the admin panel has no screen for other people's. The person who deploys the system
  owns the box and the network.
- This is a server setting that can be tightened later.
- Admin access to other people's data is logged. Every admin read or
  change of another person's person record, devices, settings,
  assistants and photo writes an access-log entry. Household things and
  the admin's own things are not logged. A listing that shows several
  people's things writes one entry per other person shown, with the
  listing's message as `request_type`. `people.list` and
  `devices.revoke` are handled in the connection dispatch, outside the
  admin handlers, and are not yet logged. The person filter of the log
  matches the admin who acted and the person whose things were read.
  Entries are kept for 1 year. See
  [web admin](../clients/web-admin.md#the-access-log).
- **Only admins open the request timeline,** since it shows what everyone
  said to an assistant and what it answered. Reading another person's words
  there is logged like the other reads. See
  [web admin](../clients/web-admin.md#the-request-timeline).

## Who is acting

This is worked out in layers, cheapest first:

1. **Device ownership,** on personal devices.
2. **Speaker identification,** on household devices. It is a convenience,
   not security, because a voice can be recorded and replayed. See
   [speaker identification](../voice/speaker-identification.md).

There is no PIN and no confirmation on a phone as a third layer. A voice
that is not recognised with enough certainty is simply unrecognised. See
[summoning](../voice/summoning.md).

On a household device:

- **Unprompted, personal content is not spoken.** A notification says
  "Ian, you have a new email" and nothing more, unless that person has
  allowed the device to say more. See [email](email.md).
- **Personal information is spoken only when its owner asks for it by
  voice.** The person must have used the wake word and their voice must
  have been recognised. That shows they want the information then and
  there. Recognising someone is never a reason to start reading things
  out.
- **Nobody is tracked through the home.** The system knows a person is at
  a device only at the moment they use the wake word and their voice is
  recognised.

## Who may change what

| What | Who |
|---|---|
| The household's settings, roles, devices, galleries | An admin |
| A person's own page and their own devices | That person |
| A household tablet's volume, brightness, chat text size and how dark it gets | Anyone at the tablet |
| The rest of a household tablet's settings | An admin |

The first rules of the permission check:

- **An admin may do everything.**
- **A member may do everything with their own things,** and may read and
  change the household's things, except the household's settings,
  people, roles, devices and galleries, which only an admin changes.
  The household's assistants are the exception to the reading: a member
  does not see them, only their own (see the admin panel,
  [web admin](../clients/web-admin.md#signing-in-and-out)). The server
  also refuses a member the People list, the AI providers, Talking,
  Listening and AI command-line tool pages, Feedback and all logs. A member sees the
  galleries read-only, may add pictures to a wallpaper gallery for which
  an admin allows it, and may remove a picture they added themselves. A
  member changes no gallery
  and no one else's picture.
  A member creates only their own assistants and their own settings,
  with no cap on their own assistants, and no people, household devices,
  invites, galleries or household assistants. A member may delete their
  own assistants and remove their own devices, and not themselves, other
  people or household things. Removed things of their own are not shown
  to a member and only an admin restores them. A member may turn on any
  module for their own assistant. A member makes no sign-in code for a
  new device; only an admin does, in the admin panel. The server
  sends a member only what they may see, and leaves out the devices they
  have removed. The role comes from the server when the session starts,
  as a `role` in the session welcome message (`session.welcome`), added
  in a small protocol and server pull request that is merged first. A
  client may know it and shape what it shows from it, while the server
  stays the judge and refuses an action a person may not do, which the
  client shows as an error.
- **A guest,** who is no known person, may read and change the
  household's things that a member may, and nothing of a person's.
- **The area of a change comes from its kind.** The key of a record
  starts with the same word as the kind of its events, such as
  `list:…` with `list.item_added`, and that word is the permission area.
  The server refuses a change whose key and kind name different
  subjects.

Who may approve what an assistant asks is in
[approvals](approvals.md).

The settings model is in [settings](settings.md).

## Admin reads of private data

On a feature page of the admin panel an admin sees names and counts
only: for each person how many lists and entries they have, without a
title, and for each household list its name and the number of entries,
never an entry. The same rule holds for timers, email and the clipboard.
The request list is no feature page: it shows the words of everyone.

## Open questions

None at the moment.
