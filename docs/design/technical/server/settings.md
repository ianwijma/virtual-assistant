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
- **Guests allowed is the exception.** Guests are refused where either
  the household or the device does not allow them. See
  [identity and sharing](identity-and-sharing.md).
- **Most settings have one scope only.** The table below says which.
- **A person's value applies where that person is the one using the
  device.** On a personal device that is always. On a household device
  it is only while the device recognises the person's voice, and it ends
  with the conversation. An unrecognised voice changes nothing. See
  [identity and sharing](identity-and-sharing.md).
- **The server stores each value at its own scope.** A device holds the
  values that apply to it and uses the most specific one. It does this
  from its saved copy, so settings work while home cannot be reached. A
  household device is given a person's value when it recognises that
  person, for the length of the conversation.
- **Where a value lives:** a household value in the household log, a
  person's value in that person's log, and a device's value in the log of
  the device's owner: the person for a personal device, the household for
  a household device. See [data and sync](data-and-sync.md).

## The settings

The look of each is in the visual design. This table says what is
stored, at which scope and what it starts as.

| Setting | Scope | Starts as | Notes |
|---|---|---|---|
| Accent | Household, device, person | Tide, for a new household | One of the seven built in, or a person's own: a pair of colours. A warning for a colour that is hard to read does not stop it. See [colour](../../visual/colour.md) |
| Light and dark | Device | Phone and desktop: follow the device. Household tablet: the light in the room, or the time of day where it cannot measure light | Follow the device, always light, always dark, by the time of day, or by the light in the room |
| How dark a tablet gets, and its hours | Device | | Holds which of the two night screens is used and the hours. See [household tablet](../clients/household-tablet.md) |
| Density | Device | Compact on the desktop and the admin panel, roomy on a phone and a tablet | Changed on the device or in the admin panel, for a tablet too |
| Glass level | Device | Clear | Clear, thicker or solid. See [glass](../../visual/glass.md) |
| See-through launcher | Device, on the desktop | Off | Only for a desktop that cannot blur what is behind the launcher |
| Sounds of a conversation | Device | Off | Such as the tone when an assistant starts to listen |
| Other sounds | Device | On | Such as a timer or an alarm ending, and a notification |
| Vibration | Device, on a phone | Off in a conversation | |
| Reduced motion | Device | Off | A setting only. A device is not measured. The client also follows the device's own setting, and that is read on the device, not stored |
| Chat text size | Device | Medium | Small, medium or large |
| Line of text on the call | Device | Off | Switched on from the call screen and kept on the device |
| The four pinned areas | Device | A new person: Overview, the assistant, Timeline and Chat | See [the four areas](#the-four-pinned-areas) |
| The screen the app opens on | Device | | Chosen in the app's settings on the phone |
| How long a card that was asked for stays large | Household, device | 10 seconds | |
| Whether the idle figure changes by itself | Household, device | Off | When on, it changes every 10 to 15 minutes |
| How long until a conversation closes | Household | 30 seconds | Between 20 and 30 seconds in the design. Whether a device can differ is a question below |
| Volume and brightness of a tablet | Device | | Part of a tablet's comfort settings |
| Guests allowed | Household, device | Not decided | Either switch refuses guests. The default is a question in [identity and sharing](identity-and-sharing.md#open-questions) |
| Any browser may reach the guest assistant | Household | Not decided | The default is a question in [pairing](pairing.md#open-questions) |
| A household device's wallpaper gallery | One household device, or all of them | None | Which wins when both are set is a question in [wallpapers](wallpapers.md#open-questions) |
| The pinned glance bar | Not decided | None | Set by an admin. The scope is a question in [glance bars](glance-bars.md#open-questions) |
| The main action of a notification | Not decided | Open | Open or acknowledge. The scope is a question in [notifications and routing](notifications-and-routing.md#open-questions) |
| The advanced mode of the chat's history | Not decided | Off | Shows that a screen was composed and which tools were used. See [A2UI](../a2ui.md) |
| Wake word sensitivity | Not decided | | On the Speech page of the admin panel. The scope is a question in [wake word](../voice/wake-word.md#open-questions) |
| Interface language | Not decided | | Chosen on the welcome of the setup. See the questions below |

The language of speech is set on the Speech page of the admin panel.
How it relates to each assistant's language is a question in
[speech to text](../voice/speech-to-text.md#open-questions).

Household-level retention is a household setting too. The kinds that
exist so far:

| Retention | Set at | Where it is described |
|---|---|---|
| How long settled things are kept in Notifications | Household, a month at first | [notifications and routing](notifications-and-routing.md) |
| How long history is kept, per kind | Household, and a person for their own | [data and sync](data-and-sync.md) |

## The four pinned areas

- **They are kept per device.** A phone, a desktop and a tablet each
  have their own four. The server stores them for the device, so that an
  admin can set them for a household device.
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
| A personal device | The person it belongs to |
| A household device: its comfort settings | Anyone at the tablet |
| A household device: everything else | An admin. How an admin does so at the tablet is a question in [household tablet](../clients/household-tablet.md#open-questions) |

- **A tablet's comfort settings are** volume, brightness, the size of
  the chat's text, and how dark it gets.
- **Whether a guest may change a setting** is a question below.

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
  [data and sync](data-and-sync.md#two-changes-to-the-same-thing): when
  someone else changed the same setting first, the server refuses the
  change with an error that says so, and what the value is now.
- **A change that cannot be sent yet waits.** It is kept on the device,
  marked "Waiting to send", and counted in the top bar. When the server
  confirms it, the mark and the count go away and nothing is said.
- **A dangerous action is not part of a batch.** It asks, and then acts
  at once. Resetting an app or a device, removing a device and signing
  out are of this kind. They live in a section of their own at the end
  of the settings, on every client. An action that needs the server does
  not wait in the outbox: it does not work while home cannot be reached.

## Reset

Resetting an app or a device is in its settings, in the dangerous
section, on every client including the voice page. It clears what the
device holds and returns it to its first-run screen. On a household
device it is for an admin.

## The audit log

- **Every change to a setting is in the audit log,** with who made it,
  when, and from what to what. See [the server](README.md).
- **Each entry says whether it can be undone.** A changed setting, an
  accent, pinned areas and a renamed thing can be. Removing a person or a
  device, an approval, anything that was sent and deleted data cannot,
  and the entry says why.
- **The log is filtered** by person, by kind of change and by date.

## Pages made by hand

Settings pages are made by hand, so that they belong together. A page
generated from a feature's description is allowed where making one by
hand is not worth it. See [described screens](../a2ui.md).

## Open questions

- What the language chosen on the welcome of a setup sets, and where it
  is kept: the language of the interface for the household, for a person
  or for a device, and whether it also sets the language of the default
  assistant, which selects its speech models and wake words.
  Recommendation: it sets the interface language for the device, with
  the household's as the start, and on the first-run setup also the
  default assistant's language, since English is the only one at first.
- Whether the time before a conversation closes can also be set per
  device, as the design leaves possible. Recommendation: yes. It is the
  same household-with-a-device-override rule as the card time.
- Whether a guest may change any setting by voice, apart from the
  comfort settings that anyone at a tablet may change by touch.
  Recommendation: no.
- Whether a person's second device starts with the four areas of their
  first, or with the defaults. Recommendation: the defaults.
- What happens to the rest of a batch when one change in it is refused
  because someone else changed that setting first. Options: the others
  are applied and the refused one is reported; or none is applied.
  Recommendation: the others are applied, since settings are separate.
- Whether resetting a device also removes it from the server, or leaves
  its record so that it can be set up again. Recommendation: the reset
  asks the server to remove it.
