# Protocol

How devices and the server talk. Part of [the server design](README.md).

Status: draft. The first messages are designed; the set grows while we build.

## Design

- Every device holds one WebSocket connection to the server.
- Message types live in the `protocol` crate, which every Rust binary
  imports. The TypeScript UI gets them generated from Rust.
- **There is one message interface to the server,** used by every client
  and by the admin panel. There is no separate interface for admins.
  Being an admin is a permission of the signed-in person, not another way
  in.
- **The server checks every message against what the sender may do,** the
  person and the device together. A client cannot reach what its person is
  not allowed, whatever the client shows. A client hides or greys out what
  is not allowed as a courtesy only; the check is the server's. See
  [identity and sharing](identity-and-sharing.md).
- **A message the sender may not send** is answered by
  `permission.denied`, with the reason. So is a message that names a
  device, a person or an invite that does not exist. One exception: once
  the server has an admin, a `setup.*` message from someone who may not
  send it is answered `setup.refused` with `already_set_up`.
- A device acts as a node of the server:
  - it **sends events up**, such as a copied item or a desktop
    notification;
  - it **offers abilities down**, such as showing a screen, controlling
    windows or playing media.
- A plain command is preferred over a described screen when the device has
  a native way to do the job. "Play this URL" is a command. See
  [A2UI](../a2ui.md).

## Device capabilities

The server keeps a record of what each device can do.

- A device states its capabilities when it is registered, and again
  whenever it is updated or they change.
- Examples: it has a screen, it can draw A2UI and which catalog it
  supports, it shows the assistant's character, it has a microphone, it has a
  speaker, it can play media, it
  can control windows.
- The capabilities of the device in use are sent to the AI model with a
  request, so the reply fits the device. For example, the model composes
  an [A2UI](../a2ui.md) screen only when the device can draw one, and
  otherwise answers in words to be spoken.
- The server uses the same record to decide what it may send to a device,
  such as a command or a notification with actions. The figure of each
  assistant (`figure_files.assistant_figures`) is the exception: it is
  sent to every device, whether or not it shows the character.
- A device needs a screen or voice to be used with an assistant. One with
  neither cannot be interacted with.

## Pairing

See [pairing](pairing.md).

## The messages

One WebSocket connection per device carries everything. Control
messages are JSON text, which is easy to read while the system is young.
Audio travels on the same connection as binary frames.

| Group | From device to server | From server to device |
|---|---|---|
| Session | Hello, with protocol version, device and capabilities | Welcome, or "update needed" |
| Sync | Events from the outbox, among them changed settings; how far it has read | New events, among them changed settings; confirmation of received events |
| Notifications | A local notification; an action on a notification: open, acknowledge, reply, snooze with a time, delete, a move to another section, seen; the answer to an approval or a question | A notification to show or speak; a change of its section, snooze or seen state; an approval or a question from an assistant |
| Commands | The result of a command | A command to carry out, such as "play this" or "open this" |
| Voice | A wake word report with how well it was heard; audio; "stopped talking"; typed text to the assistant; push-to-talk pressed, released or cancelled; the playback position and whether playback has stopped, `voice.played`; a report that the voice match is wrong; mute | The device's new state; speech audio; tag events; who was recognised; the text of what was heard and of what the assistant says, as it goes; that the conversation is closing, and that it has closed; that it is muted |
| Screens | What the person did on a described screen | A screen to show; new data for it |
| Set-up | The mail account; the household's name | That set-up is needed; saved or refused |
| Sign-in | Email address, code, invite | Code accepted; credential; "waiting for approval" |
| Glance bars | | The glance bars of a household device with an idle screen, with the time each applies to |
| Health | Ping | Pong |

Every command carries a number, and its result carries the same number.

### The envelope

Every control message travels in the same envelope, one JSON object
with four fields:

```json
{"type":"session.hello","id":7,"re":3,"body":{}}
```

| Field | Holds |
|---|---|
| `type` | The message's name: the group and the message, with a dot between, such as `session.hello` |
| `id` | A number the sender counts up on its connection |
| `re` | The `id` of the message this one answers. Left out when it answers none. A command's result carries the command's number here |
| `body` | The message's own fields |

- A message of an unknown `type` is ignored, and so is an unknown field.
- Each message is a Rust type that names its own `type`. There is no
  central list, so every area adds its messages in its own file.
- The message interface between a UI and the core uses the same
  envelope.

### Keeping the connection alive

- A device sends a ping every 15 seconds. A ping with no answer within
  30 seconds counts as a lost connection.
- Each dial, and each write to the socket, may take at most 10 seconds.

### The session messages

- `session.hello` carries the protocol version as a major and a minor
  number, the app's own version, the device's credential, its
  capabilities and the time zone it is in now (`time_zone`, left out when
  it cannot tell). The server keeps that zone in memory. Discovery applies
  the same major-version rule to the `v` of the mDNS record, when it is
  readable: see
  [pairing](pairing.md#finding-the-server). A record with no `v`, or a
  `v` that is not a number, is listed as normal, and `session.hello`
  checks the version.
- The credential travels inside the hello, since a browser cannot add a
  header to a WebSocket. A device that is not paired sends no credential.
- `session.welcome` carries the server's protocol version and own
  version, the household's name, and the device and the person the
  connection belongs to.
- The welcome also carries the person's `role`, `admin` or `member`,
  read when the session starts. It is absent when there is no person, as
  on a household device. A client may use it to shape what it shows; the
  server still checks every request.
- "Update needed" is `session.update_needed` and says which side is
  behind, the app or the server.
- A change of capabilities during a connection is a message of its own,
  `session.capabilities`. The record is described under
  [the list of capabilities](#the-capability-record-on-the-wire).
- The web app says `web_app` in its capabilities. A web app works on one
  connection (decision 2580): when one signs in, with its credential or by
  taking over its waiting request, the server ends the older connections
  of that device before it takes the new one. When an older one has not
  ended after 5 seconds, the server closes the new one, which tries again.
- `assistants.assigned` tells a device which assistants it has. It
  carries a list of `{ assistant, name, wake_phrases }`, with no
  character field for now. `wake_phrases` lists the phrases that wake
  the assistant, in order, each as `{ spellings }`: the phrase as the
  household typed it first, then its other spellings. The server sends
  it after `signin.granted`, after a household device is approved, and
  after `session.welcome` for a hello with a valid credential. When an
  assistant's wake phrases change, the server sends it again to the
  connected devices of that assistant.

- `session.page_location { location }`: the page tells its own core where
  the page is, for example the step of the first set-up. It stays between
  the page and its core and is not sent to the server.
- `session.forget_sign_in`: the page tells its own core to clear the
  stored sign-in. It stays between the page and its core.
- `people.list` and `people.listed`: the admin panel asks for the people
  of the household, and the server answers with them.

### Typed text and the reply

- `voice.typed` carries the text and names the assistant.
- The server sends the text of the conversation as `voice.text`: a
  numbered line, who it is from (heard, typed or the assistant), the next
  piece of text to add, and a mark when the line is complete. The
  numbers count on within one conversation: the first typed line is 1,
  the assistant's answer 2, the next turn 3 and 4. A new conversation
  starts at 1 again. Every line names its assistant (`assistant`): the
  one that speaks, or that was spoken or typed to. A device that shows
  another one leaves the line out.
- **A typed turn that fails** shows as one fixed short sentence from the
  assistant as its line, "Sorry, something went wrong.", and the device
  goes back to idle. This holds when the assistant is unknown or not on
  this device, when no provider is set up, and when the provider gives
  an error. The real cause goes to the server's log. A guest who types
  to an assistant that does not serve guests gets the state "refusing",
  the line "Sorry, I only help people who live here.", and then idle.
  Someone of the household who types to another person's assistant that
  is not shared gets the same states and the line "Sorry, this assistant
  is not shared with you." When part of the answer was already shown, the
  failure sentence is added to the end of that line, after a space. A
  turn that ends without any words counts as failed.
- A streamed reply is one line that grows piece by piece. The typed line
  comes back the same way, so that every device shows it.
- `voice.state` carries the state of the device with the flags muted,
  and a notification arrived.
- `voice.closed` says the conversation has closed. It is sent however the
  conversation closes: by a long silence, by a goodbye, two minutes after
  the last message of a typed one, or with End. The device then counts as
  idle: after End no `voice.state` follows.
- **A call has three messages from the device:** `call.start`, which names
  the assistant, `call.mute`, with `muted` true or false, and `call.end`.
  The server answers with `voice.state`, `voice.text` and `voice.closed`.
  `call.end` sends `voice.closed`. The `voice.closed` that ends a call
  answers (`re`) the `call.start` of that call, so the device knows which
  call is over. One without it ends no call, as when a typed conversation
  ends during the call. A `call.start` on a server that has no voice is
  answered with `permission.denied`.
- **A call takes over a held push-to-talk key.** Letting go during the
  call changes nothing. A key still held when the call ends counts as
  pressed again.
- **Push-to-talk has one message from the device:** `voice.push_to_talk`,
  with `change` set to `pressed`, `released` or `cancelled`. It is sent in
  order with the microphone frames, on the same connection, so the
  request is the sound between the pressed and the released. It names no
  assistant. It has no reply of its own.
- A device is in one conversation at a time. `voice.text` does not name it.
- **A person's kept conversations have messages of their own,** and only
  the person's own devices get them. A household device is denied, also
  while it recognises somebody, and so is a guest.
  - `conversations.list` gives the person's own, newest first, with the
    assistant, the first words and when something was last said. They come
    in pages of 30; `after` names the last one of the page before. One
    whose assistant was removed, or does not answer the person on this
    device any more, has `can_go_on` false: it can only be read, and words
    for it are denied with that reason.
  - `conversations.read` gives the lines of one as the person saw them, in
    pages of 50, the newest page first; `before_line` asks for earlier
    ones. The numbers are those of `voice.text`.
  - Another person's conversation is refused with the same words as one
    that does not exist.
- **Typed words can choose their conversation:** `voice.typed` has
  `conversation`, which is `new`, or `kept` with an id. The words then go
  on in an old conversation however long ago it ended, or start a new one
  while another goes on. The choice travels with the words, so the server
  keeps none. The server names the conversation in a
  `conversations.entered` before the lines, and sends `voice.closed` first
  when the device showed another one. It answers the words (`re`), so an app
  with several windows knows which words went there; every window hears it.
- **Words that are not taken are denied,** also when too many wait already,
  so the device can give them back to the person.
- **Without a choice the words go into the conversation the device shows,**
  while that one goes on, also when another device of the person started a
  newer one. Otherwise they go into the person's newest one that goes on, or
  a new one. The device is told in the same way when that is not the one it
  showed.
- A device is not told that a tool is called: it sees the reply, and the
  tool's effect through sync. A person who has the advanced mode on is
  the exception: the server names the tools that were used, for the
  advanced line of the conversation.
- **`voice.tools_used` names them.** It follows the last words of an
  answer and belongs to the assistant's newest line. It carries
  `screen_composed` and `tool_names`: the exact names of the other tools
  that did their work, such as `timers.set_timer`, each once, also when
  the answer then failed. It goes to the person's own devices, and to a
  household device while it recognises that person. A guest never gets
  it. An answer that used no tool has none. The names are
  not kept: a device holds them as long as it holds the words. When the
  mode is switched off, the person's own devices take the lines away at
  once.

### Playback position and stopping speech

- **A binary audio message carries only the samples,** little-endian
  16-bit, one 20 ms frame per message, with no header: 640 bytes at
  16 kHz from a microphone, and 960 bytes at 24 kHz of speech. Places in
  an answer count its samples of speech. A device sends
  one microphone stream. The server tells the clauses of its speech apart
  by counting samples against the playback position, so speech needs no
  clause number.
- **`voice.speech_clause` names each clause of an answer,** just before
  its first sound: `clause_text`, and `clause_start_sample`, counted from
  the start of the answer. The captions of a call use it with the
  playback position, since `voice.text` runs ahead of the sound. An
  announcement has no captions: it sends one with no words, so that the
  words of the answer before it do not come back. A device keeps them for
  as long as the voice conversation lasts, and no longer.
- **The playback position** is sent by the device as `voice.played`, with
  `samples_played`, `output_delay_ms` and `playback_stopped`, counted
  from the start of each answer. The device sends it about every 100 ms
  while it plays, with `playback_stopped` false, and once when it has
  stopped playing, with `playback_stopped` true. The server cuts an
  interrupted answer only at the report with `playback_stopped` true, or
  when the connection closes. A periodic report never triggers the cut,
  and a position from an earlier answer never counts toward the next
  answer. See [text to speech](../voice/text-to-speech.md#design).
- **The server stops speech** by sending `voice.state` with a state other
  than `speaking`. The device then drops the speech it holds.

### Enrolment

- `enrolment.submit` carries the recordings of a person's voice. Each is
  a wake word with its phrase, or a sentence with its number, and holds
  its audio frames as JSON, like `speech.voice_tested`.
- The server answers `enrolment.done`, or `enrolment.refused { reason }`.
- `enrolment.submit` may carry only the recordings of a wake word added
  later. The old voice stays until the new one is saved.
- `enrolment.state` tells the person's own apps the state of their voice:
  all that is recorded, in order, and what is still to record. The server
  sends it when the app connects and after a submit, a delete and a change
  of the wake words or assistants. See
  [the state message](../voice/speaker-identification.md#the-state-message).
- `enrolment.delete` removes the person's voiceprint and recordings.
- Only a signed-in person sends them, for their own voice. See
  [speaker identification](../voice/speaker-identification.md#the-enrolment-messages).

### Ids, positions and times

- The id of a person, a device, an assistant or a list is a string the
  server makes, with no meaning to the client.
- A position in a log and a version are whole numbers.
- A time is the number of milliseconds since 1 January 1970, UTC.

### Sign-in and sync

- The sign-in messages are in [pairing](pairing.md#the-messages).
- The sync messages are in
  [data and sync](data-and-sync.md#the-messages).
- The messages an admin sends to invite a person and to approve or
  remove a device are in [pairing](pairing.md#the-messages).

### The set-up messages

The first-run set-up of the server uses the one connection, with these
messages:

- `setup.needed`: while the server has no admin, the server sends it
  after the welcome, with the address it suggests for the household
  (`suggested_household_address`). It also sends it to a returning admin while the
  default household assistant does not exist yet, so a reload during the
  first set-up returns to the set-up. A [web app](pairing.md#the-web-app)
  that is not signed in gets it too until then, and sends the person to the
  admin panel. So for a web app the first set-up is finished once that
  assistant exists: the address is chosen by then, and only speech is left.
  A web app gets neither the suggested address nor anything about the mail
  account.
- `setup.mail_account`: the set-up sends the mail account the server
  sends its codes from. Encryption is on unless the message turns it off.
- `setup.household`: the set-up sends the household's name
  (`household_name`), its time zone (`time_zone`, such as
  `Europe/Amsterdam`) and the language chosen on the welcome
  (`interface_language`, such as `en`). The server keeps the language as
  the household's interface language, a
  [setting](settings.md#the-settings) like the others, and keeps
  English in place of a language the interface does not have. Sent again,
  the last one counts. It also holds
  [the household's address](networking.md#the-households-address)
  (`household_address`, always required, decision 2590), which is fixed once the default
  household assistant exists. After that another address is refused.
- `setup.saved`: the server's answer when it kept what was sent.
- `setup.refused`: the server's answer when it did not. The reasons are:
  - `already_set_up`: the server has an admin already, and the sender is
    none;
  - `mail_failed`: the mail account did not work;
  - `admin_not_signed_in`: the first admin has not confirmed their email
    on this connection yet;
  - `provider_not_supported`: the server cannot run this AI or speech
    provider;
  - `api_key_missing`: the provider needs an API key, and neither the
    message nor the vault has one;
  - `vault_failed`: the vault could not be written;
  - `assistant_name_not_valid`: the assistant's name has no letter or
    digit, so it cannot be called by it;
  - `household_address_not_valid`: the household's address is no number
    address or domain name that can be used;
  - `household_address_elsewhere`: the household's address does not lead to
    this server (decision 2595). Nothing is saved. The set-up tells the
    admin, and sends it again with `household_address_confirmed` when they
    go on;
  - `household_address_missing`: the AI provider was sent before the
    household's address was chosen;
  - `household_address_changed`: the AI provider was sent with another
    address (`household_address`) than the one that is stored now, because
    it was changed in another window. Nothing is saved. The server sends
    `setup.needed` again with the stored one, for the admin to check;
  - `household_address_fixed`: the household's address was fixed already,
    and this is another one.
- **The first admin** is the first person who confirms an emailed code
  with the ordinary sign-in messages while the server has no admin.
  After that only an admin may send the `setup.*` messages.

## What the messages must carry

Only the first shapes are designed, see [the messages](#the-messages).
What must be carried follows from the
design. Approvals travel with Notifications and settings through Sync.
They are stored in their own table, and the logs carry their changes. Glance bars are a small group of their
own.

- **A notification's state.** Its section, whether it needs an answer,
  whether it was seen, and when a snooze ends. Every change, made by a
  person on a device or by the server, reaches every device of that
  person. See
  [notifications and routing](notifications-and-routing.md).
- **An action on a notification,** with its snooze time where there is
  one. An action for the device that holds the source waits for it, as
  described there.
- **Who is speaking.** When an assistant recognises a person, the
  server tells the device the person's name, photo and accent, so that
  a household device can show them for as long as the conversation
  lasts. The device can report that the match is wrong, by touch or by
  voice, and that report goes up. It does not say who it was. See
  [speaker identification](../voice/speaker-identification.md).
- **The state of the assistant,** such as listening, thinking or
  speaking, so that a device can show its character, and when a
  conversation has closed. A call started with a button closes only when
  the person ends it, with End or a goodbye; a wake-word or typed
  conversation also closes by a long silence. After a goodbye the server
  sends `voice.closed` once the farewell is spoken. See
  [character](../voice/character.md).
- **Mute.** The person mutes the microphone on the device, and the
  character looks muted. The device tells the server, which holds mute
  as a state of the conversation. See [assistants](../voice/assistants.md).
- **The text of the conversation as it happens:** what the person said,
  as heard, what they typed, and what the assistant says, each marked
  apart. A client shows the live chat from all of it, and the line of
  words under the figure from the assistant's words only.
- **The assistants of a device.** The server tells a device which
  assistants are assigned to it, with their characters, so that a
  tablet can show one figure at a time and change between them. The
  message is not built yet. The package "M1 The joined path" adds it.
- **Approvals and questions from an assistant,** and the answer. See
  [approvals](approvals.md).
- **A changed setting.** The device receives the settings that apply to
  it, and a change made elsewhere reaches it, such as a change of
  accent, density or how dark a tablet gets. See [settings](settings.md).
  Choosing an accent in the admin panel sends nothing to the real
  devices: the panel draws the preview itself.
- **Glance bars** for a household device with an idle screen, chosen by
  the server. See [glance bars](glance-bars.md).

## Versions

These rules hold from the first release on. Before it, nothing is kept
compatible, and a page or an app of another major version is asked to update.

- **The aim is to stay compatible, backwards and forwards.** Adding a
  message or a field never breaks anything; a device or a server ignores
  what it does not know.
- **A breaking change happens only at a major version.**
- **Both sides support several versions at once.** The server speaks to
  older apps, and an app speaks to an older server, across a major
  version change.
- **The hello message carries the version,** so each side knows what the
  other speaks.
- **The web app asks before it connects.** `GET /app/version.json`, without
  a sign-in, answers `{"server_version": "…"}`. Its core asks before each
  connection. To a server older than itself it opens no connection and
  sends no changes.
- **On a mismatch that cannot be bridged, the older side is asked to
  update:** the app says "update this app", or "the server needs an
  update", whichever is behind.
- **Updating the server warns first** when it will need newer apps.

## The list of capabilities

| Capability | Meaning |
|---|---|
| Screen | It can show things |
| A2UI | It can draw described screens, with the catalog version it knows |
| Character | It shows the assistant's character |
| Text input | It can be typed to |
| Microphone | It can hear |
| Speaker | It can speak and ring |
| Wake word on the device | It detects the wake word itself; otherwise it streams audio |
| Media | It can play audio and video |
| Notifications: source | It forwards notifications from local applications |
| Notifications: actions | It can carry out a reply or an "open" for its own notifications |
| Clipboard | It captures and restores clipboard items |
| Window control | It can control other applications' windows |
| Start applications | It can open an application or a link |
| Open settings | It can open its own settings when asked |
| Always on | It is expected to stay on, such as a tablet in kiosk mode |
| Idle screen | It shows an idle screen with glance bars while nobody uses it |

The catalog version is one number. The server sends a device only
components that its version knows.

A device answers every device command with a reply message. When it
could not carry a command out, it replies `failed` at once. With no reply
at all, the assistant hears "no answer" after 5 seconds. See
[Device control](../modules/README.md).

### The capability record on the wire

- The record has one named yes-or-no field for each capability of the
  list.
- A field that is left out means no, so a new capability never breaks an
  older side.
- A2UI holds the catalog version in place of yes. Character holds how the
  figure is shown, live or still.
- Whether a device is personal or a household device is not a
  capability: it is set at pairing.

## Timers and lists on the wire

- A device that holds its own copy of timers is one with a device store:
  the desktop client, the phone and tablet app and the web app, not the
  admin panel. The device kind and its stated form decide, so `hello` carries nothing extra for it. See
  [timers](timers.md).
- The admin read messages for timers and lists are in `timers.rs` and
  `lists.rs`. They are request and reply, not sync, and the server
  handles them in `apps/server/src/admin`.

## Open questions

- Whether audio on the same connection is fast enough, or needs a
  separate audio connection, and whether JSON is fast enough for sync of
  large histories, or a compact sync format is needed. To be measured
  when the first devices exist.