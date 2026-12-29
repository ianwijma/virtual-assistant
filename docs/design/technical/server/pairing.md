# Pairing

How a device finds the server and becomes one of its devices. Part of
[the server design](README.md).

Status: draft. The rules it builds on are in
[identity and sharing](identity-and-sharing.md).

## Finding the server

1. The server announces itself on the home network (mDNS, with the
   `mdns-sd` crate; the desktop uses the same crate, and Android and iOS
   use the system's own API). An app lists the servers it finds, by
   household name. On Android 17 the app asks once for access to the
   local network: when it opens, in the same question
   round as the microphone and notifications. After a refusal only the
   typed address is left, and it cannot connect at home either until the
   access is allowed in the system settings.
2. If none is found, the person types the server's address, or scans a QR
   code that holds it.
   On a guest network the app says that the Wi-Fi keeps devices apart.
3. A browser cannot search the network. The web app and the admin panel
   are opened by their address.

A QR code or an invite carries the server's address and the fingerprint
of its key, so the device knows it is talking to the right server. What
the key and its fingerprint are is in
[networking](networking.md#certificates).

The mDNS service is `_heem._tcp`. Its record holds the household's name,
the fingerprint of the server's key and the protocol version, as `v`,
the protocol major. Discovery compares `v` with the app's own major, as
`session.hello` does: a server whose major differs is listed dimmed and
cannot be chosen, with the note "Needs an update". A record with no `v`,
or a `v` that is not a number, is listed as normal and can be chosen;
the connection start (`session.hello`) checks the version. Until the
household is named in the set-up, the server calls it "Heem"; that name
shows in the welcome and in the list of servers an app finds.

## The five steps of setting up a device

Every client sets up a new device with the same five panes, as the
first-run setup of the server does, in the density of that device. A
sixth pane follows on a person's own phone, computer or web app, for recording
their voice, which can be skipped. See
[the admin panel](../../visual/admin-panel.md).

1. **A welcome,** where the language is chosen. A household tablet's
   welcome has no language choice: the tablet takes the household's
   language, chosen at the first set-up.
2. **Finding the home server,** as above.
3. **Personal or household.** Household is offered on every device: a
   tablet, a phone and a desktop.
4. **Signing in,** with an email address and a code in six boxes, or with
   an invite code.
5. **The last pane:** the device's name, its room and, except on the
   desktop, the microphone.

**The sixth pane,** only on a person's own phone, computer or web app, is
where they record their voice or choose "Not now". It is left out when the
server already has their voice. It is not on a household device. See
[voice enrolment](../../visual/voice-enrolment.md#where-it-is).

- **A pairing code is six digits** and lasts 10 minutes. How often one may
  be asked for and tried is under
  [limits on codes](#limits-on-codes). An invite code uses the same six
  boxes.
- **A code is shown only while it can still be claimed.** A sign-in code
  or invite code that is claimed, or has run out, is shown nowhere.
- **A household device waits for approval after the last pane,** so that
  the admin sees its name and its room when they approve.
- **A code that is refused or has run out** shakes and says why in one
  line. It offers to ask an admin for a new one, which is a code an admin
  issues.
- **A sign-in code also confirms leaving kiosk mode on a household
  tablet.** The tablet asks for no email address: the server mails the
  code to every admin of the household, and checks it in a message of its
  own. It has a limit of its own: five wrong admin codes block the tablet
  for 10 minutes. See
  [household tablet](../clients/household-tablet.md#what-it-is).
  The same check stands behind the row "For an admin" in the tablet's
  settings. See
  [reset and sign out](../clients/household-tablet.md#reset-and-sign-out).
- The flows below say what happens behind these panes.

On the desktop:

- **The room is a typed field with suggestions** of the existing rooms
  as the person types, so that devices in one room are grouped. A new
  room can be typed and is added. The suggestions come from the server's
  rooms list (`rooms.list`, see [the messages](#the-messages)).
  Continue is on at once. The suggestions fill in when the server's
  answer arrives, and a typed room is matched against the server's
  rooms when the device registers. When Continue is pressed before the
  list has arrived, registering waits for it at most 10 seconds, asking
  the server once more. If no list comes, the pane shows "Could not get
  the household's rooms. Try again." and nothing is registered.
- **The search for servers keeps running while the server step is
  open.** Servers appear in the list as they are found and disappear
  when they go away. There is no fixed search time and no "Search again"
  button. While no server is found yet, the step shows "Looking for
  servers" with a loader. The "Type the address" link is there from the
  start. When the chosen server goes away, it leaves the list, the
  choice is cleared, and Continue turns off until a server is chosen
  again or an address is typed. A typed address is kept.
- **The address is checked on the server step.** Continue waits until the
  server has answered as a Heem server; only then does the next pane open.
  When it does not, the set-up stays on the step and the reason shows under
  the field, in red: the address is not written right, nothing answers,
  what answers is not a Heem server, its key is another one, or one of the
  two needs an update. For a server chosen from the list the reason shows
  under the list.
- **A pasted web address is accepted.** `https://192.168.1.20/` becomes
  `192.168.1.20`. The field says what it takes: a name or an IP address,
  with the port only when it is not 443.
- **A server this app cannot work with is still listed,** but dimmed
  and not choosable, with the note "Needs an update" (the UI's `Chip`,
  label style; the row in the disabled text colour). "Cannot work with"
  is the rule of `session.hello`: the protocol majors differ, the
  server's being the `v` of its record. Only a record with a readable
  `v` that the rule rejects is marked so. A record with no `v`, or a `v`
  that is not a number, is listed as normal and can be chosen; the
  connection start (`session.hello`) checks the version.
- **There is no microphone toggle.** The device checks for a microphone
  when a person starts talking to the assistant. See
  [the desktop client](../clients/desktop.md#the-set-up-and-chat-window).
- **The words of panes 2, 4 and 5** are those that are built, until a
  design thread approves others.
- **The set-up scans no QR code.**
- **The invite code in the set-up comes later,** not in the first
  desktop build.
- **There is no "I have no code" link** for now.

## A personal device

1. The app finds the server and shows its name. It remembers the server's
   key from now on.
2. The person enters their email address.
3. The server emails a one-time code. The person enters it, and the
   server answers that it is accepted.
4. The device registers with its name, room and
   [capabilities](protocol.md).
5. The server gives the device its own credential. The device keeps it in
   the operating system's secure storage. The server keeps only a hash.
   Sync starts.

Steps 2 and 3 can be replaced by a code an admin issues for the new
device in the admin panel. It also works without internet. Like an
emailed code, it is accepted only after `signin.email` on the same
connection. Only an admin makes such a code: a signed-in app never shows
a code for another device.

They can also be replaced by signing in with Google, once an admin has set
that up. See [signing in with Google](google-sign-in.md).

## A household device

It follows the personal flow as closely as it can. The difference is that
it ends by waiting for an admin's approval.

1. The app finds the server on the home network and shows its name, as
   for a personal device.
2. The person chooses "household device" and goes through the panes up
   to the last, which gives the device its name and room. The device
   then announces itself to the server with its name, room and
   capabilities: "I am here".
3. Its state is "waiting for approval", and it can do nothing yet.
4. Every admin is notified. One of them approves it in the admin panel,
   and can then name its room and assign assistants to it.
5. The server gives the device its credential, as for a personal device.

Waiting lasts until an admin decides:

- **The request is stored until an admin approves or refuses it,** or the
  device takes it back, also through a lost connection and a restart of
  the server. A device that loses the connection announces itself again
  when it is back, and takes over its own request.
- **Stored requests have no time limit and no limit on their number.**
- **A secret waiting token shows which request is the device's own.**
  The server gives it to the device with `signin.waiting`. The device
  keeps it and sends it with `signin.register` when it announces itself
  again. The server keeps only the token's hash. An announcement without
  the token, or with one the server does not know, is a new request. The web
  app keeps the token, the name and the room in the table
  `waiting_household_registration` of the device store, so it also waits on
  after a restart. The row goes when the sign-in is kept.
- **Approval is granted on the device's connection:** the server sends
  `signin.granted` to the waiting device. An admin can approve a request
  while its device is away; the device is then granted as soon as it
  announces itself again.
- **An approved request is kept until the device has its credential:** it
  goes at the device's first `session.hello` with it, or when the device is
  removed, and until then the token is granted again, with a fresh
  credential.
- **An invite is counted as used when the device is approved,** not when
  it is entered.
- **"Reject" on a waiting device in the admin panel sends
  `devices.revoke`.**
- **A device that an admin does not approve** is told with
  `signin.refused` and the reason `not_approved`, and its connection is
  closed.
- **A rejection is remembered** (decision 2664). The request stays, in no
  list and using no invite, so a device that was away is told the same
  when it announces itself again with its token, and then the request goes.
  One that nobody comes back for goes after 90 days.
- **"Start over" takes the request back** (decision 2665): the device sends
  `signin.withdraw` with its waiting token, and the request goes from the
  admin's list. When it was approved meanwhile, the device that was
  registered for it is removed too, and the invite gets its use back. The
  device offers it only while home can be reached, and forgets its token only
  once home has answered `signin.withdrawn`. Until then it goes on waiting.

An invite, as a code or a QR code, is the other way to do steps 1 and 2.
It carries the server's address, so it also works when the server is not
found on the network. Approval is needed either way.

An admin can switch off announcing without an invite, so that only
invited devices can ask to join. That suits a network with strangers on
it.

## Limits on codes

Somebody on the network must not be able to guess a code, and must not be
able to shut the owner out by trying. So most counts are kept per place.

**A place** is an IPv4 address, or an IPv6 network of 64 bits, as one
computer has many addresses in it. All computers in one home can share
such an IPv6 network, and so be one place. Behind a proxy everyone is one
place: the server does not believe a header that names another address,
since anybody can send one.

| What | From one place | From everywhere together |
|---|---|---|
| Codes asked for one email address | 10 an hour | 30 an hour |
| Codes asked for any address | 40 an hour | No limit |
| Wrong tries for one email address | 5 in 10 minutes | 10 for one code, then it is cancelled |
| Wrong codes in all, invite codes too | 10 in 10 minutes | No limit |
| Wrong invite codes | Counted in the row above | 100 an hour |

- **Past a limit the answer is `signin.refused` with `too_many_tries`,**
  also for the right code. Known and unknown addresses are counted alike,
  so the answer tells nothing about an address.
- **Asking again mails the same code** while it works, good for 10 minutes
  again and with its wrong tries kept. So nobody cancels a code by asking
  for another. This holds for a code an admin issued too.
- **What is never limited:** a device that is signed in, and the one-time
  link that opens the admin panel from a signed-in device. Its secret is
  too long to guess. A household device can always ask to join without an
  invite. So an owner with one signed-in device always has a way in.
- **The counts per place are kept in memory and forgotten on restart.** A
  restart gives a fresh allowance, which nobody on the network can cause.
  How often one code was tried in all is stored with the code.

## The web app

The [web app](../clients/web-voice.md) is the phone and tablet app in a
browser, and it is set up like any other device.

1. The page is opened by its address. A browser that is not set up shows
   the same choice screen as other devices: personal or household.
2. Personal follows steps 2 to 5 of a personal device, with a code or with
   Google. The credential is
   kept in the browser's storage, and so is how the page was set up. It
   can be reset from the page. If the browser's data is cleared, the
   page is set up again with a code, like any device that lost its
   credential.
3. Household follows steps 2 to 5 of a household device, or uses an
   invite that is typed in.
   The server keeps the form with the request that waits, so a page that is
   closed when an admin approves it still gets the right form.
4. **A browser is always set up first** (decision 2583). Until then it
   reaches no assistant, also not a guest assistant.
5. **No web app is set up before the household's address is fixed** in the
   first set-up of the server. Until then the server tells a browser that is
   not signed in so, also when the first admin already exists. See
   [the set-up messages](protocol.md#the-set-up-messages).

## Removing a device

- A person can remove their own devices. An admin can remove any device.
- A household tablet can remove itself, and no other device, for 5
  minutes after an admin's code was accepted on its connection, on that
  connection only. See
  [reset and sign out](../clients/household-tablet.md#reset-and-sign-out).
  While home cannot be reached, a reset clears the tablet without asking
  the server, and the record stays until an admin removes it.
- Removing a device cancels its credential at once. The device returns to
  its first-run screen the next time it connects.
- **Until someone pairs it again, a removed device behaves as not signed
  in,** also after a restart without home. The main window shows the
  set-up, the launcher and the cards hold nothing of the last person, and
  nothing rings. The data stays hidden on the device. This starts when
  home has told the device that it does not know it any more.
- **When another person pairs a device that still holds someone's data,**
  everything of the first person is cleared before anything is sent or
  shown, in the way of [Sign out](settings.md#reset), with a restart of
  the app. Only the new sign-in and the addresses of that home stay, with
  what a Sign out keeps on a computer. After the restart the set-up goes
  on with the step for recording a voice, where a person's own device has
  one, and then opens the main screens. While the app waits for home before
  that step, it says "Connecting to your home". When home stays away for 15
  seconds the main screens open, and the step comes at the next start. The
  same clearing goes for a change between a person's device and a household
  device, and when the device does not know whose it was. A browser clears
  its copy at once instead, stores only the new sign-in, and then loads the
  page anew.
- **A device that does not surely know whose it is shows nothing** of what
  it holds, until home has said who it belongs to.
- **While a device is pairing, only the messages of pairing go out,** until
  it knows that the new sign-in belongs to the same person. Nothing that
  waited on the device can go out under another name.
- **When the same person pairs it again,** everything stays, and what
  waited is sent.
- **The device remembers who used it last** in the table
  `signed_in_person`, with the columns `id`, `person_id` and
  `home_removed_device` (1 after home has removed the device, else 0).

## The messages

Signing in a device uses these messages, in the envelope of
[the protocol](protocol.md#the-envelope).

- The device sends `signin.email`, and the server answers
  `signin.code_sent`, whether the address is known or not.
- The device sends `signin.code` with the address and the six digits, or
  `signin.invite` with an invite code.
- It then sends `signin.register` with the kind of device, its name, its
  room and its capabilities. For a household device this is its
  announcement. A household device that announces itself again also
  sends its waiting token. The app also says its form there: phone,
  tablet or desktop. The web app says that it is the web app, whatever it
  runs on, so it is never taken for a person's phone: by its form or by its
  capability `web_app`, and either way it is kept as the web app. The admin panel says
  that it is the admin panel, so it is never taken for a phone or for a
  device that holds timers. The server keeps it with the device, so it knows
  which device is a person's phone (see
  [notifications and routing](notifications-and-routing.md)). The
  package "Device form at sign-in" builds it.
- The server answers a correct code or invite with `signin.accepted`,
  so the code boxes can show success before the last pane. Any other code
  is answered with `signin.refused` and the reason. An accepted invite is
  not used up yet: a use is counted when an admin approves the device, so
  a device whose connection drops before the last pane sends the same
  invite again.
- A device that waits sends `signin.withdraw` with its `waiting_token` to
  take its request back, before or after a sign-in, on any connection. The
  server answers `signin.withdrawn`, also for a token it does not know.
- For the room's suggestions the device sends `rooms.list`, and the
  server answers `rooms.listed` with the household's rooms, each with
  its key and its name. The household's rooms are rows of a `rooms`
  table, so a room can exist with no device, and the link from a device
  to its room is a row of `device_rooms`. `rooms.list` answers
  `rooms.listed` with `rooms: [{room, room_name}]`. `signin.register`
  finds or makes the room by its name. An admin or the owner of a
  personal device sets a device's room with `devices.set_room {device,
  room_name?}` (a missing name clears it), answered by `devices.done`.
  An admin alone renames a room with `rooms.rename` and removes one with
  `rooms.remove`. A room that still has devices cannot be removed: the
  admin moves the devices first, and `rooms.remove` is refused
  (`admin.refused`, `invalid_value`). Renaming to a name another room has
  is refused the same way. The message is added to the protocol in a small pull
  request of its own. A device whose code or invite was accepted may ask
  before it registers, and so may any signed-in device. A device that
  is not yet registered reads the list only once its code or invite is
  accepted, so a stranger on the network does not see the household's
  room names. The server checks an invite again at each `rooms.list`: when
  it has expired or an admin has withdrawn it, the answer is
  `permission.denied`. A one-time code is not checked again, as it is
  used up when accepted.
- The server answers `signin.register` with one of:
  - `signin.granted`, with the credential, the device, the person and
    the person's `role` (`admin` or `member`), as on the welcome. A
    household device has no person, so its grant carries no role;
  - `signin.waiting`, while an admin has not approved the device, with
    the waiting token;
  - `signin.refused`, with the reason: wrong, expired, too many tries,
    `not_approved` or `setup_not_finished`. The last one answers a web
    app until the [first set-up](protocol.md#the-set-up-messages) is
    finished, and nothing is stored or used up.

What an admin sends to invite a person, to approve or remove a device
and to make an invite:

- `people.invite`, answered by `people.invited`.
- `devices.list_waiting`, answered by `devices.waiting_list`.
- `devices.approve`, `devices.revoke` and `devices.invite_withdraw`,
  each answered by `devices.done`.
- `devices.invite_create`, answered by `devices.invite_created`, with
  the code and the fingerprint of the server's key.
- `devices.invite_list`, answered by `devices.invites`: every invite that
  still works, with its code, how many devices it may add, how many it
  has added, until when it is valid and who made it. Only an admin may
  ask. An admin withdraws an invite from this list.
- A message that the sender may not send is answered by
  `permission.denied` with the reason. A message that names a device, a
  person or an invite that does not exist is answered the same way. One
  exception: once the server has an admin, a `setup.*` message from
  someone who may not send it is answered `setup.refused` with
  `already_set_up`.

## Verified and assumed

Assumed, needing a build to confirm: how often finding the server fails in
real homes.

## Open questions

- The owner chose 10 codes an hour for one email address from one place,
  and 30 from everywhere. How many may one place ask for in all, and how
  many wrong invite codes may everyone together try?
  Reading: 40 codes an hour from one place, so a family behind one address
  fits, and 100 wrong invite codes an hour. (To confirm.)
