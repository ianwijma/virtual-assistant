# Technical design

The overview of how the system is built, and a map of the documents that
describe each part. The vision and principles are in
[the overarching design](../README.md).

Status: draft. Nothing here is built yet.

## The parts

```text
                 Household server (home network)
                 |                           |
        household devices             personal devices
        tablet in kiosk mode          desktop client
        web app                       phone app
                                      web app
                                      admin panel
```

- The **server** is the hub. It holds people, devices, data, routing,
  assistants, AI and modules.
- Every **client** is a device of the server. It holds one connection,
  sends events up and offers abilities down.
- **Voice** runs through the server: summoning, speech and the assistants
  themselves.
- The **harness** is the server's own agent loop: it asks the AI model,
  runs the tools it calls and keeps what is remembered.
- A **module** is a set of tools an AI agent can call. The features
  behind the tools are part of the system. Assistants are given modules.
- The core, the server and all logic are written in Rust. The UI is
  TypeScript. It is one repository.

## Map of the documents

| Area | Start here | Documents |
|---|---|---|
| Server | [server/README.md](server/README.md) | [protocol](server/protocol.md), [pairing](server/pairing.md), [data and sync](server/data-and-sync.md), [identity and sharing](server/identity-and-sharing.md), [notifications and routing](server/notifications-and-routing.md), [AI providers](server/ai-providers.md), [networking](server/networking.md), [feedback](server/feedback.md), [email](server/email.md), [clipboard](server/clipboard.md), [lists](server/lists.md), [timers](server/timers.md), [equipment](server/equipment.md), [vault](server/vault.md), [settings](server/settings.md), [wallpapers](server/wallpapers.md), [approvals](server/approvals.md), [glance bars](server/glance-bars.md) |
| Voice | [voice/README.md](voice/README.md) | [assistants](voice/assistants.md), [summoning](voice/summoning.md), [wake word](voice/wake-word.md), [speaker identification](voice/speaker-identification.md), [speech to text](voice/speech-to-text.md), [text to speech](voice/text-to-speech.md), [voice cloning](voice/voice-cloning.md), [reply tags](voice/reply-tags.md), [character](voice/character.md), [character control](voice/character-control.md) |
| Harness | [harness/README.md](harness/README.md) | [core](harness/core.md), [backends](harness/backends.md), [tools](harness/tools.md), [skills](harness/skills.md), [memory](harness/memory.md), [voice and background work](harness/voice.md), [research](harness/research.md) |
| Figure | [figure/README.md](figure/README.md) | [figure data](figure/figure-data.md), [the figure file format](figure/figure-format.md), [custom figures](figure/custom-figures.md), [animation](figure/animation.md), [rendering](figure/rendering.md), [standards](figure/standards.md) |
| Modules | [modules/README.md](modules/README.md) | [live information](modules/live-information.md), [kitchen](modules/kitchen.md), [recipe sources](modules/recipe-sources.md); the others are named in the README |
| Clients | [clients/README.md](clients/README.md) | [desktop](clients/desktop.md), [updates of the desktop client](clients/desktop-updates.md), [mobile](clients/mobile.md), [admin panel](clients/web-admin.md), [web app](clients/web-voice.md), [household tablet](clients/household-tablet.md), [the bridge](clients/bridge.md) |
| Screens sent to devices | [a2ui.md](a2ui.md) | [media sources](media-sources.md) |
| Project | | [repository layout](repository.md), [licensing and hardware](licensing-and-hardware.md), [design tokens and bundled assets](design-tokens.md) |

What some of these documents hold:

- [settings](server/settings.md): the scopes of a setting (household,
  person, device), which wins, the settings the visual design names, and
  how a change is saved.
- [wallpapers](server/wallpapers.md): the wallpaper galleries.
- [approvals](server/approvals.md): approvals and questions from an
  assistant, and how they are kept and answered.
- [glance bars](server/glance-bars.md): the small facts on an idle
  household tablet.
- [character](voice/character.md): the character as a system, the states
  and events that drive it, and what its configuration holds.
- [figure framework](figure/README.md): how a figure is loaded, posed
  and moved in the Rust core, and drawn with three.js and three-vrm in
  the web UI.
- [household tablet](clients/household-tablet.md): what is particular to
  a household tablet, such as the idle screen, glance bars, dark by light
  or by hours, and comfort settings.
- [design tokens](design-tokens.md): the tokens source format, the
  generator, the CSS output, and the bundled fonts, icons and
  sounds.

How the system looks is in [the visual design](../visual/README.md).

## First release

| Piece | First release | After it |
|---|---|---|
| Server | Linux, on ARM and x86 | macOS, to run it on a work computer |
| Admin panel | Yes, with the core built for the browser, which proves that it builds and runs there | |
| Web app | At `/app` on the server, as a personal and as a household device | On a public domain, without installing a certificate |
| Desktop client | Linux, on X11 and Wayland, one account per computer | macOS, then Windows; several accounts on one computer, with the account switch and the passcode (decision 1620) |
| Phone and tablet app | Android, with a widget. An iPhone and an iPad use the web app | An iOS app is set aside (decision 2629) |
| System features | Notifications, feedback, lists, timers and reminders, clipboard, new-email notifications, device control | Smart-home control, sealed data and a password manager, a children's role |
| Speech | Local by default; Deepgram, ElevenLabs and Cartesia as cloud options; English | Other languages, speech on devices |

There is no dated roadmap. The build order is in
[the repository layout](repository.md#build-order), and it can change as
we learn.

## Open questions

Each subject's questions are in its own document.
