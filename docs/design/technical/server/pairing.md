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
- **A household device waits for approval before the last pane** (decision
  2829). Only an approved device may see the household's devices and rooms,
  to choose its name and its room.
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
- **A household desktop joins as every household device does** (decision
  2864): "Ask an admin", or "I have an invite code".
- **There is no "I have no code" link** for now.

## Choosing an existing device

A device that is set up again, such as a web app that was deleted from the
Home Screen, can take its old place (decision 2827). This holds for every
client.

- **The name field of the last pane is a search.** Touching it opens a list
  of the existing devices, and typing makes the list shorter. It searches by
  name only.
- **It offers what fits the set-up** (decision 2828): a personal device gets
  the person's own personal devices, never those of somebody else. A
  household device gets the household devices. Every form is offered, also the
  person's own admin panels (decision 2860). A browser whose admin panel was
  taken gets a new device at its next sign-in.
- **Each device shows** its icon, its name, its room, the date it was added
  and a dot that says whether it is online (decision 2830).
- **The last line is "Create new device"** with the typed name (decision
  2834). A person always chooses a line: Continue stays off until then.
  Changing the text takes the choice back. Nothing is saved before Continue.
- **Choosing an existing device fills in its room,** which can be changed.
- **When it is online, the set-up asks first** (decision 2832): "Use iPhone
  here? iPhone is online now. It is signed out there, and this device takes
  its place.", with "Cancel" and "Use it here". It asks this also when the
  device came online only after the list was read.
- **The device gets everything of the one it replaces** (decision 2835): its
  key in the database stays the same, so its settings, room, assistants and
  alarms stay. Its form and its capabilities become those of the new one. The
  old credential stops working at once, and its connection is closed.
- **The server checks the choice again** when the device registers: it exists,
  is not removed, is of the same kind and belongs to the same person. Else the
  answer is `signin.refused` with `device_not_available`, and the pane asks
  to choose again.
- **Sign out and Reset of a personal device keep it in the list,** without a
  sign-in, so that it can be chosen later (decision 2859). It goes when
  somebody removes it. A household device that is reset is removed.

### A browser is known again

- **Every page that signs in from a browser sends the key of that browser**
  (decision 2866): the admin panel, the web app and any later one. The browser
  makes one random key for the home and keeps it in its lasting storage, also
  after a sign-out and a reset. The server keeps only its hash, in the table
  `browser_devices`, with the device.
- **The key is no sign-in.** It counts only after a sign-in of the same person,
  or for an approved request of a household device. Another person in that
  browser does not see whose device it was.
- **One browser is one device per kind of page and per person.** Its admin
  panel and its web app are two devices.
- **The web app fills in the device it was** in the name field, with its room, as
  the chosen one. The person taps Continue, or chooses another line. Nothing
  is filled in over what somebody typed. When that device is online, the
  question comes at Continue. The page reads the list again at Continue, and
  asks to choose again when another browser became that device meanwhile.
- **The admin panel has no name step,** so it is the same device by itself. See
  [signing in and out](../clients/web-admin.md#signing-in-and-out).
- **A browser that is set up as another device is that one from then on.** A
  browser that cleared its storage is not known, and its device is found by
  its name.

## What is not signed in

- **A device is saved only once it is signed in and set up** (decision 2826).
- **The pages and apps that are open without a sign-in** are in a list of
  their own, "Not signed in", folded, below the devices. It shows what each is
  and since when it is open. Only an admin sees it.
- **That list is not saved** (decision 2858). The server reads it from its open connections,
  so one goes when it is closed or signs in. A stranger on the network cannot
  fill the database with it. A device that waits for approval is not in it: it
  is in the list of those.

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
an admin approves it, in place of a person who signs in.

1. The app finds the server on the home network and shows its name, as
   for a personal device.
2. The person chooses "household device". The device then announces itself to
   the server with its form and its capabilities: "I am here".
3. Its state is "waiting for approval", and it can do nothing yet. It shows a
   number of two digits, and the admin panel shows the same number with the
   request (decision 2831). No two requests that wait have the same number,
   while there are fewer than 90.
4. Every admin is notified. One of them compares the number and approves it in
   the admin panel.
5. The device goes on to the last pane, for its name and its room. It may now
   read the household devices and the rooms.
6. At Continue it registers, and the server gives it its credential, as for a
   personal device. Only now is it in the list of devices (decision 2836).

Waiting lasts until an admin decides:

- **The request is stored until an admin approves or refuses it,** or the
  device takes it back, also through a lost connection and a restart of
  the server. A device that loses the connection announces itself again
  when it is back, and takes over its own request.
- **Stored requests have no time limit and no limit on their number.**
- **A secret waiting token shows which request is the device's own.**
  The server gives it to the device with `signin.waiting`. The device
  keeps it and sends it with `signin.ask_to_join` when it announces itself
  again. The server keeps only the token's hash. An announcement without
  the token, or with one the server does not know, is a new request. The web
  app keeps the token in the table `waiting_household_registration` of the
  device store, so it also waits on after a restart. The row goes when the
  sign-in is kept.
- **Approval is told on the device's connection:** the server sends
  `signin.approved` to the waiting device. An admin can approve a request
  while its device is away; the device is then told as soon as it
  announces itself again, and goes on at the name step.
- **An approved request is kept until the device has its credential:** it
  goes at the device's first `session.hello` with it, or when the device is
  removed. Until then the device may register again with the token, and gets a
  fresh credential for the same device.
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
  admin's list. When it was approved meanwhile, the invite gets its use back,
  and a new device that was registered for it is removed too. An existing
  device whose place it took stays, without a sign-in. The name step of an
  approved device has it too, in place of "Back" (decision 2863). The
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
- A household device sends `signin.ask_to_join` with its form and its
  capabilities, and with its waiting token when it announces itself again.
  The server answers `signin.waiting` with the waiting token and the
  `match_number`, or `signin.approved` once an admin has approved it.
- A device whose code was accepted, or that was approved, asks
  `signin.devices_list`, a browser with its `browser_key`. The server answers
  `signin.devices` with the devices it may take the place of, each with its
  key, name, room, form, when it was registered and whether it is connected.
  `is_this_browser` marks those that the browser was. Before that the answer
  is `permission.denied`.
- It then sends `signin.register` with the kind of device, its name, its
  room and its capabilities. `existing_device` names the device whose place it
  takes, and `confirms_online_device` says that the person agreed to take it
  while it is online. A household device also sends its waiting token. A page in
  a browser sends its `browser_key`. The app also says its form there: phone,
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
  request of its own. A device whose code was accepted, or that an admin
  approved, may ask before it registers, and so may any signed-in device. So a
  stranger on the network does not see the household's room names, also not
  with an invite that no admin has approved yet.
- The server answers `signin.register` with one of:
  - `signin.granted`, with the credential, the device, the person and
    the person's `role` (`admin` or `member`), as on the welcome. A
    household device has no person, so its grant carries no role;
  - `signin.refused`, with the reason: wrong, expired, too many tries,
    `not_approved`, `device_not_available`, `device_is_online` (the chosen
    device is online and nobody confirmed it) or `setup_not_finished`. The last
    one also answers `signin.ask_to_join`. It answers a web
    app until the [first set-up](protocol.md#the-set-up-messages) is
    finished, and nothing is stored or used up.

What an admin sends to invite a person, to approve or remove a device
and to make an invite:

- `people.invite`, answered by `people.invited`.
- `devices.list_waiting`, answered by `devices.waiting_list`: each request
  with its form, its `match_number` and when it was made.
- `devices.list_not_signed_in`, answered by `devices.not_signed_in`: what is
  open without a sign-in, each with its form, when it is known, and since when
  it is connected.
- `devices.revoke` with `keeps_device` only ends the sign-in of a personal
  device. Sign out and Reset send it so.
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
