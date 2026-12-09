# Settings

How settings are stored, which one wins, who may change them and how a
change is saved. Part of [the server design](README.md).

Status: draft. How the settings look is in
[components](../../visual/components.md) and the pages named below.

## Three scopes

A setting is kept at one or more of three scopes:

| Scope | What it is | Who changes it |
|---|---|---|
| Household | A value for every device of the household | An admin |
| Person | A value that follows one person | That person |
| Device | A value for one device | See [who may change what](#who-may-change-what) |

- **The most specific value wins.** Where a setting can be kept at more
  than one scope, a person's value wins over the device's, and the
  device's wins over the household's.
- **Guests allowed is an exception.** Guests are refused where either
  the household or the device does not allow them. See
  [identity and sharing](identity-and-sharing.md).
- **The main action of a notification is the other exception.** A value
  set for a device wins over the person's on that device. See
  [notifications and routing](notifications-and-routing.md).
- **Most settings have one scope only.** The table below says which.
- **A person's value applies where that person is the one using the
  device.** On a personal device that is always. On a household device
  it is only while the device recognises the person's voice, and it ends
  with the conversation. An unrecognised voice changes nothing. See
  [identity and sharing](identity-and-sharing.md).
- **The server stores each value at its own scope.** A device holds the
  values that apply to it and uses the most specific one. On the desktop
  client and the phone and tablet app it does this from a saved copy,
  and keeps edits made offline, so settings work while home cannot be
  reached. The admin panel loads system settings from the server each
  time. A
  household device is given a person's value when it recognises that
  person, for the length of the conversation.
- **Where a value lives:** values are stored in the settings tables, a
  household value for the household, a person's value for that person,
  and a device's value for the device's owner: the person for a personal
  device, the household for a household device. The log of that owner
  carries each change to the devices. See
  [data and sync](data-and-sync.md).

## The settings

The look of each is in the visual design. This table says what is
stored, at which scope and what it starts as.

| Setting | Scope | Starts as | Notes |
|---|---|---|---|
| Accent | Household, device, person | Tide, for a new household | One of the seven built in, or a person's own: a pair of colours. A warning for a colour that is hard to read does not stop it. See [colour](../../visual/colour.md) |
| Light and dark | Device | Phone and desktop: follow the device. Household tablet: the light in the room, or the time of day where it cannot measure light | Follow the device, always light, always dark, by the time of day, or by the light in the room |
| How dark a tablet gets, and its hours | Device | | Holds which of the two night screens is used and the hours. See [household tablet](../clients/household-tablet.md) |
| Density | Device | Compact on the desktop and the admin panel, roomy on a phone and a tablet | Changed on the device or in the admin panel. On a household tablet it is changed in the admin panel only, as it is not a comfort setting |
| Glass level | Device | Clear | Clear, thicker or solid. See [glass](../../visual/glass.md) |
| See-through launcher | Device, on the desktop | Off | Only for a desktop that cannot blur what is behind the launcher |
| Sounds of a conversation | Device | Off | Such as the tone when an assistant starts to listen |
| Other sounds | Device | On | Such as a notification. An alarm or a timer that a person set always rings, whatever this is set to. See [timers](timers.md) |
| Vibration | Device, on a phone | Off in a conversation | |
| Reduced motion | Device | Off | A setting only. A device is not measured. The client also follows the device's own setting, and that is read on the device, not stored |
| Chat text size | Device | Medium | Small, medium or large |
| Line of text on the call | Device | Off | Switched on from the call screen and kept on the device |
| The four pinned areas | Device | A new person: Overview, the assistant, Timeline and Chat | See [the four areas](#the-four-pinned-areas) |
| The screen the app opens on | Device | | Chosen in the app's settings on the phone |
| How long a card that was asked for stays large | Household, device | 10 seconds | |
| Whether the idle figure changes by itself | Household, device | Off | When on, it changes every 10 to 15 minutes |
| How long until a conversation closes | Household, device | 30 seconds | Between 20 and 30 seconds in the design. One setting for the whole server, and each device can differ from it |
| How long a conversation is remembered | Household, person, device | 2 minutes | Up to one hour for now. A person can set it for themselves and for one device. The most specific wins: the person's value for the device, then the person's, then the household's. Guests follow the household's, or the device's. See [assistants](../voice/assistants.md) |
| Archive old conversations | Household | Off | Only an admin can switch it on, and it holds for the whole household. A conversation not touched for a month, or for a time that can be set, is archived first and deleted later. See [assistants](../voice/assistants.md) |
| A reminder that an approval is waiting, at the end of an answer | Person | | An option that can be switched off. Starts from the end of every third answer; the number is settled while building. See [approvals](approvals.md) |
| A reminder that an approval is waiting, after silence | Person | | An option that can be switched off. Starts from 30 seconds of silence; the number is settled while building. See [approvals](approvals.md) |
| Volume and brightness of a tablet | Device | | Part of a tablet's comfort settings |
| Guests allowed | Household, device | Allowed | Either switch refuses guests. See [identity and sharing](identity-and-sharing.md) |
| Any browser may reach the guest assistant | Household | Off | A voice page is set up before use, until an admin allows any browser. See [pairing](pairing.md) |
| A household device's wallpaper gallery | One household device, or all of them | None | A device shows one gallery. One assigned to the device wins over one assigned to all household devices. See [wallpapers](wallpapers.md) |
| The pinned glance bar | Household, device | None | Set by an admin for each device, and the household can set a default so that it need not be set on each device. See [glance bars](glance-bars.md) |
| The kinds of glance bar, their order and the chosen lists | Device | Alarms and urgent items | Which kinds a tablet shows, in which order, and which one or two lists it shows. Only household lists can be chosen, and a recognised household member may also change the lists by voice. See [glance bars](glance-bars.md) |
| Keeping the snippets of wrong voice matches | Household | On | An admin can switch it off. Snippets are kept 30 days at most. See [speaker identification](../voice/speaker-identification.md) |
| The main action of a notification | Person, device | Open | Open or acknowledge. Kept for the person first. It can also be set per device, which then wins on that device. See [notifications and routing](notifications-and-routing.md) |
| The household time zone | Household | | Work hours and quiet hours in routing rules use this time. Stored as `household_time_zone`, a JSON string with an IANA name such as `Europe/Amsterdam`; a missing or unknown name means UTC. See [notifications and routing](notifications-and-routing.md) |
| A person's morning time | Person | 08:00 | The time "tomorrow morning" means for a snooze. Stored as `morning_time`, a JSON number: the minute of the day, so 08:00 is 480. See [notifications and routing](notifications-and-routing.md) |
| The notification routing rules | Household | None | Stored as `notification_routing_rules`, a JSON list of rules. A rule has `rule_id`, `owner`, `what` (`"everything"` or `{"source": {"source_name": ...}}`), `when` (`"always"` or `{"schedule": <weekly schedule>}`), `targets` (a list of `{"device": id}` or `{"person": id}`) and `arrival`. See [notifications and routing](notifications-and-routing.md) |
| Quiet hours | Person, device | None | Stored as `quiet_hours`, a JSON weekly schedule: `{"windows": [{"weekdays": ["monday", ...], "start_minute": 1320, "end_minute": 420}]}`. Weekdays are lower case; minutes are of the day; an end that is not after the start runs past midnight. See [notifications and routing](notifications-and-routing.md) |
| The advanced mode of the chat's history | Person | Off | Shows that a screen was composed and which tools were used. See [A2UI](../a2ui.md) |
| Wake word sensitivity | Household, device | | On the Speech page of the admin panel. One per device, since rooms differ, with a household default. See [wake word](../voice/wake-word.md) |
| Interruption numbers | Household | 2000 ms, 500 ms, 4000 ms | On the Speech page of the admin panel, changed by an admin only. The speech pauses after 2000 ms of the person's speech, a silence longer than 500 ms resets that count, and once paused 4000 ms without words makes the answer go on. The server reads them when a voice session starts. See [the core](../harness/core.md#interrupting) |
| Interface language | Household, device | English | Chosen on the welcome of the setup. The first-run setup sets the household's, which is the start for every device, and also the default assistant's language. A later device's setup sets that device's only |

The Speech page of the admin panel sets the provider and the household's
default language and voice for speech. An assistant's own language and
voice win. See [speech to text](../voice/speech-to-text.md).

Household-level retention is a household setting too. The kinds that
exist so far:

| Retention | Set at | Where it is described |
|---|---|---|
| How long settled things are kept in Notifications | Household, a month at first | [notifications and routing](notifications-and-routing.md) |
| How long history is kept, per kind | Household, and a person for their own | [data and sync](data-and-sync.md) |

## The four pinned areas

- **They are kept per device.** A phone, a desktop and a tablet each
  have their own four. The server stores them for the device, so that an
  admin can set them for a household device. A person's second device
  starts with the default four, not with those of the first.
- **On a personal device the person chooses them,** on that device.
- **On a household tablet an admin sets them,** from the admin panel. The
  tablet shows no sign that they were set by an admin and no pencil to
  change them.
- Anything can be pinned: an area, a single list such as Shopping, and
  later a screen of a module.

## Who may change what

| Setting of | Who may change it |
|---|---|
| The household | An admin |
| A person | That person. What an admin may change for someone else is in [identity and sharing](identity-and-sharing.md) |
| A personal device | The person it belongs to, and an admin. See [identity and sharing](identity-and-sharing.md) |
| A household device: its comfort settings (`volume`, `brightness`, `chat_text_size`, `night_screen`) | Anyone at the tablet |
| A household device: the lists on its glance bars (`glance_bar_lists`) | An admin, and any recognised household member, by voice or in the tablet's settings |
| A household device: everything else | An admin, in the admin panel only. The tablet's own settings hold the comfort settings and the choice of glance bar lists, and nothing else. See [household tablet](../clients/household-tablet.md) |

- **A tablet's comfort settings are** volume, brightness, the size of
  the chat's text, and how dark it gets: the keys `volume`, `brightness`,
  `chat_text_size` and `night_screen`. A save of one of them that comes
  from the household device itself needs no admin. A save of the same key
  from another device needs an admin.
- **The lists on a tablet's glance bars are the key** `glance_bar_lists`.
  An admin or any identified person of the household may save it, from
  any device.
- **A guest changes no setting by voice.** Only the comfort settings at a
  tablet, by touch, are open to anyone.
- **One exception:** any recognised household member, not a guest, may
  change which lists a tablet shows on its glance bars, by voice or in
  the tablet's settings. See
  [glance bars](glance-bars.md).

## Saving a change

- **A settings page is saved with one Save.** A field that has changed
  is marked on the client, and a bar counts the changes. Nothing is sent
  until the person saves.
- **Save sends the changed fields of the page together as one batch.**
  Discard throws them away. Leaving a page or closing a sheet with
  unsaved changes asks first. This is the same on every client: the
  admin panel, the desktop settings and the app.
- **The list of unsaved changes,** each with its value before and after,
  comes after the first designs, possibly before the first release. The
  client has what it needs, since it holds the saved value.
- **Each change says what it was based on.** See
  [data and sync](data-and-sync.md#two-changes-to-the-same-record): when
  someone else changed the same setting first, the server refuses the
  change with an error that says so, and what the value is now. The
  other changes of the batch are applied and the refused one is
  reported, since settings are separate.
- **A change that cannot be sent yet waits, in the desktop client and the
  phone and tablet app.** It is kept on the device,
  marked "Waiting to send", and counted in the top bar. When the server
  confirms it, the mark and the count go away and nothing is said. A save
  in the admin panel needs the server's acknowledgement: nothing unsent is
  kept there, and it says that the server cannot be reached.
- **A dangerous action is not part of a batch.** It asks, and then acts
  at once. Resetting an app or a device, removing a device and signing
  out are of this kind. They live in a section of their own at the end
  of the settings, on every client. An action that needs the server does
  not wait in an outbox: it does not work while home cannot be reached.

## Reset

Resetting an app or a device is in its settings, in the dangerous
section, on every client including the voice page. It clears what the
device holds and returns it to its first-run screen. On a household
device it is for an admin. A reset asks the server to remove the device,
and a device that is reset is set up again as new. If home cannot be
reached, the record stays until an admin removes it.

## The audit log

- **Every change to a setting is in the audit log,** with who made it,
  when, and from what to what. See [the server](README.md).
- **Each entry says whether it can be undone.** A changed setting, an
  accent, pinned areas and a renamed thing can be, also when the thing
  has been changed again since: Undo sets the field back to the value it
  had before that change, as the log holds it. Removing a person or a
  device, an approval, anything that was sent and deleted data cannot,
  and the entry says why. The first save of a setting cannot be undone
  either: there was no earlier value, so its entry is marked as not
  undoable and says so.
- **The messages for reading the log and asking for an undo** are added
  by the thread that builds the audit log screen in the admin panel, in
  a small protocol pull request of its own. The Settings and audit log
  package does not add them.
- **The log is filtered** by person, by kind of change and by date.

## Pages made by hand

Settings pages are made by hand, so that they belong together. A page
generated from a feature's description is allowed where making one by
hand is not worth it. See [described screens](../a2ui.md).

## Open questions

- Approval reminders: which settings are stored, and are they on or off
  at first? Either two settings, "after answers" and "on silence"
  (`approval_reminder_after_answers`, `approval_reminder_on_silence`),
  each a person's own on/off switch, on at first. Or the same two,
  off at first. Or one setting `approval_reminders` holding both
  switches.
  Suggested answer: two settings, on at first. It matches the two
  separate options in the settings design and the default in the core.
- "How long a conversation is remembered": how is a person's value for a
  device stored? Either as the existing device value: on a personal
  device the owner is the person, so it is already their value for that
  device, and on a household device only an admin sets a device value.
  Or a new table with one row per person, device and setting, with a new
  kind of owner in the core, so a person can set it per household device
  too. Or a table of its own in the conversation part, with the number of
  seconds.
  Suggested answer: the existing device value. It needs no schema change
  and fits "Where a value lives", and a person on a household device is
  only recognised for one conversation anyway.
- "How long a conversation is remembered": what is the key called and
  in what unit? Either `conversation_memory_seconds`, a whole number of
  seconds. Or `conversation_memory_minutes`, a whole number of minutes
  (1 to 60). Or `conversation_memory`, a number of milliseconds.
  Suggested answer: seconds. They allow short test values and match how
  other durations are written, such as "8 seconds" and "30 seconds".
- "How long a conversation is remembered": which value wins when several
  are set? Either device, then person, then household, for everyone, like
  the main notification action; on a household device an admin's device
  value then beats a recognised person's own value. Or on a personal
  device: device, person, household, and on a household device: person,
  device, household, which needs the device's access from the identity
  tables. Or person, device, household, the general rule. Guests always
  get device, then household.
  Suggested answer: device, person, household for everyone. It is the
  literal order in the design for a personal device and the smallest
  change; the second option only matters if admins set household-device
  values.
- "How long a conversation is remembered": what range is allowed, and
  what happens to a value outside it? Either 1 to 3600 seconds, where
  more than 3600 is read as 3600, and zero, negative or unreadable is
  ignored (the next scope or the 2-minute default applies); saving is not
  checked. Or the same range, but saving refuses an out-of-range value,
  which needs a check per setting that does not exist yet. Or 30 to 3600
  seconds, held to both ends when read.
  Suggested answer: 1 to 3600, held when read. Saving has no check per
  setting today, and this keeps the change inside the conversation part.
- "How long a conversation is remembered": where do the key and its
  order of scopes live? Either in the shared core settings (the name and
  the order), in a small pull request merged first, so clients that work
  from their saved copy agree with the server. Or only in the server's
  conversation part, with no shared-interface pull request.
  Suggested answer: in the shared core settings if the order of scopes
  is the first or second option, because a special order belongs next to
  the other two special keys; only in the server if it is the third.
- "How long a conversation is remembered": when does a changed value take
  effect? Either at once: the server reads the tables on each turn and on
  each "has stopped" check, so also a conversation already running uses
  it. Or only for conversations started after the change. Or reloaded
  into memory every minute, like the notification settings.
  Suggested answer: at once. It is the simplest, and it fits "the memory
  runs out" being judged at the moment of the next request.
- "How long a conversation is remembered": does a settings screen (the
  admin panel household value, the personal settings page) belong to
  this work? Either no: backend only, and the screen is noted as
  follow-up work for the client and admin settings packages or as an
  issue. Or yes: a field on the admin panel's Speech or General page in
  the same issue.
  Suggested answer: no. "Backend first", and the design names no page
  for this setting.
