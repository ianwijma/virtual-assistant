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
- **The main action of a notification is another exception.** A value
  set for a device wins over the person's on that device. See
  [notifications and routing](notifications-and-routing.md).
- **The accent is an exception too.** A device's own accent wins over the
  signed-in person's, and the person's over the household's (decision
  2101). See [colour](../../visual/colour.md#the-accent).
- **Most settings have one scope only.** The table below says which.
- **A person's value applies where that person is the one using the
  device.** On a personal device that is always. On a household device
  it is only while the device recognises the person's voice, and it ends
  with the conversation. An unrecognised voice changes nothing. See
  [identity and sharing](identity-and-sharing.md).
- **The server stores each value at its own scope.** A device holds the
  values that apply to it and uses the one that wins by the rules above,
  their exceptions included. On the desktop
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

## How settings are stored

- **One table per scope, with a typed column per setting:**
  `household_settings`, `person_settings` and `device_settings`, one row
  per owner. A column that is empty means the setting is not set at that
  scope, so the next scope or the starting value applies. There is no
  table of keys and JSON values.
- **A setting that is a list gets a table with a row each,** such as
  `device_glance_bar_lists`: up to two list ids for a device, one row
  each.
- **The settings tables are shared by features.** A feature adds the
  columns for its own settings to these tables, in a migration of its
  own. This is the one place where a feature adds columns to a table of
  another module.
- **Every designed setting has its column,** also those no feature reads
  yet. [The columns](#the-columns) lists each, with its table and type.
- **Values with a fixed shape:** volume and brightness are a whole
  percent from 0 to 100. The night screen is which of the two screens,
  with a start and an end time (`HH:MM`). The glance bar lists are up to
  two list ids, one row each.
- **A save with an unknown setting, or with a value of the wrong type,
  is refused with a reason,** like a write that is not allowed, and the
  device is told.
- **The audit log keeps the old and the new value as JSON.** It is a
  history of changes, not a store of current values. See
  [the audit log](#the-audit-log).

### How a setting is named and shaped on the wire

- **A setting in one column is saved under its column's name,** such as
  `density` or `card_large_seconds`. `volume` and `brightness` keep
  those names. `morning_time` keeps its name too, as a third exception,
  since the wire names of the notification settings stay, while its
  column is `morning_minute`.
- **A setting in several columns is saved under one name,** as an
  object whose fields are its column names: `accent`, `night_screen`,
  `archive_old_conversations`, `pinned_glance_bar` and
  `interruption_numbers`. The accent is saved as `accent` at every
  level, an object with `accent_name`, and for an own accent also
  `accent_own_first_light_colour`, `accent_own_first_dark_colour`,
  `accent_own_second_light_colour` and `accent_own_second_dark_colour`.
  Each is `#RRGGBB`. A ready pair stores the same colour as light and
  dark. A wheel colour outside sRGB is fitted into hex by lowering its
  chroma, which keeps the hue. The wheel works its hues out from the hex.
- **A list is a list.** The glance bar kinds are saved as
  `glance_bar_kinds`, a list in order.
- **`null` clears the setting** at that scope, and only `null`. An empty
  text or an empty object is not a valid value and is refused with a
  reason.
- **A refused save carries a `reason`** when it is refused for an
  unknown setting or a value that does not fit. A save refused as based
  on an old version carries none, since the device already handles that
  case by its kind.
- **Also refused with a reason:** a save that names a person or device
  that does not exist, a schedule with no window or a window with no
  weekday, a repeated weekday and start minute in one schedule, and a
  repeated entry in a list.
- **The four pinned areas are saved per device** in
  `device_pinned_areas`, so a pinned list is still there after a restart.
  The package "Shared screens: lists and timers" adds the save.
- **Not saved yet:** history retention has its tables, but no save.

## The settings

The look of each is in the visual design. This table says what is
stored, at which scope and what it starts as.

| Setting | Scope | Starts as | Notes |
|---|---|---|---|
| Accent | Household, device, person | Tide, for a new household | One of the seven built in, or an own accent: a pair of colours, each stored as a light and a dark colour. The household, a device and a person can each have an own accent (decision 2102). A warning for a colour that is hard to read does not stop it. See [colour](../../visual/colour.md) |
| Light and dark | Device | Personal device: follow the device. Household device: the light in the room, or the time of day where it cannot measure light | Follow the device, always light, always dark, by the time of day, or by the light in the room |
| How dark a tablet gets, and its hours | Device | | Holds which of the two night screens is used and the hours. See [household tablet](../clients/household-tablet.md) |
| Density | Device | Compact on the desktop and the admin panel, roomy on a phone and a tablet | Changed on the device or in the admin panel. On a household tablet it is changed in the admin panel only, as it is not a comfort setting |
| Glass level | Device | Clear | Clear, thicker or solid. See [glass](../../visual/glass.md) |
| See-through launcher | Device, on the desktop | Off | Only for a desktop that cannot blur what is behind the launcher |
| Sounds of a conversation | Device | Off | Such as the tone when an assistant starts to listen |
| Other sounds | Device | On | Such as a notification. An alarm or a timer that a person set always rings, whatever this is set to. See [timers](timers.md) |
| Vibration | Device, on a phone | Off | |
| Reduced motion | Device | Off | A setting only. A device is not measured. The client also follows the device's own setting, and that is read on the device, not stored |
| Chat text size | Device | Medium | Small, medium or large |
| Line of text on the call | Device | Off | Switched on from the call screen and kept on the device |
| The four pinned areas | Device | A new person: Overview, the assistant, Timeline and Chat. A household tablet: the assistant, Lists, Timeline and Chat | See [the four areas](#the-four-pinned-areas) |
| The screen the app opens on | Device | | Chosen in the app's settings on the phone |
| The assistant last picked | Device | None: the oldest assistant on the device | Saved when a person picks one from the menu on the name, or with the dots of a tablet. It has no row of its own in the settings |
| The assistant the app starts with | Device | The last one picked | Or one chosen assistant. See [desktop](../clients/desktop.md#the-set-up-and-chat-window) |
| The assistant the push-to-talk key talks to | Device, on a desktop | The last one picked | Or one chosen assistant. See [summoning](../voice/summoning.md#push-to-talk-with-the-message) |
| Sync copies from a password manager | Device, on a desktop | Off | A copy a password manager marks stays on the device unless this is on. See [clipboard](clipboard.md) |
| Kiosk mode | Device, on a household tablet or phone | On | Set by an admin on the device's page. Off lets the device leave kiosk mode. See [household tablet](../clients/household-tablet.md#what-it-is) |
| How long a card that was asked for stays large | Household, device | 10 seconds | 1 to 300 seconds. It cannot be switched off |
| Whether the idle figure changes by itself | Household, device | Off | When on, it changes every 10 to 15 minutes |
| How a conversation started by the wake word goes on after an answer | Household, device | The assistant decides | The other choice is Continuous. Each household device can differ from the household. A personal device never follows it: only its owner chooses there. (reading) A person's own computer is Continuous until they turn it off. A call started with a button, and a typed conversation, have none. Key `conversation_mode`. See [summoning](../voice/summoning.md#how-a-conversation-closes) |
| The long silence that ends a conversation started by the wake word | Household, device | 30 seconds | One setting for the whole household, and each device can differ from it: 5 seconds to 5 minutes. A call started with a button, and a typed conversation, have none. Key `conversation_silence_seconds`; a device's value is set on the device's page in the admin panel. See [summoning](../voice/summoning.md#how-a-conversation-closes) |
| Archive old conversations | Household | Off | Only an admin can switch it on, and it holds for the whole household. A conversation not touched for a month, or for a time that can be set, is archived first and deleted later. See [assistants](../voice/assistants.md) |
| A reminder that an approval is waiting, at the end of an answer | Person | On | Key `approval_reminder_after_answers`, true or false. Starts from the end of every third answer; the number is settled while building. See [approvals](approvals.md) |
| A reminder that an approval is waiting, after silence | Person | On | Key `approval_reminder_on_silence`, true or false. Starts from 30 seconds of silence; the number is settled while building. See [approvals](approvals.md) |
| Volume and brightness of a tablet | Device | | Part of a tablet's comfort settings. A household computer keeps its own, and nothing is saved here for it. See [household tablet](../clients/household-tablet.md#areas-and-settings) |
| Guests allowed | Household, device | Allowed | Either switch refuses guests. See [identity and sharing](identity-and-sharing.md) |
| A household device's wallpaper gallery | One household device, or all of them | None | A device shows one gallery. One assigned to the device wins over one assigned to all household devices. See [wallpapers](wallpapers.md) |
| The pinned glance bar | Household, device | None | Set by an admin for each device, and the household can set a default so that it need not be set on each device. See [glance bars](glance-bars.md) |
| The kinds of glance bar, their order and the chosen lists | Device | Alarms and urgent items | Which kinds a tablet shows, in which order, and which one or two lists it shows. A chosen list always gets a bar, after the kinds, when a place is free. Only household lists can be chosen, and a recognised household member may also change the lists by voice. See [glance bars](glance-bars.md) |
| Keeping the snippets of wrong voice matches | Household | On | An admin can switch it off, in the folded part of the Listening page. The default is in the settings catalogue, so the panel reads "on" while it was never set. Snippets are kept 30 days at most. See [speaker identification](../voice/speaker-identification.md) |
| The main action of a notification | Person, device | Open | Open or acknowledge. There is no household value. Kept for the person first. It can also be set per device, which then wins on that device. See [notifications and routing](notifications-and-routing.md) |
| The household time zone | Household | Asked in the set-up, filled with the browser's own | Timers, work hours and quiet hours use this time, and the assistants are told it. Saved as `household_time_zone`, an IANA name such as `Europe/Amsterdam`. An unknown name is refused, and a missing one means UTC. While none is set, the first device of an admin that connects fills in its own, once; `household_time_zone_from_device` then says so, until an admin saves the zone. A new zone and the alarms that move to it are stored in one transaction and in use before the save is answered; when that fails, the save fails. Only the start and a save change the zone in use. See [notifications and routing](notifications-and-routing.md) |
| How the assistants talk | Household | The words that come with Heem | Saved as `assistant_way_of_talking`, a text in the instructions of every assistant without its own. See [harness core](../harness/core.md) |
| A person's morning time | Person | 08:00 | The time "tomorrow morning" means for a snooze. Saved as `morning_time`, a number: the minute of the day, so 08:00 is 480. Stored in the column `morning_minute`. See [notifications and routing](notifications-and-routing.md) |
| How often a person gets the digest email | Person | Off | Saved as `digest_frequency`: `off`, `hourly` or `daily`. See [the digest email](digest-email.md) |
| When the daily digest email comes | Person | 08:00 | Saved as `digest_daily_minute`, the minute of the day. See [the digest email](digest-email.md) |
| The night without an hourly digest email | Household | 22:00 to 07:00 | Saved as `digest_night_starts_minute` and `digest_night_ends_minute`, minutes of the day. Both the same: no night. See [the digest email](digest-email.md) |
| The notification routing rules | Household | None | Saved as `notification_routing_rules`, a list of rules, and stored in the tables `notification_routing_rules`, `notification_routing_rule_targets` and `notification_routing_rule_windows`. A rule has `rule_id`, `owner`, `what` (`"everything"` or `{"source": {"source_name": ...}}`), `when` (`"always"` or `{"schedule": <weekly schedule>}`), `targets` (a list of `{"device": id}` or `{"person": id}`) and `arrival`. See [notifications and routing](notifications-and-routing.md) |
| Quiet hours | Person, device | None | Saved as `quiet_hours`, a weekly schedule, and stored in the tables `person_quiet_hours_windows` and `device_quiet_hours_windows`, a row per weekday a window holds: `{"windows": [{"weekdays": ["monday", ...], "start_minute": 1320, "end_minute": 420}]}`. Weekdays are lower case; minutes are of the day; an end that is not after the start runs past midnight. See [notifications and routing](notifications-and-routing.md) |
| The advanced mode of the chat's history | Person | Off | Shows that a screen was composed and which tools were used. See [A2UI](../a2ui.md) |
| Wake word sensitivity | Household, device | 0.8, interim | Stored as `wake_word_threshold`, a number from 0 to 1: the lowest match score that wakes. The 0.8 is this threshold; the slider shows one minus it, so 0.2. Kept for the household and per device. On the Listening page of the admin panel. One per device, since rooms differ, with a household default. See [wake word](../voice/wake-word.md) |
| Interruption numbers | Household, device | 700 ms, 500 ms, 4000 ms | In an advanced, folded part of the Listening page. The household's are changed by an admin only. The speech pauses after 700 ms of the person's speech, a silence longer than 500 ms resets that count, and once paused 4000 ms without words makes the answer go on. A device's three numbers win over the household's, as a whole. A change counts within a minute, once the device is idle. See [the core](../harness/core.md#interrupting) |
| The silence that ends a person's turn | Household, device | 600 ms | Saved as `turn_end_silence_ms`, from 300 to 5000. The admin panel offers 400, 600 and 1500, as Short, Normal and Long. A longer silence leaves room for a pause in a sentence, and every answer comes that much later. A change counts within a minute, once the device is idle. See [assistants](../voice/assistants.md#settings-of-an-assistant) |
| Interface language | Household, device | English | Chosen on the welcome of the setup. The first-run setup sets the household's, which is the start for every device, and also the default assistant's language. A later device's setup sets that device's only. A household tablet's welcome has no language choice: it takes the household's. English is the only language until there are translations, so the value is kept and changes nothing a person sees yet. When the first-run setup sends a language the interface does not have, the server keeps English and the setup goes on |
| The feedback repository | Household | The project's feedback repository | Where feedback reports become issues. With the advanced settings, with a warning before it is changed. See [feedback](feedback.md) |

The admin panel sets the provider of speech to text on its Listening
page, and on its Talking page the household's default language and voice
for speech, and with the voice the provider of text to speech. An
assistant's own language and voice win. See
[speech to text](../voice/speech-to-text.md).

The speech settings have these keys, each value JSON:
`speech_to_text_provider`, `text_to_speech_provider`, `speech_language`
and `speech_voice` (household; text columns of `household_settings`); `wake_word_threshold` (household and
device; a number from 0 to 1); `interruption_numbers` (household and
device; `{interruption_pause_after_ms, interruption_silence_reset_ms,
interruption_resume_after_ms}`); and `turn_end_silence_ms` (household and
device; a whole number from 300 to 5000).

The speech provider is the text-to-speech provider
(`text_to_speech_provider`), and `speech_voice` is that provider's voice.
Speech to text has a provider of its own (`speech_to_text_provider`). The
voice no longer implies the provider.

The running server builds its speech engines from these settings:

- **The model files are in `<data_dir>/models/`,** with the layout of
  `HEEM_VOICE_MODELS`. Downloading them stays with set-up, a later
  package.
- **The provider is chosen per side:** `speech_to_text_provider` for
  speech to text and `text_to_speech_provider` for text to speech. They
  replace the single `speech_provider`. Speech to text takes `local`,
  `parakeet`, `elevenlabs` or `deepgram`. The local engine is built with
  each of them, as it finds the wake word, and the choice is read again for
  each request. Parakeet is loaded beside it while it is chosen and
  downloaded. With `local`, speech to text is Moonshine, and `speech_voice` is a Piper
  voice file name or `kokoro:<speaker>`. `speech_voice` belongs to text
  to speech, and `speech_language` stays shared.
- **The set-up message carries both providers.** `setup.speech` has
  `speech_to_text_provider` and `text_to_speech_provider`, and no single
  provider field. An unsupported provider is refused with
  `provider_not_supported` before anything is stored.
- **A provider that is not set builds no engine for that side.** The
  voice test and the transcription test refuse with `service_failed`
  until a provider is saved.
- **Any committed write of a household setting reaches the speech
  engines at once.** That holds for the admin panel's save, a device's
  sync and an undo from the audit log. The settings store sends a write
  notice (`SettingsService::household_settings_written`, a watch channel
  that changes after each committed household write), and the engines
  reload in the background. A reload reads the current settings when it
  starts, and one runs at a time.
- **When a rebuild fails, the loaded engines stay.** After a speech
  setting is saved the server builds the engines again. If that fails,
  the engines already in use stay, a warning is logged, and the save
  succeeds.
- **The split lands in a small pull request of its own,** merged before
  the pull request of "Speech engines in the server". It touches
  `crates/core/src/settings`, `apps/server/migrations` and the set-up
  handler in `apps/server/src/admin`.
- **No vault key is read for speech.** A cloud engine comes with a
  package of its own, with its key.
- **When no engine can be built** (models missing, unknown provider), the
  server still starts and logs a warning. The voice test and the
  transcription test refuse with `service_failed`.
- **The test of the real engines** uses the local Piper and Moonshine
  engines. It is marked ignored, needs the models on the machine, and is
  run by hand. CI skips it like the other model tests.

The voice test speaks a fixed sentence and returns the audio. The
transcription test and the wake word test take what the admin says into
the browser's microphone, 8 seconds at most, and keep none of it. See
[speech to text](../voice/speech-to-text.md#the-tests-on-the-listening-page).

Household-level retention is a household setting too. The kinds that
exist so far:

| Retention | Set at | Where it is described |
|---|---|---|
| How long settled things are kept in Notifications | Household, a month at first | [notifications and routing](notifications-and-routing.md) |
| How long history is kept, per kind | Household, and a person for their own | [data and sync](data-and-sync.md) |

### The columns

Each setting above, with its table, column and type. `household`,
`person` and `device` stand for `household_settings`, `person_settings`
and `device_settings`. Every column may be empty: empty means not set at
that scope. A switch is `INTEGER` 0 or 1. A time of day is `TEXT`
`HH:MM`. A minute of the day is `INTEGER` 0 to 1439. A weekday is
`TEXT` `monday` to `sunday`.

| Setting | Table | Column | Type |
|---|---|---|---|
| Accent | household, device, person | `accent_name`; `accent_own_first_light_colour`, `accent_own_first_dark_colour`, `accent_own_second_light_colour`, `accent_own_second_dark_colour` | `TEXT`, one of the seven built-in names or `own`; `TEXT` `#RRGGBB` for each of the four own colours (a ready pair stores the same colour as light and dark; a wheel colour outside sRGB is fitted into hex by lowering its chroma) |
| Light and dark | device | `light_and_dark` | `TEXT`: `follow_device`, `light`, `dark`, `time_of_day`, `room_light` |
| How dark a tablet gets, and its hours | device | `night_screen`; `night_starts_at`, `night_ends_at` | `TEXT`: `clock`, `figure_asleep`; `TEXT` `HH:MM` each |
| Density | device | `density` | `TEXT`: `compact`, `roomy` |
| Glass level | device | `glass_level` | `TEXT`: `clear`, `thicker`, `solid` |
| See-through launcher | device | `see_through_launcher` | switch |
| Sounds of a conversation | device | `conversation_sounds` | switch |
| Other sounds | device | `other_sounds` | switch |
| The sound of a clipboard item sent to a desktop (on when not set) | device | `clipboard_arrival_sound` | switch |
| What a click on a desktop's card of a ringing timer does (stop when not set) | device | `timer_card_click` | `TEXT`: `stop`, `open_timers` |
| Vibration | device | `vibration` | `TEXT`: `on`, `off_in_conversation`, `off` |
| Reduced motion | device | `reduced_motion` | switch |
| Chat text size | device | `chat_text_size` | `TEXT`: `small`, `medium`, `large` |
| Line of text on the call | device | `call_text_line` | switch |
| The four pinned areas (wire key `pinned_areas`: a list of `{ pin_position, pinned_kind, pinned_key }`) | `device_pinned_areas`, a row each | `device_id`, `pin_position`, `pinned_kind`, `pinned_key` | `TEXT`; `INTEGER` 1 to 4; `TEXT`: `area`, `list`, `module_screen`; `TEXT` |
| The screen the app opens on | device | `opening_screen` | `TEXT`, one of `overview`, `assistant`, `timeline` or `chat` |
| The assistant last picked, at the start, and of the push-to-talk key | device | `last_picked_assistant_id`; `starting_assistant_id`; `push_to_talk_assistant_id` | `TEXT` each, the id of an assistant; not set in the last two: the last picked one. An id that is not on the device is passed over |
| Sync copies from a password manager (off when not set) | device | `sync_password_manager_copies` | switch |
| Kiosk mode (on when not set) | device | `kiosk_mode` | switch |
| How long a card that was asked for stays large | household, device | `card_large_seconds` | `INTEGER` 1 to 300 |
| Whether the idle figure changes by itself | household, device | `idle_figure_changes` | switch |
| How a conversation started by the wake word goes on after an answer | household, device | `conversation_mode` | `TEXT`: `assistant_decides`, `continuous` |
| The long silence that ends a conversation started by the wake word | household, device | `conversation_silence_seconds` | `INTEGER` 5 to 300 |
| Archive old conversations | household | `archive_old_conversations`; `archive_after_days`, `delete_archived_after_days` | switch; `INTEGER` each |
| A reminder that an approval is waiting, at the end of every third answer | person | `approval_reminder_after_answers` | switch, on by default |
| A reminder that an approval is waiting, after silence | person | `approval_reminder_on_silence` | switch, on by default |
| Volume and brightness of a tablet | device | `volume_percent`, `brightness_percent` | `INTEGER` 0 to 100 each |
| Guests allowed | household, device | `guests_allowed` | switch |
| A household device's wallpaper gallery | household (all household devices), device | `wallpaper_gallery_id` | `TEXT`, the key of a gallery |
| The pinned glance bar | household, device | `pinned_glance_bar_kind`; `pinned_glance_bar_list_id` | `TEXT`: `alarms`, `urgent_items`, `list`; `TEXT`, the list of a `list` bar |
| The kinds of glance bar and their order | `device_glance_bar_kinds`, a row each | `device_id`, `kind_position`, `glance_bar_kind` | `TEXT`; `INTEGER`; `TEXT`: `alarms`, `urgent_items`, `list` |
| The chosen lists of the glance bars | `device_glance_bar_lists`, a row each, two at most | `device_id`, `list_position`, `list_id` | `TEXT`; `INTEGER`; `TEXT` |
| Keeping the snippets of wrong voice matches | household | `keep_wrong_match_snippets` | switch |
| The main action of a notification | person, device | `notification_main_action` | `TEXT`: `open`, `acknowledge` |
| The household devices that may say more of a person's notifications (key `household_devices_that_say_more`). Only the person themselves changes it | `person_devices_that_say_more`, a row per device | `person_id`, `device_id` | `TEXT` each |
| The household time zone | household | `household_time_zone` | `TEXT`, an IANA name; empty is UTC |
| Whether the time zone was taken from a device and not chosen | household | `household_time_zone_from_device` | switch |
| [The household's address](networking.md#the-households-address). Only the first set-up writes it | household | `household_address` | `TEXT`, a number address or a domain name, without a port; empty until it is chosen |
| How the assistants talk | household | `assistant_way_of_talking` | `TEXT`; empty is the words that come with Heem |
| A person's morning time | person | `morning_minute` | `INTEGER`, a minute of the day |
| How often a person gets the digest email | person | `digest_frequency` | `TEXT`: `off`, `hourly`, `daily`; empty is off |
| When the daily digest email comes | person | `digest_daily_minute` | `INTEGER`, a minute of the day; empty is 480 |
| The night without an hourly digest email | household | `digest_night_starts_minute`, `digest_night_ends_minute` | `INTEGER` each, a minute of the day; empty is 1320 and 420 |
| The notification routing rules | `notification_routing_rules`, a row per rule; `notification_routing_rule_targets`, a row per target; `notification_routing_rule_windows`, a row per weekday a window holds | rules: `rule_id`, `rule_position`, `owner_person_id`, `source_name`, `arrival`; targets: `rule_id`, `target_position`, `target_device_id`, `target_person_id`; windows: `rule_id`, `weekday`, `start_minute`, `end_minute` | rules: `TEXT` key, `INTEGER`, `TEXT` (empty for the household's), `TEXT` (empty for everything), `TEXT`: `silent`, `sound`, `spoken`; targets: `TEXT`, `INTEGER`, `TEXT`, `TEXT`, exactly one of the two set; windows: `TEXT`, weekday, minute, minute. A rule with no windows holds always |
| Quiet hours | `person_quiet_hours_windows` and `device_quiet_hours_windows`, a row per weekday a window holds | `person_id` or `device_id`, `weekday`, `start_minute`, `end_minute` | `TEXT`, weekday, minute, minute; an end that is not after the start runs past midnight |
| The advanced mode of the chat's history | person | `chat_history_advanced_mode` | switch |
| Wake word sensitivity | household, device | `wake_word_threshold` | `REAL` 0 to 1, the lowest match score that wakes |
| Interruption numbers | household, device | `interruption_pause_after_ms`, `interruption_silence_reset_ms`, `interruption_resume_after_ms` | `INTEGER` each: 100 to 10000, 100 to 5000, 500 to 30000 |
| The silence that ends a person's turn | household, device | `turn_end_silence_ms` | `INTEGER`, 300 to 5000 |
| Interface language | household, device | `interface_language` | `TEXT`, a BCP 47 tag such as `en` |
| How long settled things are kept in Notifications | household | `settled_notifications_kept_days` | `INTEGER` |
| How long history is kept, per kind | `household_history_retention` (`history_kind`, `kept_days`) and `person_history_retention` (`person_id`, `history_kind`, `kept_days`), a row each | `kept_days` | `INTEGER`; empty is forever |
| The feedback repository | household | `feedback_repository` | `TEXT`. See [feedback](feedback.md) |
| The speech to text provider, the text to speech provider, the language and the voice | household (migration `21-speech-settings`, split by a migration of its own) | `speech_to_text_provider`, `text_to_speech_provider`, `speech_language`, `speech_voice` | `TEXT` each; a provider takes `local` only |

## The four pinned areas

- **They are kept per device.** A phone, a desktop and a tablet each
  have their own four. The server stores them for the device, so that an
  admin can set them for a household device. A person's second device
  starts with the default four, not with those of the first.
- **On a personal device the person chooses them,** on that device.
- **On a household device an admin sets them,** from the admin panel: a
  tablet, a phone and a computer alike. It
  starts with the assistant, Lists, Timeline and Chat, and a change shows
  on it at once. The
  tablet shows no sign that they were set by an admin and no pencil to
  change them.
- Anything can be pinned: an area, a single list such as Shopping, and
  later a screen of a module.

## Who may change what

| Setting of | Who may change it |
|---|---|
| The household | An admin, who is also the only one who may read household-scope settings through the admin settings messages |
| A person | That person. What an admin may change for someone else is in [identity and sharing](identity-and-sharing.md) |
| A personal device | The person it belongs to, and an admin. See [identity and sharing](identity-and-sharing.md) |
| A household device: its comfort settings (`volume`, `brightness`, `chat_text_size`, `night_screen`) | Anyone at the tablet |
| A household device: the assistant last picked (`last_picked_assistant_id`) | Anyone at the device |
| A household device: the lists on its glance bars (`glance_bar_lists`) | An admin, and any recognised household member, by voice or in the tablet's settings |
| A household device: its accent | An admin, in the tablet's own settings, with an emailed admin code that the server checks (decisions 1626 and 2100) |
| A household device: everything else | An admin, in the admin panel only. The tablet's own settings hold the comfort settings, the choice of glance bar lists, the accent, the [reset](#reset), the row "For an admin" and the dangerous section, and nothing else. See [household tablet](../clients/household-tablet.md) |

- **A tablet's comfort settings are** volume, brightness, the size of
  the chat's text, and how dark it gets: the keys `volume`, `brightness`,
  `chat_text_size` and `night_screen`. A save of one of them that comes
  from the household device itself needs no admin. A save of the same key
  from another device needs an admin.
- **The lists on a tablet's glance bars are the key** `glance_bar_lists`.
  An admin or any identified person of the household may save it, from
  any device.
- **A key on the wire and where it is stored:** `volume` and
  `brightness` are stored in the columns `volume_percent` and
  `brightness_percent`, and `glance_bar_lists` in the table
  `device_glance_bar_lists`. `night_screen` is stored in the column of
  that name, and `night_starts_at` and `night_ends_at` belong to the same
  setting: the hours of the night screen. See
  [the columns](#the-columns).
- **Through the admin settings messages a member reads and writes only
  their own person scope and their own devices.** The household scope is
  read and written by an admin only.
- **The speech engines are built in the running server** by the package
  Speech engines in the server, so that the speech tests of the admin
  panel work outside tests.
- **The emailed admin code at a tablet** goes to every admin of the
  household; the tablet asks for no email address. See
  [household tablet](../clients/household-tablet.md#what-it-is).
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
  admin panel, the desktop settings and the app. "Report a bug" and
  "Suggest a feature" are no settings: they have Send, and leaving asks
  nothing. See [feedback](feedback.md).
- **The list of unsaved changes,** each with its value before and after,
  comes after the first designs, possibly before the first release. The
  client has what it needs, since it holds the saved value.
- **Each change says what it was based on.** See
  [data and sync](data-and-sync.md#two-changes-to-the-same-record): when
  someone else changed the same setting first, the server refuses the
  change with an error that says so, and what the value is now. The
  other changes of the batch are applied and the refused one is
  reported, since settings are separate.
- **The admin panel's save is last write wins.** `settings.write`
  carries no version. When the value changed since the panel read it, the
  server tries once more on the newer value. A device's save through sync
  is still refused when it is based on an old version.
- **A change that cannot be sent yet waits, in the desktop client and the
  phone and tablet app.** It is kept on the device,
  marked "Waiting to send", and counted in the top bar. When the server
  confirms it, the mark and the count go away and nothing is said. A save
  in the admin panel needs the server's acknowledgement: nothing unsent is
  kept there, and it says that the server cannot be reached.
- **The shared page in the desktop app reads and saves settings through
  messages between the page and the core,** answered from the device
  store, not through the server. The core keeps the change and sends it
  through sync. See
  [the desktop's shared screens](../clients/desktop.md#the-shared-screens).
- **A dangerous action is not part of a batch.** It asks, and then acts
  at once. Resetting an app or a device, removing a device and signing
  out are of this kind. They live in a section of their own at the end
  of the settings, on every client. A dangerous action that needs the
  server does not wait in an outbox: it does not work while home cannot be
  reached. A bug report or a suggestion does wait, see
  [feedback](feedback.md).

## Reset

Resetting an app or a device is in its settings, in the dangerous
section, on every client including the web app. It clears what the
device holds and returns it to its first-run screen. On a household
device it is for an admin, except while home cannot be reached: then
anyone at the device can reset it after typing the word. A household
computer follows the same rule, and its Sign out keeps this computer's own
choices, as below. A reset asks the server to remove the device, and a
device that is reset is set up again as new. If home cannot be reached, or
the server answers with an error, the device is cleared all the same, and
the record stays until an admin removes it.

**Reset and Sign out on a personal desktop and the phone.** Both remove
the device at the server and clear everything of the person and the
household.

- **Sign out** keeps this computer's own choices: listening mode,
  push-to-talk keys and microphone. It needs home: without home it does
  nothing. When the server answers with an error, the device is signed
  out and cleared all the same, and its record stays until an admin
  removes it, as with a reset.
- **Reset** clears those choices too, and also works without home.

The phone has none of those three choices, so there the only difference
is that Reset works without home. A personal web app follows the phone.

**A web app also ends push when it is cleared,** at a Reset with or without
home, and at a Sign out once that goes through. Otherwise the next person at
that browser could read what the server still sends. In this order:

1. The sign-in is marked as ended in the browser. The service worker looks at
   that right before it shows anything, and then shows no text of the last
   person.
2. Push is ended in the browser itself, and what the service worker is still
   doing is waited for.
3. The texts it kept and the notifications that still show are cleared.

Only then is the web app cleared. When the browser refuses a step, it was not
cleared, as below.

**When home has not answered a Sign out within 10 seconds** and the person
presses Keep, the row closes and the sign-out goes on. The closed row says
"Home has not answered yet. This app signs out when it does." A household
device's Reset that home has not answered says "Home has not answered yet.
This tablet resets when it does.", naming the real device ("this phone",
"this computer"). When home wants an admin's code again, it says "An admin
has to confirm again. Nothing was cleared."

**The note of an unfinished reset** is a small file, `pending_reset.json`,
next to `server.json`, not a database table. A damaged note counts as a
Reset. A web app keeps its note in the browser's `localStorage`.

**When another person pairs a removed device,** the app clears it in the
same way as a Sign out and restarts, and keeps the new sign-in. A Reset or
a Sign out that was still waiting goes first. See
[removing a device](pairing.md#removing-a-device).

**When a device cannot be cleared,** Heem does not start. The page says
"This device could not be cleared", with "Some of what it held is still
here, so Heem did not start. Try again, or close Heem and open it again."
and a button "Try again". When a Sign out cannot finish because the
stored data is damaged, the page also has a button "Reset this app",
which clears everything, including the three choices. What a web app says is
in [the web app](../clients/web-voice.md#personal-or-household).

**Place and words on personal desktops and phones.** A last group,
"Dangerous actions", comes after About and holds both rows:

| Row | Under it | Opened | Word |
|---|---|---|---|
| "Reset this app" | "Erases its settings and sets it up again." | "This app forgets who you are, its settings and everything it keeps on this device. Changes still waiting to be sent are lost. It restarts and asks to be set up again. If home cannot be reached, an admin removes the device from the list." | Reset |
| "Sign out" | "Removes you from this device." | "This device is removed from your household and forgets everything of yours. Changes still waiting to be sent are lost. It restarts and asks you to sign in again." | Sign out |

The package "Reset and sign out on the clients" of stage 5 builds the
dangerous section, with reset and signing out, in the settings of the
desktop app and the phone app, with the danger section component and
`devices.revoke` (decision 1617). The web app gets it with its own
package. The same package builds it for the household tablet too, with
both Reset and Sign out, for an admin (decision 1626), except that while
home cannot be reached anyone can reset it after typing the word, and
Sign out is greyed out. See
[household tablet](../clients/household-tablet.md#reset-and-sign-out).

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
- **The log is filtered** by person, by kind of change and by date. The
  person filter matches who made the change, not whose setting it is. An
  owner filter can follow.
- **Entries are kept for 1 year,** like the summoning log. A change that
  was undone and its undo are deleted together, once both are too old. So
  the log always shows what was undone, and nothing is undone twice.
- **A read returns at most 200 entries,** newest first, and the next page
  is asked with a `before` position. See
  [web admin](../clients/web-admin.md#how-a-log-is-read).

## Pages made by hand

Settings pages are made by hand, so that they belong together. A page
generated from a feature's description is allowed where making one by
hand is not worth it. See [described screens](../a2ui.md).

## Open questions

None at the moment.
