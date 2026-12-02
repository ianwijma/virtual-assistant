# Decisions

The log of what was decided, newest last. Every decision here is also
written into the design document it belongs to, which is named after it.
The design is what to read to learn how the system works; this log shows
what was decided and in what order.

"Thread" means
[the design conversation](sources/design-thread-2026-11-25.md). Dates
are 25 November 2026 unless a section says otherwise.

## From the thread

| # | Decision | Written into |
|---|---|---|
| 1 | One system, not two: the server is the hub and every client is a device | [design](design/README.md) |
| 2 | The server runs on the home network and needs no internet | [design](design/README.md), [server](design/technical/server/README.md) |
| 3 | The server is the default home for data; clients write locally first and are never blocked by it | [data and sync](design/technical/server/data-and-sync.md) |
| 4 | Notifications are server-first; the desktop is a source and a display | [notifications and routing](design/technical/server/notifications-and-routing.md) |
| 5 | Private by default; roles are admin, member and restricted; an admin can read all data for now, and that access is logged | [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 6 | Home network only by default; remote access is opt-in through Tailscale | [networking](design/technical/server/networking.md) |
| 7 | One monorepo, Rust first; another language only for UI and platform glue | [design](design/README.md), [repository](design/technical/repository.md) |
| 8 | No open-ended prototyping; risky choices sit behind boundaries | [design](design/README.md) |
| 9 | The server is written fresh; the earlier voice assistant is a reference, and its summoning rules are not copied | [design](design/README.md), [summoning](design/technical/voice/summoning.md) |
| 10 | AI is part of the core; providers from day one are Claude Code, Codex, OpenRouter and Ollama | [AI providers](design/technical/server/ai-providers.md) |
| 11 | A2UI is core, in three tiers: commands, catalog components, generated surfaces | [A2UI](design/technical/a2ui.md) |
| 12 | Every app has built-in bug reports and feature suggestions, filed as GitHub issues through the server | [feedback](design/technical/server/feedback.md) |
| 13 | One visual identity across all apps, from one set of design tokens | [visual design](design/visual/README.md) |
| 14 | Two web clients: a full admin panel and a light voice page | [clients](design/technical/clients/README.md) |
| 15 | Summoning includes identifying the speaker, so permissions follow the person | [summoning](design/technical/voice/summoning.md) |
| 16 | Toolkits: Slint for the desktop, native shells on phones, Rust compiled to WebAssembly for the admin panel | [clients](design/technical/clients/README.md) |
| 17 | The project is open source and earns money by selling hardware later | [licensing and hardware](design/technical/licensing-and-hardware.md) |

## From planning

| # | Decision | Written into |
|---|---|---|
| 18 | The licence is GPLv3, not AGPLv3 | [licensing and hardware](design/technical/licensing-and-hardware.md) |
| 19 | A clean rewrite: nothing is ported from the earlier voice assistant | [design](design/README.md) |
| 20 | The repository holds documents only for now | [repository](design/technical/repository.md) |
| 21 | The plan lives in the repository as Markdown, not in GitHub issues | [repository](design/technical/repository.md) |
| 22 | "Virtual Assistant" is a working title, with `va-` as a neutral prefix | [repository](design/technical/repository.md), [visual design](design/visual/README.md) |
| 23 | Pull requests go into `develop`; `main` receives releases | [repository](design/technical/repository.md) |
| 24 | First release: server, admin panel, voice page, Linux desktop client and Android app; macOS, Windows and iOS follow | [technical design](design/technical/README.md) |
| 25 | The desktop client is one launcher in the style of Raycast, with views for applications, window control, clipboard and notifications | [desktop](design/technical/clients/desktop.md) |
| 26 | Voice providers are modular and configurable, local and cloud; English first | [voice](design/technical/voice/README.md) |
| 27 | Feedback is among the first features and has a screen in the admin panel | [feedback](design/technical/server/feedback.md) |
| 28 | No code is written until the functionality and the interactions are agreed | [repository](design/technical/repository.md) |
| 29 | Two kinds of device: household, used by everyone, and personal, for one person; a personal device still receives household events | [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 30 | Each person configures their own notification routing, including by schedule; an admin can view and change it; the nearest device is not guessed | [notifications and routing](design/technical/server/notifications-and-routing.md) |
| 31 | The desktop client is a voice device by default: wake word, always listening, or typing | [desktop](design/technical/clients/desktop.md) |
| 32 | One AI configuration for the whole household, with any of the four providers; choosing a subscription by recognised voice can be added later | [AI providers](design/technical/server/ai-providers.md) |
| 33 | The design is split into many documents: technical and visual, one subject per file | [design](design/README.md) |
| 34 | Decisions are written into the design documents, and this log is kept as well | [design](design/README.md) |
| 35 | A2UI is part of the assistant on devices with a screen; a device without a screen gets the answer by voice, if voice is on | [A2UI](design/technical/a2ui.md) |
| 36 | There is no roadmap yet; the technical details are made clear first | [technical design](design/technical/README.md) |
| 37 | The speech design starts from the earlier voice assistant's working speech pipeline; summoning is still designed fresh | [voice](design/technical/voice/README.md) |
| 38 | A device with no screen and no voice cannot be interacted with, so an assistant never answers on one | [A2UI](design/technical/a2ui.md), [protocol](design/technical/server/protocol.md) |
| 39 | The server records each device's capabilities when it is registered or updated, and sends them to the AI model so the reply fits the device, such as whether A2UI can be used | [protocol](design/technical/server/protocol.md), [AI providers](design/technical/server/ai-providers.md) |
| 40 | A module is a set of tools an AI agent can call, and nothing more; the features, their settings and their storage are part of the system; modules are given to assistants, and one module can be given to several | [modules](design/technical/modules/README.md), [server](design/technical/server/README.md) |
| 41 | Keyboard shortcuts are per device, kept on that device, not server-wide | [desktop](design/technical/clients/desktop.md) |
| 42 | A new feature is built into the system first; a module then adds the tools for it | [modules](design/technical/modules/README.md) |
| 43 | An action that needs the server, including one started by a shortcut, talks to the server and shows a loader or a similar sign while it waits | [clients](design/technical/clients/README.md), [desktop](design/technical/clients/desktop.md) |
| 44 | Every person has an account on the server and signs in with an email address and a password | [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 45 | Once a household device recognises a person's voice, it can give that person their own information | [identity and sharing](design/technical/server/identity-and-sharing.md), [speaker identification](design/technical/voice/speaker-identification.md) |
| 46 | Listening for a wake word is a setting of the device; a device without its own settings is set in the admin panel | [wake word](design/technical/voice/wake-word.md) |
| 47 | Assistants are assigned to chosen devices or to all devices, and people can create their own assistants | [assistants](design/technical/voice/assistants.md) |
| 48 | An assistant can act on or send to another device; the other person does not have to accept for now | [assistants](design/technical/voice/assistants.md) |
| 49 | The phone and tablet app is one app; at install it is set up as a personal device or as a household device, each with its own sign-in flow | [mobile](design/technical/clients/mobile.md), [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 50 | A computer can hold several accounts, switched with a short passcode | [identity and sharing](design/technical/server/identity-and-sharing.md), [desktop](design/technical/clients/desktop.md) |
| 51 | What guests, children and unrecognised voices may do is configurable; the starting point is things that touch nobody's private data | [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 52 | Household things, such as a shopping list, are shared across the household by default; a share can be to named people or to the household | [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 53 | An assistant acting for a person can read what others have shared with that person | [identity and sharing](design/technical/server/identity-and-sharing.md), [assistants](design/technical/voice/assistants.md) |
| 54 | One server per household; another household or a workplace is a separate server, and a person has an account on each; linking servers is not needed for now | [server](design/technical/server/README.md), [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 55 | Removing a person is a soft deletion | [data and sync](design/technical/server/data-and-sync.md), [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 56 | `docs/open-questions.md` is the full list of open questions; a new question raised by an answer is added there, not asked in conversation | [design](design/README.md) |
| 57 | A household device speaks personal information only when its owner asks with the wake word and their voice is recognised; never unprompted | [identity and sharing](design/technical/server/identity-and-sharing.md), [notifications and routing](design/technical/server/notifications-and-routing.md), [speaker identification](design/technical/voice/speaker-identification.md) |
| 58 | The wake word belongs to the assistant; a device can override it, in an advanced setting | [wake word](design/technical/voice/wake-word.md) |
| 59 | A personal assistant is on a household device only if assigned there; nobody is tracked through the home, and presence is known only at a recognised wake word | [assistants](design/technical/voice/assistants.md), [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 60 | A source connected through a person's own account is private to them; household things are shared by default | [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 61 | Account switching on a computer covers different people in one household and one person's accounts on different servers | [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 62 | For the first release the server runs on Linux, on ARM and x86 | [server](design/technical/server/README.md) |
| 63 | Without the server, local features and synced data keep working; the assistant, voice and anything involving another device wait and show it | [clients](design/technical/clients/README.md), [desktop](design/technical/clients/desktop.md) |
| 64 | Speech to text and text to speech run on the server only for now; on-device speech stays possible later | [speech to text](design/technical/voice/speech-to-text.md), [text to speech](design/technical/voice/text-to-speech.md) |
| 65 | The first release has base modules for feedback, notifications, timers and reminders, and device control; more follow | [modules](design/technical/modules/README.md) |
| 66 | No Home Assistant integration; smart-home systems are integrated directly later, with Home Assistant's code as an example | [modules](design/technical/modules/README.md) |
| 67 | Only an admin adds a household device: a shareable invite code or QR code registers the device, and an admin then approves it | [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 68 | There are no passwords; a person signs in with their email address and a one-time code sent to it. This replaces the password in decision 44 | [identity and sharing](design/technical/server/identity-and-sharing.md), [mobile](design/technical/clients/mobile.md), [admin panel](design/technical/clients/web-admin.md) |
| 69 | Every member manages their own settings, in the phone app first, and also in the desktop client and the admin panel; an admin also manages the household and the server | [admin panel](design/technical/clients/web-admin.md), [mobile](design/technical/clients/mobile.md) |
| 70 | Sign-in codes are sent through a mail account the admin enters; a relay hosted by the project may come later | [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 71 | Without internet, a new device is signed in with a code from an already signed-in device or one an admin issues; otherwise it is not possible | [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 72 | First-run setup of a server is done in the admin panel | [admin panel](design/technical/clients/web-admin.md) |
| 73 | A voice page is set up as personal or household when opened, with the same flows as the phone app | [voice page](design/technical/clients/web-voice.md) |
| 74 | First-run setup creates a default household assistant, used by everyone on every device until customised | [assistants](design/technical/voice/assistants.md) |
| 75 | A conversation is remembered for a short time and then starts fresh; there is no memory across conversations for now, and remembering on request is a tool of a lists module | [assistants](design/technical/voice/assistants.md), [modules](design/technical/modules/README.md) |
| 76 | Only an admin assigns an assistant to a household device; a person puts their own assistant on their own devices | [assistants](design/technical/voice/assistants.md) |
| 77 | An assistant may act on the speaker's own devices, household devices and other people's devices | [assistants](design/technical/voice/assistants.md) |
| 78 | An assistant does not ask for confirmation before acting, for now; confirmation is added when a tool needs it | [AI providers](design/technical/server/ai-providers.md) |
| 79 | Unrecognised voices are served by guest assistants: assistants marked to answer anyone, with guest-level tools; there can be several | [identity and sharing](design/technical/server/identity-and-sharing.md), [assistants](design/technical/voice/assistants.md) |
| 80 | Several AI providers can be configured, and each assistant uses exactly one; nobody overrides it per person. This replaces the single household configuration | [AI providers](design/technical/server/ai-providers.md) |
| 81 | A subscription's command-line tool runs on the server | [AI providers](design/technical/server/ai-providers.md) |
| 82 | An assistant that is not a guest assistant gives an unrecognised voice a short refusal, for now | [summoning](design/technical/voice/summoning.md), [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 83 | A guest assistant that recognises the speaker acts with that person's permissions | [identity and sharing](design/technical/server/identity-and-sharing.md), [assistants](design/technical/voice/assistants.md) |
| 84 | A module is both a grouping of tools around a subject and the place where those tools are written; core features and shared parts stay in the system | [modules](design/technical/modules/README.md) |
| 85 | When several devices hear the wake word, the one that heard it loudest and clearest answers; the choice is a replaceable step | [summoning](design/technical/voice/summoning.md) |
| 86 | A feature's data lives on the server as a system feature; a module exposes it as tools, and switching a module off loses nothing | [modules](design/technical/modules/README.md) |
| 87 | A reply can carry tags next to its words, for character expressions and for "keep listening"; tags are removed before speech | [reply tags](design/technical/voice/reply-tags.md) |
| 88 | A follow-up without the wake word is possible only when the reply carried the "keep listening" tag | [reply tags](design/technical/voice/reply-tags.md), [summoning](design/technical/voice/summoning.md) |
| 89 | A voice not matched with enough certainty counts as unrecognised; there is no in-between level and no PIN or phone fallback | [summoning](design/technical/voice/summoning.md), [speaker identification](design/technical/voice/speaker-identification.md) |
| 90 | A routing rule can send to the person's own devices, household devices and other people; household sources have rules too | [notifications and routing](design/technical/server/notifications-and-routing.md) |
| 91 | A routing rule has four parts: what, when, where and how it arrives; the first matching rule is used | [notifications and routing](design/technical/server/notifications-and-routing.md) |
| 92 | Every client has our own look; nothing mimics the host desktop, not even as a theme | [visual](design/visual/README.md) |
| 93 | A household device invite can be limited in number of devices and in time, per invite; both are unlimited by default | [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 94 | The account passcode is asked for when switching account, when the client starts and when the computer is unlocked | [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 95 | The first release has two roles, admin and member; a restricted role for children comes later | [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 96 | A shared item appears among the receiver's own items, marked, and in a "shared with me" view | [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 97 | Lists, timers and alarms, household devices and assistants, and announcements are household things by default | [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 98 | A removed person's data is never erased and can always be restored | [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 99 | After a "keep listening" tag, anyone may answer without the wake word, for a few seconds | [reply tags](design/technical/voice/reply-tags.md) |
| 100 | Tags are never shown or spoken; whether a device shows a character is a capability, and without it character tags are not offered to the model and are removed if returned | [reply tags](design/technical/voice/reply-tags.md), [protocol](design/technical/server/protocol.md) |
| 101 | "Stop" while something rings or while the assistant speaks, and "snooze" on an alarm, work without the wake word | [summoning](design/technical/voice/summoning.md) |
| 102 | An assistant has a list of wake words chosen by the household, with room for other spellings; people record the wake words, and the recordings are used to recognise them | [wake word](design/technical/voice/wake-word.md), [speaker identification](design/technical/voice/speaker-identification.md) |
| 103 | A person records the wake words on any of their devices with a microphone | [speaker identification](design/technical/voice/speaker-identification.md) |
| 104 | Voice recordings and voiceprints stay on the server, and a person can delete their own | [speaker identification](design/technical/voice/speaker-identification.md) |
| 105 | The first cloud speech providers are Deepgram for speech to text, and ElevenLabs and Cartesia for text to speech | [speech to text](design/technical/voice/speech-to-text.md), [text to speech](design/technical/voice/text-to-speech.md) |
| 106 | Lists are a system feature with a module in the first release | [lists](design/technical/server/lists.md), [modules](design/technical/modules/README.md) |
| 107 | The default assistant can be removed, provided other assistants cover what it did | [assistants](design/technical/voice/assistants.md) |
| 108 | A timer or alarm rings where it was set, and can be asked to ring elsewhere | [timers](design/technical/server/timers.md) |
| 109 | A notification that matches no rule falls back to its owner's phone; a household one goes to the admin's phone and the history | [notifications and routing](design/technical/server/notifications-and-routing.md) |
| 110 | Quiet hours exist per person and per device | [notifications and routing](design/technical/server/notifications-and-routing.md) |
| 111 | Every personal device shows the notification centre, with personal and household notifications, and a notification is controlled from anywhere | [notifications and routing](design/technical/server/notifications-and-routing.md) |
| 112 | An assistant is given a module whole; single tools are not switched off, for now | [modules](design/technical/modules/README.md) |
| 113 | A feedback report arrives in the admin panel first; an admin is notified, reviews a preview of the GitHub issue and creates it under their own account with their own token | [feedback](design/technical/server/feedback.md) |
| 114 | Timers and alarms ring on a device; a reminder is a notification at a set time, routed like any other; alarms and reminders can repeat | [timers](design/technical/server/timers.md) |
| 115 | A timer or alarm whose device is off falls back like a notification: to the setter's phone, or to other household devices | [timers](design/technical/server/timers.md) |
| 116 | A list entry is like a Google Keep note: a list of items to tick off, or plain text | [lists](design/technical/server/lists.md) |
| 117 | Anyone may file feedback, including an unrecognised voice through a guest assistant | [feedback](design/technical/server/feedback.md) |
| 118 | Email accounts connect through any IMAP server, Google sign-in or Microsoft sign-in from the start | [email](design/technical/server/email.md) |
| 119 | Credentials and other secrets are kept encrypted on the server in one vault, a system feature | [vault](design/technical/server/vault.md), [email](design/technical/server/email.md) |
| 120 | Clipboard sync between a person's devices is on by default, and clipboard content is encrypted in storage and in transit | [clipboard](design/technical/server/clipboard.md) |
| 121 | History is kept forever by default, with a limit that can be set per kind | [data and sync](design/technical/server/data-and-sync.md), [clipboard](design/technical/server/clipboard.md) |
| 122 | The vault holds system secrets, which the server can use, and each person's encrypted data, which only that person's devices can read; the server, admins and assistants cannot | [vault](design/technical/server/vault.md), [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 123 | Clipboard history is a person's encrypted data; an assistant cannot read it by default, and when allowed it is sent from a device that holds the key | [clipboard](design/technical/server/clipboard.md), [vault](design/technical/server/vault.md) |
| 124 | The vault is also a password manager, using the same personal keys | [vault](design/technical/server/vault.md) |
| 125 | A fixed spoken sentence comes from the system feature, with reusable audio; the AI model words anything that is raw data, needs character or may lead to conversation | [A2UI](design/technical/a2ui.md), [text to speech](design/technical/voice/text-to-speech.md) |
| 126 | The voice page is spoken to by default, can show the conversation as live text, and can be chatted with by typing, without spoken answers | [voice page](design/technical/clients/web-voice.md) |
| 127 | Only the clipboard and passwords are a person's sensitive data; anything an assistant must read by itself stays readable by the server | [vault](design/technical/server/vault.md) |
| 128 | The password manager is in the first release, and passwords can be shared with the household | [vault](design/technical/server/vault.md) |
| 129 | Each person gets a recovery sheet as a PDF, like 1Password's emergency kit, and an admin should be able to help recover a key | [vault](design/technical/server/vault.md) |
| 130 | Browsers do not get at a person's sensitive data in the first release | [vault](design/technical/server/vault.md) |
| 131 | Assistants should be able to use the clipboard and passwords. This reopens decisions 122 and 123: whether the server can read a person's sensitive data is an open question again | [vault](design/technical/server/vault.md), [clipboard](design/technical/server/clipboard.md) |
| 132 | An assistant asks before searching a person's clipboard; for passwords it asks twice, once to search and once before a password is decrypted | [vault](design/technical/server/vault.md), [clipboard](design/technical/server/clipboard.md), [AI providers](design/technical/server/ai-providers.md) |
| 133 | A person's clipboard history and passwords are sealed: only their devices hold the key, and the server, admins and assistants cannot read them. This settles the question reopened in 131 | [vault](design/technical/server/vault.md), [clipboard](design/technical/server/clipboard.md), [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 134 | An approval for sealed data is given on a device of that person that holds the key; that device decrypts what was asked for | [vault](design/technical/server/vault.md) |
| 135 | Every request for sealed data explains why it is needed and what will be done with it | [vault](design/technical/server/vault.md) |
| 136 | A password can be shared with a limit on views and on time, as in 1Password | [vault](design/technical/server/vault.md) |
| 137 | Recovery is by the person's recovery sheet, or by a sealed recovery copy that an admin can release | [vault](design/technical/server/vault.md) |
| 138 | There are no groups of people and no shared vaults for now; a password is shared with named people or the household | [vault](design/technical/server/vault.md) |
| 139 | A password is never spoken and never shown on a household device | [vault](design/technical/server/vault.md) |
| 140 | The core of a client is hand-built; feature screens and everything an assistant shows are described with A2UI | [A2UI](design/technical/a2ui.md) |
| 141 | Saving a generated screen for reuse is not in the first release | [A2UI](design/technical/a2ui.md) |
| 142 | The server is delivered as a single program and as a container image, and is updated from the admin panel | [server](design/technical/server/README.md) |
| 143 | Full backups are made outside the system; the server keeps daily snapshots of things such as settings and assistants, so an admin can roll one person back | [server](design/technical/server/README.md) |
| 144 | No data is brought over from the earlier voice assistant | [data and sync](design/technical/server/data-and-sync.md) |
| 145 | The visual identity starts fresh; nothing visual is reused from the earlier voice assistant | [visual](design/visual/README.md) |
| 146 | There is one look, light and dark, following the device; a person cannot choose a theme | [visual](design/visual/README.md) |
| 147 | Visual design questions are worked on in a separate thread; the planning thread covers the technical design and how the systems work together | [visual](design/visual/README.md) |
| 148 | The few tests run in CI and must pass; an agent reviews each pull request in at most two rounds, and what remains is filed as a GitHub issue | [repository](design/technical/repository.md) |
| 149 | Testing happens on the development virtual machine only, which should run an Android emulator and virtual machines of its own | [repository](design/technical/repository.md) |
| 150 | Every settings change is kept in an audit log, which an admin uses to roll a person back. This replaces the daily snapshots of decision 143 | [server](design/technical/server/README.md) |
| 151 | The default household assistant starts with every module switched on | [assistants](design/technical/voice/assistants.md) |
| 152 | Everything the launcher can do is a named command, and any command can be bound to a global shortcut on that device | [desktop](design/technical/clients/desktop.md) |
| 153 | Clipboard text syncs at once; a large item is uploaded sealed and fetched when needed, and above a size limit it stays on its device | [clipboard](design/technical/server/clipboard.md) |
| 154 | The email feature only notifies that new mail has arrived; mail is not stored, and the system is not an email reader | [email](design/technical/server/email.md), [desktop](design/technical/clients/desktop.md) |
| 155 | Each assistant has a language, which selects its speech models, voice and wake words; English only at first | [assistants](design/technical/voice/assistants.md) |
| 156 | What a new-mail notification says is configurable: the least, with the title, or with an AI summary; the email is read as it arrives but still not stored | [email](design/technical/server/email.md) |
| 157 | A notification can be replied to or opened on its source device from another device, in the first release | [notifications and routing](design/technical/server/notifications-and-routing.md) |
| 158 | iOS and macOS are built after the first release; the project publishes its own builds, and forks publish theirs | [mobile](design/technical/clients/mobile.md) |
| 159 | A vendor's AI command-line tool is never preinstalled; the admin panel installs it on request and carries its sign-in | [AI providers](design/technical/server/ai-providers.md) |
| 160 | Timings and thresholds have default values and are configurable per assistant: listening after "keep listening", the pause that ends a conversation, the silence timings, recognition strictness and enrolment recordings | [assistants](design/technical/voice/assistants.md) |
| 161 | Speed targets for the desktop and for a voice turn, and the way wakes are measured, are set as targets to tune, not gates | [desktop](design/technical/clients/desktop.md), [voice](design/technical/voice/README.md), [wake word](design/technical/voice/wake-word.md) |
| 162 | Duplicate feedback reports are not detected; they are sorted out on GitHub | [feedback](design/technical/server/feedback.md) |
| 163 | Research and proposals are done in separate threads, after the planning pull request is merged | [open questions](open-questions.md) |
| 164 | Confirmed: the wake word override is per assistant per device; an admin can connect household sources; the account passcode is four to six digits, one per account | [wake word](design/technical/voice/wake-word.md), [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 165 | Home Assistant is left out of the first release only and may be reconsidered later. This corrects decision 66 | [modules](design/technical/modules/README.md) |
| 166 | At first a person's settings live in the admin panel; the apps link into it already signed in. Device settings stay on the device. This corrects decision 69 | [admin panel](design/technical/clients/web-admin.md), [mobile](design/technical/clients/mobile.md), [desktop](design/technical/clients/desktop.md) |
| 167 | Confirmed: both offline sign-in ways are built, and emailed codes replace passwords everywhere | [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 168 | In first-run setup the mail account is set first, and the first admin confirms their address with an emailed code | [admin panel](design/technical/clients/web-admin.md) |
| 169 | A voice page that is not yet signed in or approved can already talk to guest assistants | [voice page](design/technical/clients/web-voice.md) |
| 170 | Confirmed: guest is a setting of an assistant and the default assistant starts with it on; a tool belongs to one module; modules belong to assistants; an admin sets household routing rules and can withdraw invites; removed data cannot be erased from inside the system | [assistants](design/technical/voice/assistants.md), [modules](design/technical/modules/README.md), [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 171 | Every routing rule that matches a notification is used, not only the first. This corrects decision 91 | [notifications and routing](design/technical/server/notifications-and-routing.md) |
| 172 | Confirmed: a list can be made private; a follow-up answer keeps the permissions of whoever started the conversation; wake words are typed and recordings only identify the speaker; the last assistant cannot be removed; fallbacks without a phone and with several admins | [lists](design/technical/server/lists.md), [reply tags](design/technical/voice/reply-tags.md), [wake word](design/technical/voice/wake-word.md), [assistants](design/technical/voice/assistants.md), [notifications and routing](design/technical/server/notifications-and-routing.md) |
| 173 | Confirmed: an admin without a GitHub token can read reports but not send them; remembered things are plain text entries; email credentials are system secrets; a spoken notification opens a short listening window; the voice page has a voice view and a silent chat view | [feedback](design/technical/server/feedback.md), [lists](design/technical/server/lists.md), [vault](design/technical/server/vault.md), [reply tags](design/technical/voice/reply-tags.md), [voice page](design/technical/clients/web-voice.md) |
| 174 | Confirmed: passwords are approved and decrypted on the person's own device and used as the approved request said; releasing a recovery copy does not let an admin read the data; a review takes at most two rounds | [vault](design/technical/server/vault.md), [repository](design/technical/repository.md) |
| 175 | The audit log covers every settings change from any client; a single change can be undone by an admin, or by the person for their own changes | [server](design/technical/server/README.md) |
| 176 | New emails are kept for a while, a week by default and configurable, so they can be acted on: copy a login code, summarise, ask questions, reply. This corrects decision 154 | [email](design/technical/server/email.md) |
| 177 | The person chooses the level of a new-mail notification per account, and may allow a household device to say more than the least | [email](design/technical/server/email.md) |
| 178 | Confirmed: the proposed defaults and speed targets stand as starting points; lists are in every client; only the voice page has guest use before sign-in; the quick link into the admin panel is for members and admins | [assistants](design/technical/voice/assistants.md), [voice page](design/technical/clients/web-voice.md), [admin panel](design/technical/clients/web-admin.md) |
| 179 | Only the text of a new email is kept: subject, sender, recipients, date and message text; no styling, images or attachments, and it is never shown with formatting | [email](design/technical/server/email.md) |
| 180 | A reply to an email is always shown or read back first and sent only after the person says so | [email](design/technical/server/email.md), [AI providers](design/technical/server/ai-providers.md) |
| 181 | The desktop client's wake word is detected on the server; the desktop streams its microphone while listening is on | [wake word](design/technical/voice/wake-word.md) |
| 182 | Untrusted content in a generated screen is shown as plain text only and is never acted on | [A2UI](design/technical/a2ui.md) |
| 183 | Copied HTML is to be drawn with its formatting, isolated so that it is safe; how to do that on each platform is research | [clipboard](design/technical/server/clipboard.md) |
| 184 | Sealed data and the password manager are put off until after the first release; the vault holds the system's secrets only, and the server's data is encrypted where it is stored. This replaces decisions 122 to 139 on sealed data, approvals on a device, recovery and passwords | [vault](design/technical/server/vault.md), [clipboard](design/technical/server/clipboard.md), [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 185 | A reply to, or an open of, a notification always reaches the right place: the server carries it out where it can, and otherwise it waits for the source device and the person is told | [notifications and routing](design/technical/server/notifications-and-routing.md) |
| 186 | A login code in an email is found by a simple pattern, with the AI model as backup | [email](design/technical/server/email.md) |
| 187 | Email accounts connect through IMAP only in the first release; Google and Microsoft sign-in come later. This corrects decision 118 | [email](design/technical/server/email.md) |
| 188 | Research is kept as small as possible and is done online; a small prototype is made only when a question cannot be settled otherwise. The aim is a quick first working product | [open questions](open-questions.md) |
| 189 | The default speech model and voice are small local ones, for a small footprint; set-up suggests better local or cloud options | [speech to text](design/technical/voice/speech-to-text.md), [text to speech](design/technical/voice/text-to-speech.md), [admin panel](design/technical/clients/web-admin.md) |
| 190 | Where the system suggests a paid service it uses a referral link when one exists, throughout the project | [licensing and hardware](design/technical/licensing-and-hardware.md) |
| 191 | A person can train a specific device on their voice from the phone app, saying the wake words from several places in the room | [wake word](design/technical/voice/wake-word.md) |
| 192 | We prefer public crates and contribute back to them; what does not exist and we build is published as a crate | [design](design/README.md) |
| 193 | Data on disk is protected by the operating system's disk encryption, also on sold hardware; whether the vault also encrypts its secrets is researched, and the vault is built so that this can be added later | [vault](design/technical/server/vault.md) |
| 194 | The text of an email can be shown as plain text on the person's own devices; attachments are not kept, but their presence is remembered and mentioned | [email](design/technical/server/email.md) |
| 195 | An assistant asks before searching the clipboard or using a result; the admin panel has no screen for other people's clipboard history | [clipboard](design/technical/server/clipboard.md), [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 196 | Referral links are not marked as such | [licensing and hardware](design/technical/licensing-and-hardware.md) |
| 197 | High-level proposals for how the systems work are written now, as sections marked "Proposal", for the owner to review; research is still done where a proposal needs it | [documentation](README.md) |
| 198 | The summoning states are agreed, with the voice identified while the request is listened to; the steps are separate parts that can be changed | [summoning](design/technical/voice/summoning.md) |
| 199 | A desktop can be woken by wake word, by a shortcut or launcher action, by listening always, or by typing; a shortcut mutes the microphone for the assistant | [summoning](design/technical/voice/summoning.md), [desktop](design/technical/clients/desktop.md) |
| 200 | One connection per device carries everything, with JSON control messages and binary audio; the message groups are agreed | [protocol](design/technical/server/protocol.md) |
| 201 | Every request has a timeline of how long each step took, shown in the admin panel; it records timings, not content | [voice](design/technical/voice/README.md), [admin panel](design/technical/clients/web-admin.md) |
| 202 | The protocol stays backwards and forwards compatible; breaking changes only at a major version; both sides support several versions, and on a mismatch the older side is asked to update | [protocol](design/technical/server/protocol.md) |
| 203 | The list of device capabilities and the pairing steps of a personal device are agreed | [protocol](design/technical/server/protocol.md), [pairing](design/technical/server/pairing.md) |
| 204 | A household device pairs like a personal one: it finds the server, announces itself and waits for an admin's approval; an invite code or QR code is the other way in | [pairing](design/technical/server/pairing.md), [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 205 | The server finds new versions on the project's GitHub releases page | [server](design/technical/server/README.md) |
| 206 | The steps for a voice page and for removing a device are agreed | [pairing](design/technical/server/pairing.md) |
| 207 | Data that several people can see: one log per person and one for the household, each item in exactly one; a share copies nothing | [data and sync](design/technical/server/data-and-sync.md) |
| 208 | Reply tags are written in double square brackets; the first list is agreed, with an added tag that ends the conversation and stops listening | [reply tags](design/technical/voice/reply-tags.md) |
| 209 | The starting A2UI catalog is agreed; it is modular, with smaller parts such as buttons to compose from | [A2UI](design/technical/a2ui.md) |
| 210 | An admin decides when the server updates and to which version, can silence the notice for one release, and can start an update from a script; the program updates itself, a container is updated with container tools | [server](design/technical/server/README.md) |
| 211 | A device can ask to join as a household device without an invite, pending approval; an admin can switch this off | [pairing](design/technical/server/pairing.md) |
| 212 | The server will also run on macOS after the first release, so that it can run on a person's work computer | [server](design/technical/server/README.md) |

## From the visual design thread

27 November 2026.

| # | Decision | Written into |
|---|---|---|
| 213 | Frosted glass is the design language, with Apple's Liquid Glass as the main inspiration | [glass](design/visual/glass.md) |
| 214 | The visual design is made in this order: the feel, glass and colours first, then the design language as tokens, then example components, then low-fidelity mockups of each client | [visual design](design/visual/README.md) |
| 215 | The glass is a clear blur with a bright edge, without bent light or moving highlights, and is neutral in colour | [glass](design/visual/glass.md) |
| 216 | Behind the glass: the real desktop behind the desktop launcher, a wallpaper on a household tablet that shows in full while no assistant is active, and our own backdrop everywhere else | [glass](design/visual/glass.md) |
| 217 | Glass is only for what floats above the content; the content is plain | [glass](design/visual/glass.md) |
| 218 | A device too slow for the blur shows a flat translucent tint; the device's settings for reduced transparency, increased contrast and reduced motion are followed | [glass](design/visual/glass.md), [motion](design/visual/motion.md) |
| 219 | Dark is a tinted dark grey, not black; the low-power screen of a tablet is true black and has no glass | [colour](design/visual/colour.md), [glass](design/visual/glass.md) |
| 220 | The base is neutral and a person can choose an accent; it is set per household, per device and per person, and the most specific wins; a household device takes a person's accent when it recognises their voice | [colour](design/visual/colour.md) |
| 221 | The palette has six parts; status colours are green, amber and red; text has a contrast of at least 4.5 to 1 | [colour](design/visual/colour.md) |
| 222 | Corners are clearly round, and controls are not pill-shaped | [shape and spacing](design/visual/shape-and-spacing.md) |
| 223 | The feel is calm, warm, precise and playful | [identity](design/visual/identity.md) |
| 224 | One typeface is shipped with every client, and text follows the text size set on the device | [typography](design/visual/typography.md) |
| 225 | There are two densities, compact and roomy, and icons come from an open icon set | [shape and spacing](design/visual/shape-and-spacing.md) |
| 226 | The typeface is Inter, shipped with every client | [typography](design/visual/typography.md) |
| 227 | An assistant's character is an illustrated figure | [assistant visuals](design/visual/assistant-visuals.md) |
| 228 | Motion is fluid and springy, following Apple's design, with a reduced-motion mode that also keeps old devices fast | [motion](design/visual/motion.md) |
| 229 | The desktop launcher appears with a very short animation that does not delay input | [motion](design/visual/motion.md) |
| 230 | Several designs of one thing are drawn and chosen from before many screens are drawn; every design question comes with an example | [visual design](design/visual/README.md) |
| 231 | The character gets most of the screen where the assistant is the subject, and a figure can grow from a head to a whole moving figure | [assistant visuals](design/visual/assistant-visuals.md) |
| 232 | The name and the logo are worked on now, from several candidates | [identity](design/visual/identity.md) |
| 233 | The material is the thin, clear glass over a strong backdrop ("More glass"), with content that lets a little colour through | [glass](design/visual/glass.md), [tokens](design/visual/tokens.md) |
| 234 | The desktop launcher is clear glass, about half see-through | [glass](design/visual/glass.md) |
| 235 | On a household tablet an active assistant stands as a whole figure on a stage, with a glass column for text and cards | [assistant visuals](design/visual/assistant-visuals.md) |
| 236 | Of the logo marks, "Glass pane with eyes" and "Speech drop" are worked out further and "Overlapping panes" is dropped | [identity](design/visual/identity.md) |
| 237 | "Hearth" is the candidate for the product name, until it is checked for existing products and trade marks | [identity](design/visual/identity.md) |
| 238 | The idle tablet shows the wallpaper with a large clock, small glance bars and the assistant's figure with a hint of how to call it | [tablet](design/visual/tablet.md) |
| 239 | The phone app has four main screens (overview, assistant, timeline and chat) and a person chooses which one it opens on | [phone](design/visual/phone.md) |
| 240 | On the phone, talking to an assistant shows the whole figure by default; what it shows pops up as a sheet; a person can switch to a live chat view and back | [phone](design/visual/phone.md) |
| 241 | The admin panel follows the layout of Apple's Settings, shows little at once with detail one step further in, and has a search for settings | [admin panel](design/visual/admin-panel.md) |
| 242 | The desktop launcher has a list layout and a wide layout with a preview, and the content decides which | [desktop](design/visual/desktop.md) |
| 243 | A card is a compact row by default and opens on a touch to show more | [components](design/visual/components.md) |
| 244 | A floating glass tab bar joins the four main screens of the phone app | [phone](design/visual/phone.md) |
| 245 | The idle tablet has a slim glass shelf along the bottom that holds the glance bars and on which the figure stands; there is no written hint of the wake word | [tablet](design/visual/tablet.md) |
| 246 | Talking to an assistant on the phone is like a call, as in the ChatGPT app: the figure full screen, a few simple buttons, and a switch to chat or an end to the call | [phone](design/visual/phone.md) |
| 247 | A touch on a card lifts it into a sheet over the dimmed screen, like a modal | [components](design/visual/components.md) |
| 248 | On the idle tablet the bars are at the right of the shelf, the figure stands on its left end, and the clock is large at the top left | [tablet](design/visual/tablet.md) |
| 249 | The phone call has two buttons, Chat and End, and folds into the chat: the figure shrinks into a header above the live conversation and the call goes on | [phone](design/visual/phone.md) |
| 250 | The admin panel has three columns: a glass side bar of destinations with search, a list of the destination's items, and the item's page | [admin panel](design/visual/admin-panel.md) |
| 251 | Closed cards are a list of rows, and the sheet floats over the middle of the dimmed list | [components](design/visual/components.md) |
| 252 | A design is reused across clients wherever two clients do the same thing; the voice page reuses the phone app's call | [visual design](design/visual/README.md), [voice page](design/visual/voice-page.md) |
| 253 | The first figures are simple and easy to animate from the reply tags, possibly three-dimensional, and are redesigned in full later | [assistant visuals](design/visual/assistant-visuals.md) |
| 254 | The logo mark is the glass drop, as a candidate | [identity](design/visual/identity.md) |
| 255 | A notification appears at the top right of the desktop, and several stack downward | [desktop](design/visual/desktop.md) |
| 256 | The list of requests shows a small strip of steps in each row, and one request shows its steps as bars in time | [admin panel](design/visual/admin-panel.md) |
| 257 | The first-run setup has its steps across the top and takes Apple's first setup as its example | [admin panel](design/visual/admin-panel.md) |
| 258 | The first-run setup is a welcome and then one centred pane per step, after Apple's setup, with five dots across the top | [admin panel](design/visual/admin-panel.md) |
| 259 | Text on glass is kept readable with thin glass: firmer secondary text, coloured words in solid chips, and Graphite's backdrop from its grey | [glass](design/visual/glass.md) |
| 260 | The settings of a desktop device are a view of the launcher, opened from it, and laid out like the admin panel | [desktop](design/visual/desktop.md) |
| 261 | The phone's bar has four buttons a person sets and one fixed button at its end that opens an overview of every area | [phone](design/visual/phone.md) |
| 262 | Waiting, empty and out of reach are shown as quietly as possible, and the app stays usable from its saved copy | [components](design/visual/components.md) |
| 263 | What opens grows from what was touched, and what is on both screens stays and moves into place | [motion](design/visual/motion.md) |
| 264 | The desktop settings view has three columns: groups with search, the group's settings, and the chosen setting's page | [desktop](design/visual/desktop.md) |
| 265 | The overview of all areas on the phone is a sheet that grows from the bar's fixed button, and the bar is changed in that sheet | [phone](design/visual/phone.md) |
| 266 | A design choice is made for every client at once, and a client differs only for a reason that lies in the device | [visual](design/visual/README.md) |
| 267 | The setup of a new device is the same design as the first-run setup | [admin panel](design/visual/admin-panel.md) |
| 268 | "Hearth" is not the name; the name is to mean or suggest home, homeliness or family, and may be Dutch | [identity](design/visual/identity.md) |
| 269 | Who a screen is designed for depends on the device; each device has a default density that can be changed | [shape and spacing](design/visual/shape-and-spacing.md) |
| 270 | In dark our backdrop is about half as strong on a darker base, so that secondary text on glass is readable | [glass](design/visual/glass.md) |
| 271 | The icons are Phosphor's, and we draw our own in its style where the set lacks one | [shape and spacing](design/visual/shape-and-spacing.md) |
| 272 | The name is "Heem", as the candidate until the trade mark registers are searched | [identity](design/visual/identity.md) |
| 273 | Four accents are built in and a new household starts with Tide; a person can make their own accent from two colours; Graphite is left out for now | [colour](design/visual/colour.md) |
| 274 | Choosing an accent shows a preview: all four devices for the household's accent, one for a device's | [colour](design/visual/colour.md) |
| 275 | The layout follows the width of the screen, and every screen is responsive | [visual](design/visual/README.md) |
| 276 | An assistant's figure has its own colour, the screen around it follows the person's accent, and a recognised person is named in a chip | [colour](design/visual/colour.md) |
| 277 | The simple figure with two eyes stays for now, the figures are designed in a thread of their own, and layouts leave room for a larger figure | [assistant visuals](design/visual/assistant-visuals.md) |
| 278 | An own accent is picked from pairs of colours that go together, with a two-handle colour wheel for a free choice | [colour](design/visual/colour.md) |
| 279 | A changed setting is saved with a Save button, with a dot on each changed field and a count of the changes | [components](design/visual/components.md) |
| 280 | The count of unsaved changes will open a list of them with the value before and after | [components](design/visual/components.md) |
| 281 | What needs home looks as usual while home cannot be reached, and changes wait to be sent | [components](design/visual/components.md) |
| 282 | Icons are always outlined | [shape and spacing](design/visual/shape-and-spacing.md) |
| 283 | Every area is listed in the side bar on a medium or wide screen with a person's four pinned on top; the bar with "All" is for a narrow screen; the launcher shows the four as chips | [visual](design/visual/README.md) |
| 284 | A notification is a card at the top right on a wide screen, and enters the top of the Overview's list on a narrow one, ordered by importance | [visual](design/visual/README.md) |
| 285 | Plain surfaces in light take a tint of both colours of the accent | [colour](design/visual/colour.md) |
| 286 | The call and the stage both stay as drawn, and the figure gets more room on a wider screen | [assistant visuals](design/visual/assistant-visuals.md) |
| 287 | The base carries 3% of the accent and each plain panel a soft run from 5% of its main colour to 5% of its second, in light and dark | [colour](design/visual/colour.md) |
| 288 | The call screen has three buttons, Mute, Chat and End, and a line of text of what is said that can be switched on | [phone](design/visual/phone.md) |
| 289 | A tablet with several assistants shows one figure at a time on its idle screen | [tablet](design/visual/tablet.md) |
| 290 | The welcome of the setup has the figure saying "Hello", in several languages, with the choice of language | [admin panel](design/visual/admin-panel.md) |
| 291 | Talking to an assistant is one design that folds: the call on a narrow screen opens out into the stage on a wide one | [visual](design/visual/README.md) |
| 292 | In the dark a tablet follows the light in the room: the figure sleeps when it is a little dark, only a dim clock shows when it is fully dark, and this can be set | [tablet](design/visual/tablet.md) |
| 293 | A household device shows the same controls of the call as a personal one | [visual](design/visual/README.md) |
| 294 | An own accent that makes text hard to read gives a warning and is allowed | [colour](design/visual/colour.md) |
| 295 | A person's four areas are set per device | [visual](design/visual/README.md) |
| 296 | Leaving a page with unsaved changes asks first: Save, Discard or Stay | [components](design/visual/components.md) |
| 297 | A character has its own configuration, and its colour is set there | [assistant visuals](design/visual/assistant-visuals.md) |
| 298 | Before anything is typed the launcher lists what is running and then every action, ordered by use | [desktop](design/visual/desktop.md) |
| 299 | A sheet also closes by a touch on the dimmed area around it | [components](design/visual/components.md) |
| 300 | A screen that an assistant composed looks like any other; the chat's history and the request timeline record it | [components](design/visual/components.md) |
| 301 | Our own backdrop drifts slowly and reacts to the assistant, and is calmer with reduced motion | [glass](design/visual/glass.md) |
| 302 | A household tablet's light and dark is set per device: light, dark, by the time of day or by the light in the room | [colour](design/visual/colour.md) |
| 303 | A person is marked by a photo of themselves in a ring of their accent, with their name | [colour](design/visual/colour.md) |
| 304 | The waiting line shows only once a wait has lasted about half a second | [components](design/visual/components.md) |
| 305 | The backdrop reacts to the assistant with a movement for each state and with the sound of the voice | [glass](design/visual/glass.md) |
| 306 | A person without a photo shows their initial in the ring | [colour](design/visual/colour.md) |
| 307 | Every device has a setting for light and dark, and a phone and a desktop start on following the device | [colour](design/visual/colour.md) |
| 308 | Feedback is visual first; our own sounds and the phone's vibration exist and are off unless switched on | [motion](design/visual/motion.md) |
| 309 | A card is small by default and shows large for a moment when it was asked for | [components](design/visual/components.md) |
| 310 | A conversation on a household device closes after 20 to 30 seconds without speech, set for the server and possibly per device | [tablet](design/visual/tablet.md) |
| 311 | Talking to the assistant is an action in the launcher that a person can give a shortcut; it has none at first, and Tab is not its key | [desktop](design/visual/desktop.md) |
| 312 | The launcher opens on the screen that holds the pointer | [desktop](design/visual/desktop.md) |
| 313 | The desktop settings are opened from the launcher and from an icon in the system tray | [desktop](design/visual/desktop.md) |
| 314 | The launcher closes on a click elsewhere in every view, and opens again where it was for about a minute | [desktop](design/visual/desktop.md) |
| 315 | A wallpaper comes from a gallery that an admin makes and assigns to household devices, and only household devices show one | [glass](design/visual/glass.md) |
| 316 | Members of the household will be able to add pictures to a gallery when the admin allows it | [glass](design/visual/glass.md) |
| 317 | The glass has three levels of see-through, as a setting | [glass](design/visual/glass.md) |
| 318 | The launcher's glass stays as designed over any desktop for now | [glass](design/visual/glass.md) |
| 319 | On Linux the launcher blurs the real desktop where the desktop can, shows our own backdrop elsewhere, and has an option to be see-through | [glass](design/visual/glass.md) |
| 320 | An Android tablet on Android 11 or earlier shows the flat tint | [glass](design/visual/glass.md) |
| 321 | The tokens are kept in the W3C Design Tokens format, and our own build step in Rust generates the four themes | [tokens](design/visual/tokens.md) |
| 322 | Logs and timelines use JetBrains Mono | [typography](design/visual/typography.md) |
| 323 | The admin panel shows the accent of the person signed in | [admin panel](design/visual/admin-panel.md) |
| 324 | Search results in the settings take the second and third columns as one list | [admin panel](design/visual/admin-panel.md) |
| 325 | A destination without a list of items has two columns | [admin panel](design/visual/admin-panel.md) |
| 326 | Only admins can open the request timeline | [admin panel](design/visual/admin-panel.md) |
| 327 | The audit log offers Undo only where a change can be put back safely | [admin panel](design/visual/admin-panel.md) |
| 328 | The voice page remembers in the browser how it was set up | [voice page](design/visual/voice-page.md) |
| 329 | The voice page is set up with the same choice screen as other devices | [voice page](design/visual/voice-page.md) |
| 330 | A touch on a clipboard item copies it, and holding it opens it | [phone](design/visual/phone.md) |
| 331 | The voice page is set up before it is used, unless the household allows any browser to reach its guest assistant | [voice page](design/visual/voice-page.md) |
| 332 | A new person's four areas are Overview, the assistant, Timeline and Chat, and anything can be pinned as one of the four | [phone](design/visual/phone.md) |
| 333 | The screen the app opens on is chosen in the app's settings on the device | [phone](design/visual/phone.md) |
| 334 | At small sizes the logo has a solid form | [identity](design/visual/identity.md) |
| 335 | The three levels of glass are clear, thicker and solid, set per device | [glass](design/visual/glass.md) |
| 336 | The pictures of a gallery change by themselves every few minutes | [glass](design/visual/glass.md) |
| 337 | With reduced motion the backdrop is still | [glass](design/visual/glass.md) |
| 338 | The backdrop is still in low-power mode | [glass](design/visual/glass.md) |
| 339 | Where the desktop cannot blur the launcher shows our backdrop unless see-through is switched on | [glass](design/visual/glass.md) |
| 340 | The warning for a hard-to-read colour is under the picker | [colour](design/visual/colour.md) |
| 341 | The colour wheel works with arrow keys, and has no field to type a value in | [colour](design/visual/colour.md) |
| 342 | An accent can be chosen in the admin panel and on the device | [colour](design/visual/colour.md) |
| 343 | A character's colour uses the accent's picker | [colour](design/visual/colour.md) |
| 344 | A new household tablet follows the light in the room, or the time of day | [colour](design/visual/colour.md) |
| 345 | Density is one setting per device, changed on the device or in the admin panel, tablets included | [shape and spacing](design/visual/shape-and-spacing.md) |
| 346 | Sounds and vibration are switched on per device | [motion](design/visual/motion.md) |
| 347 | Where growing is not possible a sheet rises and a page fades | [motion](design/visual/motion.md) |
| 348 | Only sheets and pressed things overshoot | [motion](design/visual/motion.md) |
| 349 | Reduced motion is a setting only; a device is not measured | [motion](design/visual/motion.md) |
| 350 | A dangerous action asks and acts at once, outside the Save bar | [components](design/visual/components.md) |
| 351 | Sent changes lose their mark without a message | [components](design/visual/components.md) |
| 352 | Composed screens and the tools that were used show in the chat's history only in an advanced mode | [components](design/visual/components.md) |
| 353 | A sheet with unsaved input asks before closing | [components](design/visual/components.md) |
| 354 | A card that was asked for stays large for 10 seconds, a time that can be set, as its sheet | [components](design/visual/components.md) |
| 355 | The next components are the ones the mockups need | [components](design/visual/components.md) |
| 356 | The voice page follows the folding call and stage design | [assistant visuals](design/visual/assistant-visuals.md) |
| 357 | A card never covers the character's head | [assistant visuals](design/visual/assistant-visuals.md) |
| 358 | A figure stands still once a card appears | [assistant visuals](design/visual/assistant-visuals.md) |
| 359 | An assistant without a figure shows a sound wave | [assistant visuals](design/visual/assistant-visuals.md) |
| 360 | Where the assistant is not the subject the character is a small head | [assistant visuals](design/visual/assistant-visuals.md) |
| 361 | A new notification puts a dot on the Overview's button on a narrow screen | [visual](design/visual/README.md) |
| 362 | The layout changes at widths of 600 and 1000, and notifications become cards from 600 | [visual](design/visual/README.md) |
| 363 | The desktop launcher does not fold | [visual](design/visual/README.md) |
| 364 | An admin sets the four areas of a household tablet | [visual](design/visual/README.md) |
| 365 | The launcher returns to neutral after one minute | [desktop](design/visual/desktop.md) |
| 366 | The tray menu holds the launcher, settings, connection state and quit | [desktop](design/visual/desktop.md) |
| 367 | Esc clears a search before it leaves the settings | [desktop](design/visual/desktop.md) |
| 368 | A notification is answered in the launcher's notification centre, not on the card on the desktop | [desktop](design/visual/desktop.md) |
| 369 | An assistant's question stays until answered or dismissed | [desktop](design/visual/desktop.md) |
| 370 | The launcher orders actions by the person's own use | [desktop](design/visual/desktop.md) |
| 371 | The sheet of all areas scrolls | [phone](design/visual/phone.md) |
| 372 | The fixed button shows a grid icon and the word All | [phone](design/visual/phone.md) |
| 373 | The line of text is switched on from the call screen and remembered | [phone](design/visual/phone.md) |
| 374 | The idle figure changes by a touch on the dots, and by itself every 10 to 15 minutes only when that is switched on | [tablet](design/visual/tablet.md) |
| 375 | The idle clock shifts now and then | [tablet](design/visual/tablet.md) |
| 376 | A tablet without a light sensor uses set hours | [tablet](design/visual/tablet.md) |
| 377 | A tablet's dark settings hold the screen and the hours | [tablet](design/visual/tablet.md) |
| 378 | A conversation closes after 30 seconds at first | [tablet](design/visual/tablet.md) |
| 379 | The character winds down before a conversation closes | [tablet](design/visual/tablet.md) |
| 380 | The default household assistant's figure greets in the welcome | [admin panel](design/visual/admin-panel.md) |
| 381 | The language is chosen on the welcome | [admin panel](design/visual/admin-panel.md) |
| 382 | A quiet link leads to the set-up where guests talk at once | [voice page](design/visual/voice-page.md) |
| 383 | The voice page is the stage on a wide screen | [voice page](design/visual/voice-page.md) |
| 384 | Four things set the look apart together: the characters, the two-colour accent, the living backdrop and our own shape | [identity](design/visual/identity.md) |
| 385 | Raycast, the Arc browser and Things are admired for their look, besides Apple's | [identity](design/visual/identity.md) |
| 386 | The name is said either way, and a line of text shows how where it is introduced | [identity](design/visual/identity.md) |
| 387 | The colour wheel sets the colour only | [colour](design/visual/colour.md) |
| 388 | A character has two colours of its own, which can be set to the same colour; nothing is done when they are like the person's accent | [colour](design/visual/colour.md) |
| 389 | Seven accents are built in: Tide, Ember, Aurora, Moss, a pink, a red and Graphite | [colour](design/visual/colour.md) |
| 390 | The sounds of a conversation are off unless switched on, and every other sound, such as a timer ending, is on unless switched off | [motion](design/visual/motion.md) |
| 391 | No colour is avoided and no check for colour-blindness is made | [colour](design/visual/colour.md) |
| 392 | There are no illustrations apart from the character | [shape and spacing](design/visual/shape-and-spacing.md) |
| 393 | English is the first language, and languages read from left to right come first | [typography](design/visual/typography.md) |
| 394 | The sounds are plain tones for now and are replaced later | [motion](design/visual/motion.md) |
| 395 | When two people changed the same thing the first change stands, and the second person gets an error | [components](design/visual/components.md) |
| 396 | Notifications are ordered by kind and then by age | [visual](design/visual/README.md) |
| 397 | The three levels are the same at every width, and a screen shows as many as fit, turning the first into a rail of icons when the third is entered | [visual](design/visual/README.md) |
| 398 | The designs are drawn and checked at a phone of 390, a tablet of 1280 by 800, a laptop of 1440 by 900 and a monitor of 2560 by 1440 | [visual](design/visual/README.md) |
| 399 | The desktop settings ask before closing with unsaved changes | [desktop](design/visual/desktop.md) |
| 400 | The launcher window grows smoothly between a plain list and a list with a preview | [desktop](design/visual/desktop.md) |
| 401 | For now only the clipboard has a preview in the launcher, which keeps several kinds of view for later features | [desktop](design/visual/desktop.md) |
| 402 | The line of text on the call screen shows only what the assistant says | [phone](design/visual/phone.md) |
| 403 | The welcome shows the greeting in a fixed handful of languages, for show | [admin panel](design/visual/admin-panel.md) |
| 404 | Settings pages are made by hand, and a generated page is allowed | [visual](design/visual/README.md) |
| 405 | The character is central to the experience and is designed in a thread of its own | [assistant visuals](design/visual/assistant-visuals.md) |
| 406 | The whole screen is the character's canvas; the character walks into view and never jumps, and becomes smaller by walking away | [assistant visuals](design/visual/assistant-visuals.md) |
| 407 | The built-in pink is Blossom and the built-in red is Cherry | [colour](design/visual/colour.md) |
| 408 | The first values of the tokens are agreed as a start | [tokens](design/visual/tokens.md) |
| 409 | The example components are agreed as the base for the rest | [components](design/visual/components.md) |
| 410 | How long an asked-for card stays large, and whether the idle figure changes by itself, are set for the household, and a device can differ | [components](design/visual/components.md) |
| 411 | The five mockups are agreed as the layouts to build from, apart from what their notes mark as not decided | [mockups](design/visual/mockups/README.md) |
| 412 | A chip in the launcher opens its area, Tab moves between the chips, and an area can have a shortcut that opens the launcher in it | [desktop](design/visual/desktop.md) |
| 413 | A shortcut is always two or more keys together, never a single letter | [desktop](design/visual/desktop.md) |
| 414 | A highlighted row has one main action on Enter, and more actions open in a panel with Ctrl and K | [desktop](design/visual/desktop.md) |
| 415 | The dark, the fully dark and the low-power state of a tablet are one screen that darkens, on which the clock is always shown | [tablet](design/visual/tablet.md) |
| 416 | The notification centre has three sections: what needs attention, what is being worked on and what is settled; a notification can be snoozed | [desktop](design/visual/desktop.md) |
| 417 | On a tablet the bar for home out of reach is across the top of the screen | [tablet](design/visual/tablet.md) |
| 418 | Resetting an app or a device is in its settings, in a section for dangerous actions | [components](design/visual/components.md) |
| 419 | Nothing marks a household tablet's pinned areas as set by an admin | [tablet](design/visual/tablet.md) |
| 420 | On a wide screen the conversation column is shown at first, and Chat hides and shows it | [visual](design/visual/README.md) |
| 421 | Enter opens a notification to read it, and a person can set it to acknowledge instead | [desktop](design/visual/desktop.md) |
| 422 | A token made from the accent is worked out wherever the accent changes | [tokens](design/visual/tokens.md) |
| 423 | The notification centre is the hub for everything that needs a person, and is called Notifications on every device | [visual](design/visual/README.md) |
| 424 | On a narrow screen the Overview's list shows the three sections of Notifications | [visual](design/visual/README.md) |
| 425 | The character is a system of its own, with behaviour that follows what happens; its states are settled in the character thread | [assistant visuals](design/visual/assistant-visuals.md) |
| 426 | One typeface family is used for the interface, and JetBrains Mono for logs and technical text in the admin panel | [typography](design/visual/typography.md) |
| 427 | Every action in the launcher has a key combination with Ctrl that means the same in every view, with a set of defaults that can be changed | [desktop](design/visual/desktop.md) |
| 428 | How dark a tablet gets can be set, and what drives the darkening: the light in the room or hours | [tablet](design/visual/tablet.md) |
| 429 | The phone's Overview has no greeting, scrolls, and folds "Settled" to one line | [phone](design/visual/phone.md) |
| 430 | The voice page comes after the first release, and is the app's talking screen in a browser, not a design of its own | [voice page](design/visual/voice-page.md) |
| 431 | The technical design is brought in step with the visual decisions in a thread of its own, after this work is merged | [visual](design/visual/README.md) |
| 432 | On a narrow screen the Overview is Notifications, with the card of the assistant on top for now | [visual](design/visual/README.md) |
| 433 | A thing moves between the sections of Notifications by itself and by hand, and within a section what needs an answer is first | [visual](design/visual/README.md) |
| 434 | Settled things are kept for two weeks to a month and shown per day | [visual](design/visual/README.md) |
| 435 | The trade mark search for the name waits until the name is used in public | [identity](design/visual/identity.md) |
| 436 | The speed of the blur is not measured ahead, and whether a toolkit can grow one thing out of another is found out during the build | [glass](design/visual/glass.md) |
| 437 | The interface is calm and precise and the characters are warm and playful; "character" is the word for an assistant's look and behaviour, "figure" for its drawn body | [identity](design/visual/identity.md) |
| 438 | Settled things are kept for a month by default, and the time can be set | [visual](design/visual/README.md) |
| 439 | A notification card leaves after about 8 seconds unless it needs an answer | [visual](design/visual/README.md) |
| 440 | A new notification stays at the top of the list until it is seen | [phone](design/visual/phone.md) |
| 441 | The sheet of a clipboard item has the desktop's actions as buttons | [phone](design/visual/phone.md) |
| 442 | The shelf holds up to three glance bars, the most pressing, and an admin can pin one | [tablet](design/visual/tablet.md) |
| 443 | An empty conversation column shows one quiet line, and mute is a slashed microphone | [tablet](design/visual/tablet.md) |
| 444 | The column shows what fits and scrolls, and a card has at most two buttons | [tablet](design/visual/tablet.md) |
| 445 | A wrong match of a voice is corrected by a touch on the chip or by voice | [tablet](design/visual/tablet.md) |
| 446 | No countdown is shown before a conversation closes | [tablet](design/visual/tablet.md) |
| 447 | An unanswered question to approve stays in Notifications; its rules are for the technical design | [tablet](design/visual/tablet.md) |
| 448 | A voice that is not recognised carries on as a guest unless guests are not allowed | [tablet](design/visual/tablet.md) |
| 449 | Anyone can change a tablet's comfort settings, and the rest is for an admin | [tablet](design/visual/tablet.md) |
| 450 | While talking, the launcher shows the character on the left and the conversation on the right | [desktop](design/visual/desktop.md) |
| 451 | The tray icon is the solid small logo in the tray's colour | [desktop](design/visual/desktop.md) |
| 452 | The account switch shows people as photo rings and asks for a passcode | [desktop](design/visual/desktop.md) |
| 453 | A device's page also holds its name, room, kind, vibration, chat text size and sign-in | [admin panel](design/visual/admin-panel.md) |
| 454 | A person's page holds name, photo, email, role, accent, devices and assistants | [admin panel](design/visual/admin-panel.md) |
| 455 | Gallery pictures change every 5 minutes by default, settable per gallery | [admin panel](design/visual/admin-panel.md) |
| 456 | The Speech page holds provider, language, voice, wake word sensitivity and tests | [admin panel](design/visual/admin-panel.md) |
| 457 | Undo covers settings and names, not people, devices, approvals, sent things or deleted data | [admin panel](design/visual/admin-panel.md) |
| 458 | At phone width the destinations are a plain list under the search field | [admin panel](design/visual/admin-panel.md) |
| 459 | A new device is set up in five short steps | [admin panel](design/visual/admin-panel.md) |
| 460 | The voice page's set-up pane is the same third step as on any device | [voice page](design/visual/voice-page.md) |
| 461 | The chat's text has three sizes, medium by default | [components](design/visual/components.md) |
| 462 | Every shared element gets its own drawn example, in a thread of its own after the visual design is merged | [components](design/visual/components.md) |
| 463 | A slider is a thick track that fills, with no knob, on every client | [components](design/visual/components.md) |
| 464 | There is no square checkbox: several things in settings are a toggle each, and the round tick marks a list item as done | [components](design/visual/components.md) |
| 465 | The chosen accent swatch carries a small tick, and the swatch for an own colour is a ring of hues | [components](design/visual/components.md) |
| 466 | A link is underlined in the text colour, and the back link is plain text with an arrow | [components](design/visual/components.md) |
| 467 | A menu has no lines between its items, its groups are set apart by a divider, and its items arrive together | [components](design/visual/components.md) |
| 468 | A select opens as a menu under its field on every client | [components](design/visual/components.md) |
| 469 | A value that cannot be changed has a dashed outline, with a copy button at its end when it can be copied | [components](design/visual/components.md) |
| 470 | A password is shown and hidden with the words Show and Hide | [components](design/visual/components.md) |
| 471 | A muted microphone is slashed, in the danger colour on a solid ground, with the word Muted | [components](design/visual/components.md) |
| 472 | The Talk button of the voice page is a pill with the word | [components](design/visual/components.md) |
| 473 | The word under a round button always sits on a small glass ground | [components](design/visual/components.md) |
| 474 | The dots of a set-up show what is done, the step now and what is to come | [components](design/visual/components.md) |
| 475 | A banner has a line in the colour of its kind under it | [components](design/visual/components.md) |
| 476 | A choice drawn as a card is shown as chosen by its outline alone | [components](design/visual/components.md) |
| 477 | A part that grows in a state moves nothing around it, and the toggle's knob widens while pressed | [components](design/visual/components.md) |
| 478 | A person's chip draws its own ring, and a photo in an avatar has a gap to its ring | [components](design/visual/components.md) |
| 479 | The text of the chat is 13, 15 or 17 (12, 13 or 15 when compact) | [components](design/visual/components.md) |
| 480 | The mockups are drawn again from the component library | [components](design/visual/components.md) |
| 481 | There is a small control of 32 (24), a large control of 52 (40) and a small icon of 18 (14) | [tokens](design/visual/tokens.md) |
| 482 | A size is shared between components where it can be, and a component may have a size of its own | [tokens](design/visual/tokens.md) |
| 483 | A wrong sign-in code shakes its boxes once | [motion](design/visual/motion.md) |
| 484 | The soft ground of a chosen radio slides to the row that is chosen | [motion](design/visual/motion.md) |
| 485 | A loader keeps turning with reduced motion | [motion](design/visual/motion.md) |
| 486 | A new notification row grows in place at the top of its list | [motion](design/visual/motion.md) |
| 487 | A count that changes pops a little | [motion](design/visual/motion.md) |
| 488 | The small movements get no tokens of their own yet | [motion](design/visual/motion.md) |
| 489 | A menu unfolds out of its control, and grows from its edge where a toolkit cannot do that | [motion](design/visual/motion.md) |
| 490 | A slider is clearly slimmer when compact | [components](design/visual/components.md) |
| 491 | A component that is meant to grow with what it holds may grow, such as a text field | [components](design/visual/components.md) |
| 492 | A small swatch carries the same tick as a regular one, and the focus ring of a chosen swatch runs behind the tick | [components](design/visual/components.md) |
| 493 | A group in a menu may have a small heading, only where it needs explaining | [components](design/visual/components.md) |
| 494 | After copying, the copy button shows a tick in the text colour | [components](design/visual/components.md) |
| 495 | The Talk pill is as high as a control | [components](design/visual/components.md) |
| 496 | The soft ground of a radio slides with the light overshoot | [motion](design/visual/motion.md) |
| 497 | A multi-line field grows to eight lines and then scrolls inside | [components](design/visual/components.md) |
| 498 | The compact slider is 12 at rest, 16 when pointed at and 20 while dragged | [components](design/visual/components.md) |
| 499 | The core components pull request is merged once the components are approved, the mockups are redrawn and the questions on the core components are answered | [components](design/visual/components/README.md) |
| 500 | The character is always shown as its whole body, never as a head alone | [assistant visuals](design/visual/assistant-visuals.md) |
| 501 | The 25 core components and their films are approved | [component library](design/visual/components/README.md) |
| 502 | The round button keeps three sizes; the mockups follow them | [components](design/visual/components.md) |
| 503 | The banner has one form and wraps where it is narrow | [components](design/visual/components.md) |
| 504 | The boxes of a code shrink evenly to share a narrow width | [components](design/visual/components.md) |
| 505 | A chip keeps its capitals in a row | [components](design/visual/components.md) |
| 506 | The whole character may stand out in a row | [components](design/visual/components.md) |
| 507 | An avatar keeps four sizes; the mockups follow them | [components](design/visual/components.md) |
| 508 | The five mockups redrawn from the component library are agreed | [mockups](design/visual/mockups/README.md) |
| 509 | The banner loses its inset form and its two-line form; one form runs edge to edge and wraps | [components](design/visual/components.md) |

## From bringing the technical design in step

29 November 2026.

| # | Decision | Written into |
|---|---|---|
| 510 | Undo is always offered for a change that can be undone, also after a later change, and sets the field back to its value before that change as the log holds it | [server](design/technical/server/README.md) |
| 511 | "First" means the first change to reach the server | [data and sync](design/technical/server/data-and-sync.md) |
| 512 | The other changes of a batch are applied when one is refused, and the refused one is reported | [settings](design/technical/server/settings.md) |
| 513 | The first-run setup sets the household's language, which is the start for every device and sets the default assistant's language; a later device's setup sets that device's interface language only | [settings](design/technical/server/settings.md) |
| 514 | Approvals travel with Notifications, settings through Sync, and glance bars are a small group of their own | [protocol](design/technical/server/protocol.md) |
| 515 | Members add pictures where an admin allows it, for each gallery | [wallpapers](design/technical/server/wallpapers.md) |
| 516 | The member who added a picture, and any admin, may remove it | [wallpapers](design/technical/server/wallpapers.md) |
| 517 | A device shows one gallery, and one assigned to the device wins over one assigned to all household devices | [wallpapers](design/technical/server/wallpapers.md) |
| 518 | An admin may change everything on another person's page | [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 519 | A person's name, photo and accent are kept in the household log, and the rest of their data in their own log | [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 520 | Guests are allowed at first, for the household and for a new household device | [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 521 | A guest changes no setting by voice | [settings](design/technical/server/settings.md) |
| 522 | Both switches count: an unrecognised voice carries on as a guest only with a guest assistant, where guests are allowed on the device and in the household | [summoning](design/technical/voice/summoning.md) |
| 523 | A wrong voice match is not corrected by choosing a person: a touch on the chip, or saying so, only reports it; the conversation carries on as a guest and the person and the admins are told the voice needs training | [speaker identification](design/technical/voice/speaker-identification.md) |
| 524 | A report of a wrong voice match is not used to improve recognition, and is only logged | [speaker identification](design/technical/voice/speaker-identification.md) |
| 525 | Any browser reaching the guest assistant is off at first, so a voice page is set up before use until an admin allows it | [pairing](design/technical/server/pairing.md) |
| 526 | The person the request is for approves it, an admin approves for household things, and nobody else | [approvals](design/technical/server/approvals.md) |
| 527 | An unanswered approval stays until answered; the assistant reminds in two ways, each an option that can be switched off; a personal approval that is ignored counts silently as No when the conversation stops | [approvals](design/technical/server/approvals.md) |
| 528 | "Seen" is kept per person | [notifications and routing](design/technical/server/notifications-and-routing.md) |
| 529 | The main action of a notification is kept for the person, and can also be set per device, which then wins on that device | [notifications and routing](design/technical/server/notifications-and-routing.md) |
| 530 | The first release accepts the gap for a tablet too old for the app and a guest with only a browser, and says so | [voice](design/technical/voice/README.md) |
| 531 | The device counts launcher use and orders its actions by it, and the counts are also sent to the server and kept as statistics | [desktop](design/technical/clients/desktop.md) |
| 532 | The settings of a household tablet that are not comfort settings are changed in the admin panel only | [household tablet](design/technical/clients/household-tablet.md) |
| 533 | A glance-bar pin is set for each device, and the household can set a default | [glance bars](design/technical/server/glance-bars.md) |
| 534 | A household tablet's glance bars show household things only | [glance bars](design/technical/server/glance-bars.md) |
| 535 | The time before a conversation closes is one setting for the whole server, and each device can differ from it | [settings](design/technical/server/settings.md) |
| 536 | A person's second device starts with the default four areas | [settings](design/technical/server/settings.md) |
| 537 | A reset asks the server to remove the device, and if home cannot be reached the record stays until an admin removes it | [settings](design/technical/server/settings.md) |
| 538 | A change that waited and was then refused is an item in Notifications under needs attention, with the person's own value and the one that stands | [data and sync](design/technical/server/data-and-sync.md) |
| 539 | The server keeps one scaled-down copy of a wallpaper picture and each device crops it to its screen | [wallpapers](design/technical/server/wallpapers.md) |
| 540 | The accounts on a shared computer are those signed in on it, taken from the people of the server, and the passcode is kept on the computer as a hash | [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 541 | A device's kind cannot change; the device is set up again | [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 542 | A household device waits for approval after the last pane | [pairing](design/technical/server/pairing.md) |
| 543 | Closing a conversation does not end its memory: the assistant remembers it for the person who started it, two minutes by default and at most one hour for now, and another person does not get it | [assistants](design/technical/voice/assistants.md) |
| 544 | There is no separate importance: what needs an answer comes first, then the newest | [notifications and routing](design/technical/server/notifications-and-routing.md) |
| 545 | Opening an item that needs no answer marks it seen only | [notifications and routing](design/technical/server/notifications-and-routing.md) |
| 546 | A settled thing past its time leaves Notifications and stays in the history, under the history's own limit | [notifications and routing](design/technical/server/notifications-and-routing.md) |
| 547 | A running timer is in Notifications under being worked on, a ringing timer or alarm under needs attention until stopped, and a reminder only when it is due | [timers](design/technical/server/timers.md) |
| 548 | The device mutes and tells the server, which holds mute as a state of the conversation | [assistants](design/technical/voice/assistants.md) |
| 549 | The device measures the level of the sound it plays and hears | [character](design/technical/voice/character.md) |
| 550 | The Speech page sets the provider and the household's default language and voice, and an assistant's own language and voice win | [speech to text](design/technical/voice/speech-to-text.md) |
| 551 | Wake word sensitivity is set per device, with a household default | [wake word](design/technical/voice/wake-word.md) |
| 552 | "Send to a device" puts the item in the clipboard history of the other device, with a short notice; writing a phone's clipboard stays a research question | [clipboard](design/technical/server/clipboard.md) |
| 553 | The server manages the glance bars, and they can be customised per device | [glance bars](design/technical/server/glance-bars.md) |
| 554 | The working out of a token from the accent is one Rust function in a shared crate, called by the clients and by the generator | [design tokens](design/technical/design-tokens.md) |
| 555 | Gallery pictures change in order | [wallpapers](design/technical/server/wallpapers.md) |
| 556 | The admin panel draws the accent preview itself and sends nothing to the real devices | [protocol](design/technical/server/protocol.md) |
| 557 | A pairing code is six digits, lasts 10 minutes, and five wrong tries cancel it; an invite code uses the same six boxes | [pairing](design/technical/server/pairing.md) |
| 558 | An alarm or a timer that a person set always rings, and the sound setting covers the other sounds | [timers](design/technical/server/timers.md) |
| 559 | The token source and the assets live under `design/`, and the generator is a crate under `crates/` | [design tokens](design/technical/design-tokens.md) |
| 560 | The build checks a contrast of 4.5 to 1 as one of the few tests in CI | [design tokens](design/technical/design-tokens.md) |
| 561 | English is the only language at first, so where translations live is looked into when a second language is added | [repository](design/technical/repository.md) |
| 562 | The owner starts the research threads, each in a thread of its own | [repository](design/technical/repository.md) |
| 563 | An approval is of one of three kinds by its matter: personal (only the person it is for), household and not important (anyone in the household) or admin (only an admin, never shown or asked on a household device) | [approvals](design/technical/server/approvals.md) |
| 564 | An approval asked in a conversation arrives on the device the person is talking to; one asked from background work arrives on the person's own devices, stays until answered and blocks the work; a time-sensitive one that is not answered in time is marked expired and stays visible as expired | [approvals](design/technical/server/approvals.md) |
| 565 | The two approval reminders are set for each person, starting from the end of every third answer and after 30 seconds of silence; when either is given, both counters start again; the numbers are settled while building | [approvals](design/technical/server/approvals.md), [settings](design/technical/server/settings.md) |
| 566 | Guests are treated as one user and share one memory, which follows the same setting for how long a conversation is remembered as everyone else | [assistants](design/technical/voice/assistants.md) |
| 567 | A household display shows a person's own data when that person asks: the assistant says it shows the list, may offer to read it out loud, and on Yes reads at most the first ten and asks whether to continue | [assistants](design/technical/voice/assistants.md) |
| 568 | How long a conversation is remembered is set for the server, for each person, and by a person for each device, and the most specific setting wins | [settings](design/technical/server/settings.md), [assistants](design/technical/voice/assistants.md) |
| 569 | Glance bars are for things worth a glance: alarms first, then urgent items such as approvals and notifications that need attention; lists are shown only when chosen for a tablet, one or two of them; a tablet shows its kinds, order and pinned bar as set for it | [glance bars](design/technical/server/glance-bars.md), [household tablet](design/technical/clients/household-tablet.md) |
| 570 | Every report of a wrong voice match sends the notice | [speaker identification](design/technical/voice/speaker-identification.md) |
| 571 | The notice of a wrong voice match goes to the admins only, with a short snippet of the wake word to listen to, and an admin can forward it to a person as a request to train their voice, or to train it for that device. This replaces decision 523, which sent the notice to the person the voice was matched to as well | [speaker identification](design/technical/voice/speaker-identification.md), [notifications and routing](design/technical/server/notifications-and-routing.md) |
| 572 | A device orders the actions of its launcher by how often it uses them, with recent use weighing more, and sends nothing to the server; there are no statistics of launcher use. This replaces decision 531, which also kept the counts on the server | [desktop](design/technical/clients/desktop.md) |
| 573 | The names of the folders in the repository are not decided; the layout as a monorepo of crates and applications is proposed by an agent when implementation starts. This replaces the folder names given in decision 559 | [repository](design/technical/repository.md), [design tokens](design/technical/design-tokens.md) |
| 574 | An approval's kind is stated by the tool that asks; the server always makes it an admin matter when it touches devices, people, roles or server settings | [approvals](design/technical/server/approvals.md) |
| 575 | A browser's storage is good enough for a voice page's credential; if it is cleared, the page is set up again with a code | [pairing](design/technical/server/pairing.md) |
| 576 | To drive a character the server sends the state of the device and a few flags (muted, winding down, a notification arrived); events are added only when a behaviour needs them | [character](design/technical/voice/character.md) |
| 577 | The server stores a character's assets with the assistant; a device fetches and keeps a copy so it draws the character while home cannot be reached; the size limit is set once the route for the figures is known | [character](design/technical/voice/character.md) |
| 578 | The wake-word snippet of a wrong match is kept by default, removed with its notice or after 30 days at the latest; an admin can switch the keeping of snippets off for the household | [speaker identification](design/technical/voice/speaker-identification.md), [settings](design/technical/server/settings.md) |
| 579 | Wallpapers have a limit on the size of one picture file, 20 MB to start with and tuned while building; there is no limit on how many pictures a gallery holds and none on total storage, unless it becomes a problem | [wallpapers](design/technical/server/wallpapers.md) |
| 580 | The work that asks for a background approval may give a time by which it needs the answer; without one the approval never expires, and there is no general time | [approvals](design/technical/server/approvals.md) |
| 581 | Guests get no memory time of their own; they follow the same setting as everyone | [assistants](design/technical/voice/assistants.md) |
| 582 | Any recognised household member, not a guest, may change by voice which lists a tablet shows on its glance bars, and may also do it in settings; only household lists can be chosen | [glance bars](design/technical/server/glance-bars.md), [settings](design/technical/server/settings.md), [household tablet](design/technical/clients/household-tablet.md) |
| 583 | The readings a to p, under To confirm in the open questions, were confirmed by the owner as written in the design | [technical](design/technical/README.md) |
| 584 | Crates and binaries are prefixed with the product's name; until the name is final they use the neutral prefix `va-`, which is then replaced | [repository](design/technical/repository.md) |
| 585 | Crates and binaries use the prefix `heem-`, after the name of the product; this replaces the placeholder `va-` of 584 | [repository](design/technical/repository.md) |
| 586 | Existing crates come first, then a contribution to one; our own crate is the last resort. A generic crate of ours gets its own unique name without the `heem-` prefix and is published only with the owner's approval | [repository](design/technical/repository.md) |
| 587 | A crate is not ruled out by its age: a complete crate that needs nothing new is fine. What rules it out is being abandoned, judged by issues and pull requests left unanswered for a long time; a maintainer who still replies is still there | [repository](design/technical/repository.md) |
| 588 | The owner approves each contribution to someone else's crate and reviews its code before it is offered; for a crate of our own the owner approves it, reviews its code and decides whether it is published | [repository](design/technical/repository.md) |
| 589 | "Heem" is the accepted name of the product; the trade mark search still comes before the name is used in public | [repository](design/technical/repository.md), [licensing](design/technical/licensing-and-hardware.md) |
| 590 | Density on a household tablet is changed in the admin panel only; on other devices it is changed on the device or in the admin panel. This narrows 345 for tablets | [settings](design/technical/server/settings.md) |
| 591 | The advanced mode of the chat's history is a setting of the person, off by default | [settings](design/technical/server/settings.md) |
| 592 | No crate of ours is published before the first release. A crate that could serve others is written as a generic crate with its own unique name, put on a list, and the owner decides after the first release, after reviewing its code, whether it is published. This replaces what 586 and 588 say about publishing | [repository](design/technical/repository.md) |
| 593 | No trade mark search is needed: "Heem" is the accepted name and no search of trade mark registers is planned. This replaces the search in 272, 435 and 589 | [identity](design/visual/identity.md), [repository](design/technical/repository.md), [licensing](design/technical/licensing-and-hardware.md) |
| 594 | The save bar is frosted glass with large round corners and floats inset from the page's edges at every width, above the tab bar on a narrow screen | [components](design/visual/components.md) |
| 595 | What dims behind a sheet is the page colour laid over at 55 percent plus a slight blur of what is behind; where a client cannot blur, the layer alone is shown (a reading) | [components](design/visual/components.md) |
| 596 | Every card sheet and form sheet has an X at its top corner; the leave sheet has Stay instead | [components](design/visual/components.md) |
| 597 | During a call a sheet opens low on the screen and everything behind it is dimmed, the figure included. This replaces the figure staying visible above the sheet | [components](design/visual/components.md) |
| 598 | The large form of an asked-for card is the card grown large in place in its list or column, showing the content of its sheet, not modal and nothing dimmed, folding back into a row after 10 seconds. This replaces the sheet that a touch opens as the large form | [components](design/visual/components.md) |
| 599 | The leave sheet is titled "Save your changes?", names what changed, and has stacked buttons: Save, Discard, Stay | [components](design/visual/components.md) |
| 600 | A dangerous action asks in place: its row grows into a section of its own that says what will happen, with a field in which the person types the name of the action before the danger button works, and Keep to go back; there is no sheet (a reading). This replaces "asks and then acts at once" in the way of asking | [components](design/visual/components.md) |
| 601 | The notification card at the top right has a header line with icon, title and time, then one line of text, and no buttons; it is answered in Notifications | [components](design/visual/components.md) |
| 602 | On medium and wide screens there is no floating top bar; the wait line, the banner and the count of waiting changes sit at the top of the page column, the count beside the page title | [components](design/visual/components.md) |
| 603 | On a narrow screen the title of the top bar is centred and the back link names the level above | [components](design/visual/components.md) |
| 604 | The composed level of the component library holds 37 components, with the A2UI catalog cards last; the six named whole screens belong to level 3 | [components](design/visual/components.md) |
| 605 | The composed components are built and shown to the owner four at a time, a batch approved before the next; the first four are the card, the sheet, the leave sheet and the save bar (a reading) | [components](design/visual/components.md) |
| 606 | The owner approved the first eight composed components as drawn: card, sheet, leave sheet, save bar, top bar, tab bar, page head and settings group | [component library](design/visual/components/README.md) |
| 607 | The blur behind a sheet is strong enough that text behind it cannot be read (answers the question on the blur) | [components](design/visual/components.md) |
| 608 | The leave sheet names up to two changes and counts the rest: "Wake word, Night dimming and 2 more have changed." | [components](design/visual/components.md) |
| 609 | The dot of a change sits after the name of the setting and before its value, on every kind of line; whether a heading carries it stays open | [components](design/visual/components.md) |
| 610 | The top bar's count of waiting changes is a chip that says "2 waiting" at the root of an area and shows only the icon and the number when drilled in | [components](design/visual/components.md) |
| 611 | On a narrow screen the page head is the sentence alone, since the title is in the top bar | [components](design/visual/components.md) |
| 612 | In a settings group the sentence that explains the group sits under its heading, above the box | [components](design/visual/components.md) |
| 613 | The tab bar's edit mode shows the four places as numbered slots with dashed edges, and the chosen one with an accent edge | [components](design/visual/components.md) |
| 614 | The tab bar marks the open area with no ground: its icon and word are in the accent, with a short accent line under the word, and the line moves to the newly opened area ("E" of the tab bar highlight board) | [components](design/visual/components.md), [motion](design/visual/motion.md) |
| 615 | At the top right three notification cards show; further ones lie stacked behind the third, and a touch on the third opens them all into one long list anchored at the top that scrolls past the foot of the screen; opening and closing are animated (a reading) | [components](design/visual/components.md), [visual](design/visual/README.md), [desktop](design/visual/desktop.md) |
| 616 | A snoozed notification says so in its second line, as the kind of thing and the time, such as "Reminder snoozed until 8:00", with the small alarm icon in front; the rule holds for every kind that can be snoozed | [components](design/visual/components.md) |
| 617 | The Settled section of Notifications is open at every width, with a label for each day. This replaces the folded "Settled" of 429 on the phone | [components](design/visual/components.md), [phone](design/visual/phone.md), [visual](design/visual/README.md) |
| 618 | While a timer rings, Stop is the one primary button, on its card and in its sheet, in every client | [components](design/visual/components.md) |
| 619 | A timer's buttons: Running has Pause, +1 minute and Cancel; Paused has Resume, +1 minute and Cancel; Ringing has Stop, +1 minute and Restart. Cancel and Restart are quiet; "+1 minute" has the plus sign and Restart starts again at the full time (a reading) | [components](design/visual/components.md) |
| 620 | A change that waits to be sent carries a second line with a crossed cloud and "Waiting to send", on rows and settings alike; on a setting it replaces the second line while it waits | [components](design/visual/components.md) |
| 621 | The checklist's sheet ends with a row "Add an item"; there is no button under the list and no "Clear ticked" for now | [components](design/visual/components.md) |
| 622 | At the top right three notification cards show; further ones lie behind the third as a deck, shown by their edges alone with no count; a touch on the third opens them all as one long list anchored at the top that runs off the foot of the screen and scrolls; while it is open no card leaves by itself and the 8 seconds start again when it folds back; opening and closing are animated | [components](design/visual/components.md), [visual](design/visual/README.md), [desktop](design/visual/desktop.md), [motion](design/visual/motion.md) |
| 623 | The opened list of notification cards closes with a touch or click outside it, Esc on a keyboard, or a small "Show less" pill above the first card; there is no timeout and the pill stays in view while the list scrolls | [components](design/visual/components.md) |
| 624 | A heading does not carry the dot of a change; only the changed setting does. A part that hides a changed setting until it is opened carries it after its name: a folded group, and a row that leads to a page with the change inside (a reading) | [components](design/visual/components.md) |
| 625 | The line under the open area of the tab bar stretches to the newly opened area: the head leaves first for Base with the standard easing and passes the new place by 4, the tail starts after Fast and catches up, and the line ends with the light overshoot; with reduced motion it fades in place ("B" of the film Tab bar line) | [motion](design/visual/motion.md), [components](design/visual/components.md) |
| 626 | The owner approved four more composed components as drawn: the all-areas sheet, the quiet states, the side bar and the list column | [component library](design/visual/components/README.md) |
| 627 | The all-areas sheet shows every area as a tile, in three columns on a narrow screen; the four areas on the tab bar are marked by a soft accent ground on their icon box; its header has Edit and an X while browsing | [components](design/visual/components.md) |
| 628 | The banner for home out of reach says "Home cannot be reached. Showing the copy from 14:02." with the button Try again; it goes at once when home is back, the thin wait line shows while waiting changes are sent, and each mark goes when its change is sent | [components](design/visual/components.md) |
| 629 | The side bar is glass; the chosen item has a soft ground with its icon and word in the accent; the four pinned areas are not listed again under "All areas"; the person is at its foot | [components](design/visual/components.md) |
| 630 | In the list column the group waiting for approval comes first; an item shows its status as a coloured dot at its end with the word first in its second line; the add button is a plain full-width button fixed at the foot; before an item is chosen the page beside it shows the destination's icon, name and one sentence | [components](design/visual/components.md) |
| 631 | The owner approved four more composed components as drawn: the danger section, the chat bar, the notification card and the notification list | [component library](design/visual/components/README.md) |
| 632 | Dangerous actions are quiet rows with their titles in the danger colour under the heading "Dangerous actions" with "These cannot be undone."; a touch grows the row in place into a section with a danger-coloured edge, "Type Reset to confirm", Keep and the danger button, which works only once the word is typed; there is no sheet. This confirms the earlier reading | [components](design/visual/components.md) |
| 633 | The chat bar is a glass pill above the tab bar with the message field and a round send button in the accent carrying an arrow pointing up; it grows upward up to eight lines | [components](design/visual/components.md) |
| 634 | One or two edges of the deck show behind the third notification card | [components](design/visual/components.md) |
| 635 | On a wide screen the list of Notifications has a head "Notifications" with a chip counting what needs the person ("3 need you"); a snoozed item and a change that waits to be sent sit in Being worked on, the snoozed one dimmed; settled items are dimmed | [components](design/visual/components.md) |
| 636 | The owner approved four more composed components as drawn: the conversation, the stage column, the call header and the call controls, with the folded call | [component library](design/visual/components/README.md) |
| 637 | In a conversation the person's messages are at the right in the accent and the assistant's at the left on a plain ground; cards sit in line between them, and a small word marks each day | [components](design/visual/components.md) |
| 638 | The stage column is a glass column at the right of the stage, about a third of it (30 percent, at least 320 and at most 400): what was said in the small text size, then the cards as rows, and the field to type at its foot; it has no heading, and the recognised person shows as a small chip under the figure | [components](design/visual/components.md) |
| 639 | The call header is the assistant's name, under it a dot and the state, and the chip of the person; it is centred on a narrow screen and at the top left on a wide one, and Muted has its dot in the danger colour | [components](design/visual/components.md) |
| 640 | The call controls are Mute, Chat and End at the foot with their words; the Captions button at the top right turns on a line of the assistant's words above the buttons. The folded call is a glass header with the small whole figure, the name and small Mute and End buttons | [components](design/visual/components.md) |
| 641 | The owner approved five more composed components as drawn: the idle shelf, the set-up pane, the accent picker, the device preview and the colour wheel | [component library](design/visual/components/README.md) |
| 642 | The idle shelf is a slim glass shelf along the bottom of the idle tablet, with the dots that switch between figures at its left and up to three glance bars at its right; a glance bar is a small flat card with an icon and two lines (the last place stays open) | [tablet](design/visual/tablet.md), [components](design/visual/components.md) |
| 643 | The set-up pane is one pane for every device: thick glass, with the dots of the steps on top, a back link, a round symbol, a title and a sentence, then the fields or choices, and Continue inside the pane | [components](design/visual/components.md) |
| 644 | The accent picker shows the seven built-in accents with their names under them and a tick on the chosen one, pairs that go together with Shuffle, the link "Make your own", a line on whether text stays readable, and the device preview beside it with small drawings of the phone, tablet, desktop and admin panel in the chosen accent | [components](design/visual/components.md) |
| 645 | The colour wheel is one ring with two handles, shows the two colours under it with their names and no colour codes, and has a switch "One colour only" | [components](design/visual/components.md) |
| 646 | The owner approved the last eleven composed components as drawn: the request timeline, the audit log, the image gallery, the character card, the launcher head, the launcher results, the launcher foot, the action panel, the clipboard item, the person picker and the timeline. All 37 composed components are now approved | [component library](design/visual/components/README.md) |
| 647 | A request in the admin panel's log is an item of the list with a small strip of its steps under it, the slowest step in the accent; the page of one request shows every step as a bar on a line of time with its name and how long it took | [admin panel](design/visual/admin-panel.md), [components](design/visual/components.md) |
| 648 | The audit log has one entry per change: the person's avatar, what changed in plain words, the old value struck through and the new one, who and when, and Undo at its end or the reason where it cannot be undone; filter chips above are for the person, the kind of thing and the time, and a label marks each day | [admin panel](design/visual/admin-panel.md), [components](design/visual/components.md) |
| 649 | The image gallery is a grid of pictures with an add tile at its end; the devices that use it show as chips, and removing a gallery is among the dangerous actions at the end of its page | [admin panel](design/visual/admin-panel.md), [components](design/visual/components.md) |
| 650 | The character card is a glass card with the whole figure, the assistant's name, its wake phrase and a chip "Household assistant" or "Personal assistant"; it stands beside the settings of the assistant and stays in view while they scroll | [admin panel](design/visual/admin-panel.md), [components](design/visual/components.md) |
| 651 | The launcher's search line has a row of chips under it, the person's four areas and All; the list shows "Running now" first, then every action with its keys at the end, the highlighted row showing Enter; the foot has the person at its left and the keys of the view at its right | [desktop](design/visual/desktop.md), [components](design/visual/components.md) |
| 652 | The action panel is a menu of more actions in groups: what every item can do, what this kind can do, and Delete last in the danger colour; with a keyboard each action shows its Ctrl key; by touch it is the menu of a held row, without keys | [desktop](design/visual/desktop.md), [components](design/visual/components.md) |
| 653 | A clipboard item is a row with the icon of its kind, its first words and when it was copied, and a pin on a pinned one; in the launcher a preview beside the list shows the whole content and where it came from | [desktop](design/visual/desktop.md), [phone](design/visual/phone.md), [components](design/visual/components.md) |
| 654 | The person picker shows people as large avatars in their rings; choosing one in the account switch asks for their passcode, with Show and Hide | [desktop](design/visual/desktop.md), [components](design/visual/components.md) |
| 655 | The Timeline is a rail with the times at its left; what is coming is above a "Now" mark and what happened is below it, dimmed | [phone](design/visual/phone.md), [components](design/visual/components.md) |
| 656 | The owner approved every suggested answer and every reading on the composed components as drawn, about 134 small points (sizes, spacings, wordings and small behaviours); each is written into components.md, in the section "The composed components", and into the client file it belongs to | [components](design/visual/components.md), [desktop](design/visual/desktop.md), [tablet](design/visual/tablet.md), [admin panel](design/visual/admin-panel.md), [phone](design/visual/phone.md) |
| 657 | The details of the card are approved as drawn: The character in a card is about 36 high (29 compact); inside a glass column a card has the ground of a control, inline in a chat it is at most 80% wide on a plain surface; the large card has a soft accent tint and a timer number of 34; the lifted card's outline is a little stronger than a hairline | [components](design/visual/components.md) |
| 658 | The details of the sheet are approved as drawn: A card sheet is at most 384 wide, a form sheet 448, 12 from the edges on a narrow screen; the lower sheet has a grab handle and an X, grows to 85% of the screen, sits about 112 above the bottom during a call and is solid where glass cannot blur | [components](design/visual/components.md) |
| 659 | The details of the leave sheet are approved as drawn: It names up to two changes and counts the rest, is at most 320 wide, and a touch outside, Esc or a swipe down mean Stay | [components](design/visual/components.md) |
| 660 | The details of the save bar are approved as drawn: It takes no room when hidden and makes room at the page's foot while shown; while home cannot be reached it adds "Save keeps them on this device"; Discard is dimmed while saving | [components](design/visual/components.md) |
| 661 | The details of the top bar are approved as drawn: The waiting count is a chip; a drilled-in page has one quiet action at the end, yielding to the count; the wait line sits under the pill on a narrow screen; the banner pushes the content down; the avatar and back link are 32 with the whole end of the bar as touch area | [components](design/visual/components.md) |
| 662 | The details of the tab bar are approved as drawn: Thick glass, 8 from the sides and 12 from the bottom, 62 high, bright above the dim layer while edited; each button shows its own mark and a count replaces a dot; names are one line cut with dots | [components](design/visual/components.md) |
| 663 | The details of the all-areas sheet are approved as drawn: Every area as a tile, three columns on a narrow screen; while the bar is edited it shows Done and no X and a touch outside does nothing; an area put in a slot gains its accent ground at once | [components](design/visual/components.md) |
| 664 | The details of the side bar are approved as drawn: Glass, 240 wide (216 compact) with a rail of 64 (56); search in the rail is an icon that opens the bar with the field in focus; the foot shows avatar, name and role in the admin panel; pinned areas are edited with numbered slots | [components](design/visual/components.md) |
| 665 | The details of the list column are approved as drawn: The group waiting for approval first, the chosen row keeps its word in the text colour, the column and page are plain, a locked item opens read-only with a lock, 272 wide (248 compact) | [components](design/visual/components.md) |
| 666 | The details of the page head are approved as drawn: On a narrow screen the sentence alone with no leading mark; the title is 34 roomy and 22 compact, the leading mark 44 | [components](design/visual/components.md) |
| 667 | The details of the settings group are approved as drawn: The sentence sits under the heading; the dot of a change follows the name, also on a folded group and a row that leads to a page with a change; "Follows the household" and "Later" are small chips; two columns only from 520 wide and only when asked; the ground of a control inside glass | [components](design/visual/components.md) |
| 668 | The details of the danger section are approved as drawn: Quiet rows that grow in place; the typed word need not match in capitals, the error shows only once a whole wrong word is typed, the danger button is filled when it works and grey before, and only one section is open at a time | [components](design/visual/components.md) |
| 669 | The details of the notification card are approved as drawn: A header line and one line of text with no buttons; three cards show with the rest as a deck that opens as a list; a chip "Needs an answer" or "Expired"; 340 wide and 72 high; the snoozed line names the kind and the time | [components](design/visual/components.md) |
| 670 | The details of the notification list are approved as drawn: A head with a bell, a chip and a sentence; Settled open with day labels (Today, Yesterday, then the date); at most 640 wide, plain cards on a wide screen and glass on a narrow one; a menu on each row; a refused change is a large card showing "Yours" and "Stands"; a chip "New" in the Overview; empty wording | [components](design/visual/components.md) |
| 671 | The details of the quiet states are approved as drawn: The banner says "Home cannot be reached. Showing the copy from 14:02." with Try again; the banner replaces the wait line, the household tablet shows no count of waiting changes, and an empty place says one short sentence | [components](design/visual/components.md) |
| 672 | The details of the call header are approved as drawn: The name, the state line with its dot and the chip of the person; a small glass ground only over a wallpaper; the dot is the accent except grey while closing and danger while muted; only Listening shows the time; on a tablet the name is in the title size | [components](design/visual/components.md) |
| 673 | The details of the call controls are approved as drawn: Mute, Chat and End with the Captions button at the top right; regular on a phone and the voice page, large on a tablet, small in the fold; only Chat works while home cannot be reached; a captions line at most 320 wide; the household tablet has the captions button | [components](design/visual/components.md) |
| 674 | The details of the folded call are approved as drawn: It is 62 high with the whole figure 44 high and small Mute and End buttons, and takes the place of the top bar | [components](design/visual/components.md) |
| 675 | The details of the conversation are approved as drawn: The person's messages at the right in the accent, the assistant's at the left on a plain ground, with day words; a quiet "Listening...", "Not sent" with Try again, a large card full width, an empty line, a fade at the top and the advanced line "Screen composed. Tools: ..."; one danger line when home cannot be reached | [components](design/visual/components.md) |
| 676 | The details of the chat bar are approved as drawn: A glass pill above the tab bar with a round send button; off with "Cannot reach home right now" while home is out of reach; a small microphone button at its start; its ends become large round corners when it grows past one line | [components](design/visual/components.md) |
| 677 | The details of the stage column are approved as drawn: A glass column of 30 percent of the stage, at least 320 and at most 400, with no heading; the cards take at most 45 percent of its height | [components](design/visual/components.md) |
| 678 | The details of the idle shelf are approved as drawn: A slim glass shelf with the dots at its left and up to three glance bars at its right, with a title of 17 and a second line of 13; a ringing timer's bar has a Stop button; an urgent bar takes the accent; no dots with one assistant; it fades at night. What fills the last place stays open | [components](design/visual/components.md), [tablet](design/visual/tablet.md) |
| 679 | The details of the set-up pane are approved as drawn: One thick-glass pane for every device, 384 wide (320 compact), with the welcome counted as the first of five dots and Continue off until all six code boxes are filled | [components](design/visual/components.md) |
| 680 | The details of the accent picker are approved as drawn: Seven named accents with a tick, pairs with Shuffle, "Make your own" ("Change your own" once set), "Follow the household" as a radio choice, the preview beside it from 620 wide, and a warning the person may keep when text may be hard to read | [components](design/visual/components.md) |
| 681 | The details of the colour wheel are approved as drawn: One ring with two handles and a switch "One colour only", 176 across (136 compact) on every screen, moved 5 degrees by the arrow keys (20 with Shift) | [components](design/visual/components.md) |
| 682 | The details of the device preview are approved as drawn: One size everywhere: the phone 72 by 128 and the other three 128 by 92 | [components](design/visual/components.md) |
| 683 | The details of the request timeline are approved as drawn: A request is a list item with a strip of its steps, a sparkle after its name when it composed a screen, the word Failed in the danger colour when it failed, and no table for logs for now | [components](design/visual/components.md), [admin panel](design/visual/admin-panel.md) |
| 684 | The details of the audit log are approved as drawn: One entry per change with Undo; an undone change stays dimmed with the word Undone and a new entry "Alex undid: ..."; an undo cannot itself be undone | [components](design/visual/components.md), [admin panel](design/visual/admin-panel.md) |
| 685 | The details of the image gallery are approved as drawn: A grid with an add tile; a remove button on a picture when pointed at, a held-picture menu on touch (Move first, Remove) and an Undo line; an upload is a tile that says "Adding"; an empty gallery shows the add tile and one sentence | [components](design/visual/components.md) |
| 686 | The details of the character card are approved as drawn: The whole figure, name, wake phrase and chip, with a line "Talking now on ..." and a green dot while the assistant talks; 280 wide (248 compact) and sticky beside the settings; lying across above the settings on a narrow page | [components](design/visual/components.md) |
| 687 | The details of the launcher head are approved as drawn: The chips under the search line; the compact chat bar takes the line's place when talking is chosen; the keyboard stays in the line with Tab, arrows and Esc moving as set; the banner reads "Home cannot be reached. Copy from 14:02."; what the All chip opens stays open | [components](design/visual/components.md), [desktop](design/visual/desktop.md) |
| 688 | The details of the launcher results are approved as drawn: A word that matches nothing leaves one highlighted row, Ask Juno, with Enter on it; a search inside an area does not fall back to the assistant | [components](design/visual/components.md), [desktop](design/visual/desktop.md) |
| 689 | The details of the launcher foot are approved as drawn: Hints in the settings (Enter Open, Esc Back, Esc Clear) and in talking (Enter Send, Esc Back); a warning chip with the count of waiting changes after the person's name; hints drop from the end (Esc, then Ctrl K) when the window is narrow | [components](design/visual/components.md), [desktop](design/visual/desktop.md) |
| 690 | The details of the action panel are approved as drawn: A search line only above eight actions and not by touch; an action that cannot work is dimmed with its reason; the timer's keys are Ctrl and Space, Ctrl and plus, Ctrl and Backspace; 320 wide and 256 for the tray menu; a long name wraps by touch and is cut with a keyboard | [components](design/visual/components.md), [desktop](design/visual/desktop.md) |
| 691 | The details of the clipboard item are approved as drawn: Two lines on a phone and one in the launcher; a password manager's item is hidden with a lock and Show and Hide; pinned items stay in time order; the sheet holds six actions in a set order; Send to a device is dimmed while home cannot be reached | [components](design/visual/components.md), [phone](design/visual/phone.md) |
| 692 | The details of the person picker are approved as drawn: One component in two forms, a row of photos and a menu; the row wraps three to a line and scrolls after three lines; a card takes its answer with a Done button and a guest comes last where allowed; the account switch is 320 wide everywhere | [components](design/visual/components.md) |
| 693 | The details of the timeline are approved as drawn: On an empty day the Now mark stays with a sentence; on a wide screen one column of at most 640; it opens at Now and runs newest first on each side, with the day label in the card column | [components](design/visual/components.md), [phone](design/visual/phone.md) |
| 694 | The catalog of described screens also holds base components as well as ready-made cards: text field, select, toggle, slider, segmented control, radio choices, button and label, drawn as the core components, so an assistant can ask a person for anything inside a card (a reading; which ones and what limits apply are open questions) | [A2UI](design/technical/a2ui.md), [components](design/visual/components.md), [visual](design/visual/README.md) |
| 695 | The five mockups drawn again from the approved composed components are agreed; what stays local to a mockup is the layout of whole screens and the frames | [mockups](design/visual/mockups/README.md) |
| 696 | What stands in front of a page's title is 44 when roomy; compact, the icon box is 32, the avatar 44 and the character 40, as the page draws. This sharpens 666 | [components](design/visual/components.md) |
| 697 | On a wide stage the chip of the recognised person is beside the assistant's name in the call header at the top left, and nowhere else; the chip under the figure is dropped, and the stage column does not name the person | [components](design/visual/components.md) |
| 698 | The owner confirmed the reading of 694: the catalog of described screens holds base components as well as ready-made cards, drawn as the core components; which ones and what limits apply stay open questions | [A2UI](design/technical/a2ui.md), [components](design/visual/components.md) |
| 699 | The owner confirmed that the cards of the catalog that are not drawn yet (note, email, feedback preview, media player) and the base components inside a card are designed in a thread of their own after this pull request, starting with several designs of each | [components](design/visual/components.md), [component library](design/visual/components/README.md) |

## From the cross-platform UI thread

29 and 30 November 2026.

| # | Decision | Written into |
|---|---|---|
| 700 | A household tablet is a reasonably modern one, at most about four years old; an older tablet is not a device the app is built for. This replaces the old, second-hand tablet in 228 and in the glass | [household tablet](design/technical/clients/household-tablet.md), [glass](design/visual/glass.md) |
| 701 | The UI of every client is one web UI in TypeScript over the Rust core, drawn with one shared component library: the desktop client, the phone and tablet app, the admin panel and the voice page. The UI is a presentation layer; data and logic stay in Rust. This replaces Slint on the desktop, the native screens (Jetpack Compose, SwiftUI) on phones and Leptos on the web, and so replaces 16. React Native is ruled out. Things are built once, which speeds up building and makes maintenance, accessibility and fixes one job in place of four | [clients](design/technical/clients/README.md) |
| 702 | Tauri 2 is the shell of the desktop client and of the phone and tablet app, as one project that builds for Linux and Android (macOS, Windows and iOS later, as already planned). The Rust core runs natively inside it. Electron is a possible fallback on the Linux desktop; it can still run the Rust core | [clients](design/technical/clients/README.md), [desktop](design/technical/clients/desktop.md), [mobile](design/technical/clients/mobile.md) |
| 703 | The first build task is the launcher, with the glass and the figure, in Tauri 2 on the owner's own Linux machine, to see the weaker forms of the glass and the figure before more is built on it | [desktop](design/technical/clients/desktop.md) |
| 704 | There is one message interface to the server, used by every client and by the admin panel; being an admin is a permission, not a separate interface. The server checks every message against what the person and the device may do, and a client only hides what is not allowed | [protocol](design/technical/server/protocol.md), [admin panel](design/technical/clients/web-admin.md) |
| 705 | What a screen shows is kept in the Rust core: the data, what is selected, what is loading, and where the person is in the app. Only what is purely of the moment stays in TypeScript: scroll position, hover, an open menu, an animation and text not yet sent. As much as possible lives in the core; TypeScript is purely the presentation layer | [clients](design/technical/clients/README.md), [phone and tablet app](design/technical/clients/mobile.md) |
| 706 | The admin panel has the Rust data layer in the browser, compiled to WebAssembly, so that every client and the admin panel share the same Rust data layer. In the apps it lives inside Tauri; in the admin panel it lives in the page and speaks the shared message interface to the server over a WebSocket. The browser build of the core is therefore part of the first release | [admin panel](design/technical/clients/web-admin.md), [clients](design/technical/clients/README.md), [repository](design/technical/repository.md) |
| 707 | Android 12 is the lowest version of Android the app supports; a newer lowest version is wanted if the tablets of the last four years allow it. This replaces the flat tint for Android 11 and earlier in 320. The flat tint stays as the form for a device that cannot blur and for the glass levels. The voice page no longer has to serve a tablet too old for the app | [phone and tablet app](design/technical/clients/mobile.md), [glass](design/visual/glass.md), [voice page](design/technical/clients/web-voice.md), [clients](design/technical/clients/README.md) |
| 708 | The component library and every UI are written in React. An official A2UI renderer exists for React and its ecosystem is the strongest, so less is written by us | [clients](design/technical/clients/README.md), [repository](design/technical/repository.md) |
| 709 | The core is written from the first commit so that it can also run in a browser. It does all the logic and does no input or output itself: storage, network, clock and sound are interfaces that each platform fills in. There is one message interface for every UI, and CI builds the core for the browser | [clients](design/technical/clients/README.md), [repository](design/technical/repository.md) |
| 710 | On Android the voice service is its own piece in Kotlin over the Rust core, apart from the screens that Tauri draws: listening with the screen off, kiosk mode, push without Google's service, sound routing and the light sensor. The core has an entry point that works without the screens. The link between TypeScript and the Rust core is built and tested once and used in every client | [phone and tablet app](design/technical/clients/mobile.md), [household tablet](design/technical/clients/household-tablet.md) |
| 711 | The weaker forms of the glass and the figure on Linux are accepted for now: the flat tint where the blur fails, and a simpler figure as a setting. It is looked at again after the first builds | [desktop](design/technical/clients/desktop.md), [glass](design/visual/glass.md) |
| 712 | A long list is part of the first build task, beside the launcher with the glass and the figure. The size of 100,000 items is an example and not a requirement; it may be lowered now that the UI is a web UI | [desktop](design/technical/clients/desktop.md) |
| 713 | We build against A2UI version 1.0 | [A2UI](design/technical/a2ui.md) |
| 714 | The accent is given by the Rust core, which also pushes a change of the accent to the UI. Every colour made from the accent is worked out in the UI with CSS, since that is presentation. This replaces 554 | [design tokens](design/technical/design-tokens.md), [visual tokens](design/visual/tokens.md) |
| 715 | The server uses SQLite, built into the server program (`rusqlite`, bundled), as one database file in write-ahead mode. Search uses SQLite's full-text index (FTS5), with a trigram index for clipboard text; semantic search is left until after the first release. Following several logs is one events table keyed by log and sequence, and one position per device per log. This replaces the earlier lean to PostgreSQL | [data and sync](design/technical/server/data-and-sync.md), [clipboard](design/technical/server/clipboard.md) |
| 716 | The server never updates itself unasked: an admin is notified and accepts. An admin can ignore one version. Versions sit side by side with a "current" and a "previous" link; an accepted update checks the signature, copies the database, switches the link and restarts through systemd. The new version reports ready only after its migrations; after three failed starts the previous version and the database copy are put back. The database copies made before updates are kept | [server](design/technical/server/README.md) |
| 717 | A vendor's command-line tool is downloaded as the vendor's own signed release into a tools folder in the server's data, and signed in to from the admin panel, which passes the code and leaves the credential file to the tool. One shared subscription of an admin may serve the household, with the admin panel saying that the vendor's terms could close the account. API keys are the other way | [AI providers](design/technical/server/ai-providers.md) |
| 718 | For the first release the API keys and sign-ins are kept unencrypted in a plain file that only the server's user can read, and the server relies on disk encryption. Encrypting secrets comes later, with the vault for sealed data and the password manager | [vault](design/technical/server/vault.md) |
| 719 | Signing in with Google or Microsoft for email, after the first release: each household registers its own app with each company, with guided steps. A project-wide app is not planned for now | [email](design/technical/server/email.md) |
| 720 | A notification opens the person's own mail application: the exact message in Thunderbird on Linux and for Gmail on the web, the inbox elsewhere. Assumed until tested on devices | [email](design/technical/server/email.md) |
| 721 | For now there is no wake word model: a small, fast speech-to-text model runs on the audio and the wake word is looked for in its text. The wake word part is modular so a detector can replace it later | [wake word](design/technical/voice/wake-word.md), [speech to text](design/technical/voice/speech-to-text.md) |
| 722 | Default speech to text is Moonshine; default voice is the Piper voice "ljspeech"; both run through sherpa-onnx. Set-up suggests Parakeet-TDT 0.6B v3, Kokoro-82M and Kyutai Pocket TTS, then the cloud options. The Piper voice "lessac" is not used | [speech to text](design/technical/voice/speech-to-text.md), [text to speech](design/technical/voice/text-to-speech.md), [licensing](design/technical/licensing-and-hardware.md) |
| 723 | The shared Rust core cancels the device's own voice with `sonora`, fed the exact audio the device plays. Android's own echo cancellation is an option per device. While the device speaks, "stop" needs a stricter match and text that matches the reply is ignored | [voice](design/technical/voice/README.md) |
| 724 | A desktop that always listens still needs the wake word, accepts only its owner's voice, and pauses while another application records from the microphone. Push-to-talk with the global shortcut is the default way to start on a desktop. This narrows 311: its "none at first" holds for the key of the launcher's own "Talk" row | [summoning](design/technical/voice/summoning.md) |
| 725 | Every reply tag cuts the reply into a new clause, and the device fires the tag when the first audio of that clause starts to play | [reply tags](design/technical/voice/reply-tags.md) |
| 726 | The character is driven by a mixture of the model's tags, events and a behaviour model of its own that runs on the device: it walks about, looks around, may sleep after a long time and wakes again, and turns to look at someone who starts to talk | [character](design/technical/voice/character.md), [assistant visuals](design/visual/assistant-visuals.md) |
| 727 | Linux desktops: on X11 the client does everything itself; on Wayland each thing uses the portal, protocol or layer-shell that the desktop offers. On GNOME with Wayland we ship our own GNOME Shell extension for clipboard watching, window control and placement, until then GNOME shows the system's notifications | [desktop](design/technical/clients/desktop.md) |
| 728 | The blur of the desktop behind the launcher on Linux is asked for by a small crate of our own, following the Tauri app Waypoint, through `ext-background-effect-v1`, KDE's protocol and the KDE X11 property. On Pop!_OS 22.04 the launcher shows our own backdrop | [desktop](design/technical/clients/desktop.md), [glass](design/visual/glass.md) |
| 729 | On macOS and Windows, after the first release, the blur is Tauri's built-in window effects: a blurred material on macOS and Acrylic on Windows 11 | [desktop](design/technical/clients/desktop.md) |
| 730 | The first build task draws the glass two ways on the owner's machine, CSS `backdrop-filter` and one canvas that draws the blur on the graphics card, with a test page for CSS glass over the figure's canvas; the owner chooses after seeing them. This extends 703 | [desktop](design/technical/clients/desktop.md), [glass](design/visual/glass.md), [clients](design/technical/clients/README.md) |
| 731 | An iPad cannot read its light sensor; it may use the camera as a light meter, calibrated by photos through the day, and the time. This needs the camera permission. By the hours stays a setting. Android tablets read the light sensor without a permission | [household tablet](design/technical/clients/household-tablet.md) |
| 732 | Copied HTML is shown in a sandboxed frame, with the Rust core stripping scripts and dangerous parts first as a second layer. In Tauri the frame is served from its own address with its own content policy | [clipboard](design/technical/server/clipboard.md) |
| 733 | Android 13 is the lowest version of Android the app supports. This replaces 707. Amazon Fire tablets are not supported | [phone and tablet app](design/technical/clients/mobile.md), [household tablet](design/technical/clients/household-tablet.md), [clients](design/technical/clients/README.md) |
| 734 | The server announces itself on the home network through mDNS (`mdns-sd`; the system's own API on Android and iOS). On Android 17 the app asks once for access to the local network. The fallback is the QR code or the typed address | [pairing](design/technical/server/pairing.md) |
| 735 | On Android the app's own background service holds one connection to the server and the server queues what the phone missed. There is no Google push and no relay in the first release | [phone and tablet app](design/technical/clients/mobile.md), [notifications and routing](design/technical/server/notifications-and-routing.md) |
| 736 | For now the browser pages use the server's own certificate authority, which each browser device trusts once. A name per household with a public certificate can be added later. Native apps pin the server's key | [networking](design/technical/server/networking.md) |
| 737 | A2UI is drawn with the official React renderer `@a2ui/react`, pinned to an exact version and mapped onto our own components through a catalog | [A2UI](design/technical/a2ui.md) |
| 738 | The model writes screens in A2UI's compact text format, "Express", which the server compiles into A2UI JSON, checks against our catalog, and sends back to the model to fix when wrong. One path for every provider | [A2UI](design/technical/a2ui.md), [AI providers](design/technical/server/ai-providers.md) |
| 739 | Our own feature screens, such as lists and timers, are A2UI screens sent by the server and built from our catalog components; the app's frame, navigation, shortcuts and core screens are plain React. A very long list is its own catalog component | [A2UI](design/technical/a2ui.md) |
| 740 | Inter, JetBrains Mono and the Phosphor icons are bundled as they are, and every app has a "Licences" screen under About, generated at build time | [design tokens](design/technical/design-tokens.md), [licensing](design/technical/licensing-and-hardware.md) |
| 741 | Our own icons and sounds are under CC BY-SA 4.0. The name "Heem" and the logo are the owner's trademark, with a notice under GPLv3 section 7(e) and a short trademarks file; a fork must rename itself and replace the logo | [licensing](design/technical/licensing-and-hardware.md), [identity](design/visual/identity.md) |
| 742 | A referral link is marked as a referral link, next to the link. This replaces 196, the rule that a referral link is not marked | [licensing](design/technical/licensing-and-hardware.md) |
| 743 | The development machine can run an Android emulator and virtual machines inside it, since `/dev/kvm` exists and nested virtualisation is passed through. The Rust toolchain, `adb`, the emulator and QEMU are not installed yet | [repository](design/technical/repository.md) |
| 744 | The starting list of existing crates is adopted, to be adjusted while building, with the list of our own code where no crate fits | [repository](design/technical/repository.md) |
| 745 | The voice page runs the same Rust core as the admin panel, compiled for the browser, and reuses the components; permissions are part of the one interface | [voice page](design/technical/clients/web-voice.md) |
| 746 | The build order is: the first build task, the core and the bridge, the server with pairing, the component library and the admin panel, the desktop app, voice, the Android app, the features. It can change as we learn | [repository](design/technical/repository.md), [technical design](design/technical/README.md) |
| 747 | The web address is postponed, since nothing in the first release needs one. App identifiers are provisional until it is chosen | [repository](design/technical/repository.md), [visual identity](design/visual/identity.md) |
| 748 | The admin panel keeps no data in the browser. Its Rust layer holds the protocol, the message interface and the screen state, and every visit loads from the server. The browser keeps only preferences of the page itself, such as the accent colour and light or dark, and possibly the signed-in person's profile photo. No setting of the system is stored in the browser | [admin panel](design/technical/clients/web-admin.md), [clients](design/technical/clients/README.md), [data and sync](design/technical/server/data-and-sync.md), [repository](design/technical/repository.md) |
| 749 | The voice page stays after the first release, which keeps 430. The first release proves that the core builds and runs in a browser through the admin panel | [voice page](design/technical/clients/web-voice.md), [clients](design/technical/clients/README.md), [technical design](design/technical/README.md), [pairing](design/technical/server/pairing.md), [networking](design/technical/server/networking.md) |
| 750 | A reply tag with no audio after it still fires: at the end of a reply when the last clause has finished playing; in a silent typed chat when its place in the text is shown, and "keep listening" and "end" when the message is complete | [reply tags](design/technical/voice/reply-tags.md) |
| 751 | The Claude subscription route stays as decided in 717. The owner knows that Anthropic's terms do not allow another application to offer the sign-in of a Claude plan or to send requests through it; the admin panel states this risk and the one in 717 where the sign-in is made | [AI providers](design/technical/server/ai-providers.md) |
| 752 | Outlook.com is not supported in the first release, since Microsoft requires its own sign-in for it. "Sign in with Microsoft" is an idea for later, kept as a GitHub issue | [email](design/technical/server/email.md) |
| 753 | Reading: lists and timers work in full while the server cannot be reached, with a running timer kept on the device and list changes merged at the next sync. So the layouts of our own feature screens ship inside each client build, and the client keeps any newer layout the server sends | [A2UI](design/technical/a2ui.md) |
| 754 | On a desktop that always listens, the owner's voice is checked on the wake word only. A follow-up after a "keep listening" tag may come from anyone, as in 99 and 172; once the conversation ends, the wake word and the owner's voice are needed again. This narrows 724 | [summoning](design/technical/voice/summoning.md), [speaker identification](design/technical/voice/speaker-identification.md) |
| 755 | Reading: a desktop that always listens does so only while the computer is unlocked. A person may choose to keep their account unlocked, so that the passcode is not asked at each unlock; this is off by default | [summoning](design/technical/voice/summoning.md), [desktop](design/technical/clients/desktop.md), [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 756 | The database copies made before updates are kept and shown in a backup overview in the admin panel, with the date, the version and the size of each. An admin removes a copy there. A copy is removed by itself after 90 days; an admin can set another period or switch the removal off (the last part is a reading) | [server](design/technical/server/README.md), [admin panel](design/visual/admin-panel.md) |
| 757 | The native Kotlin parts on Android reach the Rust core through bindings generated by UniFFI, if it works in the build. The fallback of bindings written by hand over JNI is a reading | [repository](design/technical/repository.md) |
| 758 | No keys are set for push-to-talk on the desktop at first; a person chooses them in the settings of the desktop client. Push-to-talk stays the default way to start talking. This narrows 724 | [summoning](design/technical/voice/summoning.md), [desktop](design/technical/clients/desktop.md), [visual desktop](design/visual/desktop.md) |
| 759 | After the first release and once the web address is chosen, a household can get a name of its own with a public certificate for browsers, through a small DNS service run by the project. It is optional, and the server's own certificate authority stays the way without it | [networking](design/technical/server/networking.md) |
| 760 | The children's role, once added: a child may talk to the assistants, use the household's lists, timers and broadcasts, and has their own chats. A child has no email, no clipboard history and no settings beyond their own look, gives no approvals, and cannot add devices or people. An admin can loosen each of these per child | [identity and sharing](design/technical/server/identity-and-sharing.md) |
| 761 | Long-term memory, after the first release: an assistant keeps a fact when a person asks it to, or when it proposes one and the person agrees; a person sees, changes and removes their memories in the app; nothing is forgotten by itself; a long conversation is summarised for the model when it no longer fits, and the full text stays in the history | [assistants](design/technical/voice/assistants.md) |
| 762 | Notifications reach an iPhone through a small relay run by the project, which sends a wake-up without content through Apple's push; the iPhone fetches the notification from the home server itself | [phone and tablet app](design/technical/clients/mobile.md), [notifications and routing](design/technical/server/notifications-and-routing.md) |
| 763 | The licence gets an additional permission under section 7 of the GPLv3 that allows distribution through app stores, added before the first outside contribution so that all code carries it. The iOS build uses no dependency under the GPL that lacks such a permission | [phone and tablet app](design/technical/clients/mobile.md), [licensing](design/technical/licensing-and-hardware.md) |
| 764 | The Android app writes an item that arrives from another device to the phone's clipboard at once, also in the background, with a setting to offer it in a notification instead. From the phone to other devices needs an action by the person, since Android lets no app read the clipboard in the background | [clipboard](design/technical/server/clipboard.md) |
| 765 | The GNOME Shell extension supports every GNOME version the client runs on, before GNOME 45 as well as 45 and later, as two builds. The app installs and enables it and asks the person to log out once | [desktop](design/technical/clients/desktop.md) |
| 766 | The words are not shown while a person speaks; only the final text of a turn is shown. So one speech-to-text model is used, Moonshine by default, which transcribes a finished turn, with the pauses found by voice activity detection | [speech to text](design/technical/voice/speech-to-text.md) |
| 767 | The Express compiler is built on the community `a2ui-express` crate if it covers all we need, which is tried when the server is built; if it falls short, we fork it or write our own | [A2UI](design/technical/a2ui.md), [repository](design/technical/repository.md) |
| 768 | The wake word detector planned for after the first release is the keyword spotting of sherpa-onnx, with a model the project trains itself on data that allows commercial use. The detector needs no training per person or per room | [wake word](design/technical/voice/wake-word.md) |

## From the visual design thread, on the character

27 November 2026.

| # | Decision | Written into |
|---|---|---|
| 769 | The character is a cute chibi figure in three dimensions, with arms, legs and a face; a filter that makes it look two-dimensional stays possible | [assistant visuals](design/visual/assistant-visuals.md) |
| 770 | The character's look is chosen from rough pictures before a full model is built, and Blender is on hand for the model | [assistant visuals](design/visual/assistant-visuals.md) |

## From the thread on the character

29 November 2026.

| # | Decision | Written into |
|---|---|---|
| 771 | The AI model controls the character, through the reply tags | [character control](design/technical/voice/character-control.md), [reply tags](design/technical/voice/reply-tags.md) |
| 772 | Not every character has the same tags: a figure declares which tags it has and what each does, and the AI model is told this so that it can choose well which tag to use, where and when | [character control](design/technical/voice/character-control.md), [reply tags](design/technical/voice/reply-tags.md), [assistant visuals](design/visual/assistant-visuals.md) |
| 773 | A person can import a character into the system; this may come after the first release | [assistant visuals](design/visual/assistant-visuals.md), [character control](design/technical/voice/character-control.md) |
| 774 | The character is designed in a fixed order: the art style, then the kind of character, then one character worked out in full for as many tags and movements as possible; more characters come later | [assistant visuals](design/visual/assistant-visuals.md) |

## Answered by an agent, to confirm

29 November 2026. The owner asked an agent to answer the open questions
the character work raised, and to mark the answers for review. These are
not the owner's decisions. Each is under "To confirm" in
[the open questions](open-questions.md); a later "Confirmed:" line, or a
correction, records the owner's view.

| # | Decision | Written into |
|---|---|---|
| 775 | To confirm: the model chooses what the character means to do, through movement tags a figure can declare, and the system chooses where on the screen | [character control](design/technical/voice/character-control.md) |
| 776 | To confirm: the project's own figures are published under CC BY-SA 4.0, with their Blender files in the repository | [character control](design/technical/voice/character-control.md) |
| 777 | To confirm: a character tag does not change the voice in the first release; it may later, where the voice can | [character control](design/technical/voice/character-control.md) |
| 778 | To confirm: in the first release a tag's time is estimated from its place in the text, for every voice; timings from the voice come later | [reply tags](design/technical/voice/reply-tags.md), [character control](design/technical/voice/character-control.md) |
| 779 | To confirm: local voices give no timings in the first release; Piper's alignments through its own library are tried first later | [text to speech](design/technical/voice/text-to-speech.md), [character control](design/technical/voice/character-control.md) |
| 780 | To confirm: the voice page draws the character with the shared renderer in WebAssembly, on WebGPU or WebGL2, with three-vrm as the fallback | [voice page](design/technical/clients/web-voice.md), [character control](design/technical/voice/character-control.md) |
| 781 | To confirm: a small head is a portrait apart from the room, still in a list and live in the folded call | [assistant visuals](design/visual/assistant-visuals.md) |
| 782 | To confirm: with reduced motion the character fades to its new place instead of walking | [assistant visuals](design/visual/assistant-visuals.md), [character control](design/technical/voice/character-control.md) |
| 783 | Every assistant can have a design of its own; in the first release it is one of the three figures of decision 793 | [assistant visuals](design/visual/assistant-visuals.md) |
| 784 | To confirm: the project's own characters share one style | [assistant visuals](design/visual/assistant-visuals.md) |
| 785 | To confirm: the mouth moves when the character talks, by loudness at first | [assistant visuals](design/visual/assistant-visuals.md), [character control](design/technical/voice/character-control.md) |
| 786 | To confirm: the first release draws the figure in one look, the chosen art style; a switch between looks, such as a two-dimensional filter, comes after it | [assistant visuals](design/visual/assistant-visuals.md), [character control](design/technical/voice/character-control.md) |
| 787 | To confirm: the figure is built in the project, in Blender, by an agent through its Python interface and checked by the owner | [assistant visuals](design/visual/assistant-visuals.md) |
| 788 | In the first release a person gives an assistant a look by choosing one of the three figures and setting its options, as in decision 794 | [assistant visuals](design/visual/assistant-visuals.md) |
| 789 | To confirm: importing a character comes after the first release | [assistant visuals](design/visual/assistant-visuals.md), [character control](design/technical/voice/character-control.md) |
| 790 | To confirm: VRM 1.0 and VRM 0.x can be imported, 0.x converted on import; plain glTF cannot | [assistant visuals](design/visual/assistant-visuals.md), [character control](design/technical/voice/character-control.md) |
| 791 | To confirm: the figure is a VRM 1.0 model, made in Blender and drawn by our own renderer, with parts a person does not have as extra bones with their own animations | [assistant visuals](design/visual/assistant-visuals.md), [character control](design/technical/voice/character-control.md) |
| 792 | To confirm: while home cannot be reached the character looks as usual, does not listen, and reacts when opened | [phone](design/visual/phone.md) |
| 793 | The first release has three figures, each worked out in full: a bee, an axolotl and a butterfly with large, beautiful wings. The figure framework is developed on them. This replaces "one character" in decision 774 | [assistant visuals](design/visual/assistant-visuals.md), [character control](design/technical/voice/character-control.md) |
| 794 | Each of the three figures can be configured: the axolotl's colours, with the colour kinds of the Minecraft axolotl as the reference, and the butterfly's wing pattern, from real colourful butterflies. What can be set on the bee is open | [assistant visuals](design/visual/assistant-visuals.md), [character control](design/technical/voice/character-control.md) |

## From the owner's answers on the three figures

30 November 2026. The owner answered the open questions about the bee, the
axolotl and the butterfly: the figures are finished as built for the
first release; nothing more is built or changed now, and they can be
improved later.

| # | Decision | Written into |
|---|---|---|
| 795 | No art style is chosen. The first release draws the figures as they are built, in their painted colours with ordinary soft shading. An art style is an option of the renderer on the same model and clips, and can be added later; the 23 styles on the style board stay as candidates. This replaces the chosen art style in decisions 774, 784 and 786 | [assistant visuals](design/visual/assistant-visuals.md), [figure framework](design/technical/figure/README.md), [rendering](design/technical/figure/rendering.md), [character control](design/technical/voice/character-control.md) |
| 796 | The bee is set by kind, of which there are seven (own colours, honey bee, bumblebee, red-tailed bumblebee, carpenter bee, orchid bee, blue-banded bee), and by one accessory (none, flower, crown, scarf, pollen baskets), as built. No more are added now. This closes the open part of decision 794 | [assistant visuals](design/visual/assistant-visuals.md), [character control](design/technical/voice/character-control.md) |
| 797 | An assistant has no colour of its own to set. A person picks a figure and its kind, colour or pattern, and that is the whole configuration of its look | [assistant visuals](design/visual/assistant-visuals.md), [colour](design/visual/colour.md), [figure data](design/technical/figure/figure-data.md) |
| 798 | The face is the family's, as built: big glossy eyes, a small mouth and a painted blush. The face board was the exploration | [assistant visuals](design/visual/assistant-visuals.md) |
| 799 | The proportions are as built: a large head, a small body, and short plump limbs with mitten hands. The proportion board was the exploration | [assistant visuals](design/visual/assistant-visuals.md) |
| 800 | A figure sleeps standing with its head bowed, as built | [animation](design/technical/figure/animation.md) |
| 801 | The butterfly's wings stay about 2.4 head widths across, as built | [assistant visuals](design/visual/assistant-visuals.md) |
| 802 | The figures' arms stay short, as built. Pointing uses a turn or lean of the body, the arm and a pointing hand | [animation](design/technical/figure/animation.md), [assistant visuals](design/visual/assistant-visuals.md) |
| 803 | Each colour, kind or pattern is one small painted texture, as built: no colour mask and no shader of our own | [figure data](design/technical/figure/figure-data.md), [character control](design/technical/voice/character-control.md) |
| 804 | The `smile` tag shows the open-eyed `smile`; `happy` is a laugh with closed eyes, used by the laugh tag. The figures keep their own expressions: `smile`, `yawn`, the bee's body shapes and the pointing hand | [figure data](design/technical/figure/figure-data.md), [reply tags](design/technical/voice/reply-tags.md) |
| 805 | The bee's wings beat five times a second with no blur, as built; a blur may come later | [animation](design/technical/figure/animation.md) |
| 806 | The blush is painted into the body texture, as built | [figure data](design/technical/figure/figure-data.md) |
| 807 | There is one character per screen, always. No character is drawn inside an A2UI screen. The small live view is the head view: framed on the face, face animated and mouth moving, used only where the full figure is not on the same screen | [figure framework](design/technical/figure/README.md), [A2UI](design/technical/a2ui.md), [assistant visuals](design/visual/assistant-visuals.md) |

## Readings of the owner's answers on the three figures, to confirm

30 November 2026. The owner said that the figures stay as they are now
and can always be improved later. These are readings of that answer. Each
is under "To confirm" in [the open questions](open-questions.md) and
stands until the owner corrects it.

| # | Decision | Written into |
|---|---|---|
| 808 | To confirm: "Assistant colour is gone" means that the bee's "own colours" kind keeps the fixed colours it is built with | [assistant visuals](design/visual/assistant-visuals.md) |
| 809 | To confirm: springs own the feelers, gills and tails; clips and drivers move only the first bone of each chain, as built | [standards](design/technical/figure/standards.md) |
| 810 | To confirm: the budget is one skinned mesh, and one more for see-through parts such as wings, as built | [rendering](design/technical/figure/rendering.md) |
| 811 | To confirm: as built, all three figures walk on their legs; hovering, for the bee, and flying, for the butterfly, are tags of their own; flying from place to place is left for later | [animation](design/technical/figure/animation.md) |
| 812 | To confirm: with reduced motion, gestures, wing beats and swinging parts move slower and smaller, walking is a fade, and there is no idle wandering | [figure framework](design/technical/figure/README.md) |
| 813 | To confirm: no artist is asked for before the first release; the figures can be improved later, by an artist or not | [assistant visuals](design/visual/assistant-visuals.md) |
| 814 | To confirm: the A2UI catalog has no Character component, and a card's row shows an icon or, where the full figure is not on the screen, the head view | [A2UI](design/technical/a2ui.md), [components](design/visual/components.md) |

## From merging the visual components and the figures

30 November 2026. Where the visual components and the figure work
disagreed, the owner settled three points through the question input.

| # | Decision | Written into |
|---|---|---|
| 815 | A character has no colours to set: a person picks a figure and its kind, colour or pattern, and nothing else. The accent picker and the colour wheel set accents only, a person's own among them. This replaces the character's colours of decisions 276, 343 and 388, and the colour wheel's switch for a character in 645 | [character](design/technical/voice/character.md), [assistants](design/technical/voice/assistants.md), [assistant visuals](design/visual/assistant-visuals.md), [colour](design/visual/colour.md), [components](design/visual/components.md), [visual](design/visual/README.md) |
| 816 | A small view of the character may be framed on its face, with the face animated and talking, where the full figure is not on the screen. This replaces decision 500 | [assistant visuals](design/visual/assistant-visuals.md), [character](design/technical/voice/character.md), [figure framework](design/technical/figure/README.md) |
| 817 | There is never more than one character on a screen. While the character is on the screen nothing else shows it: no card, row or notification draws a second one, and the character on the screen reacts instead, also to a notification. Only when it is not visible, such as when a chat covers it, a small view framed on its face is shown, animated. The A2UI catalog has no Character component, and a card shows an icon. This replaces the character in a card or a row of decisions 506 and 657, and the head view in a card's row of 814 | [A2UI](design/technical/a2ui.md), [components](design/visual/components.md), [character](design/technical/voice/character.md), [assistant visuals](design/visual/assistant-visuals.md), [figure framework](design/technical/figure/README.md) |
| 818 | To confirm: the approved folded call and list rows that draw the whole figure small stay as drawn until the components thread takes up the face view (a reading) | [assistant visuals](design/visual/assistant-visuals.md), [components](design/visual/components.md) |
| 819 | To confirm: a card never draws the character, also where the character is not visible; the face view is drawn by the client outside any card, and the approved cards drawn with the character are redrawn with an icon in the components thread (a reading) | [A2UI](design/technical/a2ui.md), [components](design/visual/components.md) |

## Confirmed by the owner

30 November 2026. The owner approved every item under "To confirm" in the
open questions, through the question input, without changes.

| # | Decision | Written into |
|---|---|---|
| 820 | Where a written size and the approved drawing differ, the drawing stands; this applies to the compact sizes of the page head | [components](design/visual/components.md) |
| 821 | The AI model controls what the character does within a reply, through tags; the states that follow from the system, such as listening and thinking, and the character's automatic life, such as blinking, are driven by the system | [character control](design/technical/voice/character-control.md) |
| 822 | A figure may have tags of its own beyond the nine of the first list, and may leave some of the nine out | [character control](design/technical/voice/character-control.md), [reply tags](design/technical/voice/reply-tags.md) |
| 823 | If another engine draws the figure, the pose still comes from the Rust core, which hands it the bones and the face's weights each frame; the scripts in `figures/` only make the models | [figure standards](design/technical/figure/standards.md) |
| 824 | When a card appears where the character stands, the character stands still and the card is placed so that it never covers its head, as decisions 357 and 358 say; the character walks only when something other than a card, such as a sheet or a change of layout, leaves it out of view. The figure framework's behaviour layer follows this | [character](design/technical/voice/character.md), [character control](design/technical/voice/character-control.md), [figure animation](design/technical/figure/animation.md), [figure framework](design/technical/figure/README.md) |
| 825 | The owner confirmed on 30 November 2026 the decisions recorded as "To confirm" in rows 775 to 782, 784 to 787, 789 to 792, 808 to 814, 818 and 819, so they stand as decided | [assistant visuals](design/visual/assistant-visuals.md), [character control](design/technical/voice/character-control.md), [reply tags](design/technical/voice/reply-tags.md), [text to speech](design/technical/voice/text-to-speech.md), [voice page](design/technical/clients/web-voice.md), [phone](design/visual/phone.md), [figure framework](design/technical/figure/README.md), [A2UI](design/technical/a2ui.md), [components](design/visual/components.md) |
| 826 | The butterfly is the default household assistant; the framework's build order still starts with the axolotl, which is a build order and not a default | [assistant visuals](design/visual/assistant-visuals.md), [assistants](design/technical/voice/assistants.md) |
| 827 | A touch on the character gives a small reaction, such as a smile or a wave; it does not start listening or a conversation | [figure framework](design/technical/figure/README.md), [figure animation](design/technical/figure/animation.md) |
| 828 | Old tablets are not a target: the oldest tablet supported is about four to five years old, so the "old tablet of about 2016 with OpenGL ES 3.0" is no longer the reference. The technical choices made for old tablets are not changed by this; whether they stay is a question under "To confirm" | [figure framework](design/technical/figure/README.md), [figure rendering](design/technical/figure/rendering.md), [figure standards](design/technical/figure/standards.md), [character control](design/technical/voice/character-control.md), [assistant visuals](design/visual/assistant-visuals.md), [voice page](design/technical/clients/web-voice.md) |
| 829 | The owner agreed to the design for character control: the figure's manifest, importing a figure, what the model is told, the timing of tags, the mouth, the layers, the format and the renderer. It is the design to build from; details can still change while building | [character control](design/technical/voice/character-control.md) |
| 830 | The owner agreed to the design for the figure framework: the two crates, what each client gives and gets, the fallbacks, accessibility, the tests and the build order; the figure data, the animation and the rendering, with the budget. It is the design to build from; details can still change while building | [figure framework](design/technical/figure/README.md), [figure data](design/technical/figure/figure-data.md), [figure animation](design/technical/figure/animation.md), [figure rendering](design/technical/figure/rendering.md) |
| 831 | The owner agreed to the design for the figure standards: poses and clips as VRM Animation with the parts as glTF animations inside the `.vrm`, the face of each state in its clip, and our own renderer on wgpu with Filament as the fallback. It is the design to build from; details can still change while building | [figure standards](design/technical/figure/standards.md) |
| 832 | Old tablets are not a concern for the first release. No reference tablet is named and nothing is measured on one beforehand; a problem on a tablet is fixed when it shows up. The design stays as written: the budget, 30 frames a second and graphics within what a browser can do. The question of how much power the figure uses on a tablet that is on all day is measured once the figure runs on a tablet | [figure framework](design/technical/figure/README.md), [figure rendering](design/technical/figure/rendering.md), [figure standards](design/technical/figure/standards.md) |
| 833 | When the microphone is muted the figure goes darker, as if the lights went off, and stands still. It does not change colour otherwise. The pressed Mute button shows the state too | [assistant visuals](design/visual/assistant-visuals.md), [character](design/technical/voice/character.md), [figure animation](design/technical/figure/animation.md), [figure rendering](design/technical/figure/rendering.md), [tablet](design/visual/tablet.md) |
| 834 | Accent colours are chosen in the interface's settings, not for the figure. Nothing in the interface takes a colour from the figure or the assistant; wherever the interface used an assistant's colour, it uses the person's accent. The approved pages and mockups that still draw a character's colours are redrawn in the components thread | [assistant visuals](design/visual/assistant-visuals.md), [colour](design/visual/colour.md), [visual identity](design/visual/identity.md), [character](design/technical/voice/character.md), [components](design/visual/components.md) |
| 835 | Cards and rows show an icon, and the folded call shows the animated face view instead of the small whole figure. This replaces decision 818. Redrawing the approved component pages and mockups is work for the components thread | [components](design/visual/components.md), [assistant visuals](design/visual/assistant-visuals.md), [figure framework](design/technical/figure/README.md) |
| 836 | The rule of one character on a screen is about live characters; the admin panel's list of assistants may show a still picture of each figure | [admin panel](design/visual/admin-panel.md) |

## From merging the figure work with the one web UI

1 December 2026. Where the figure work and the decision for one
TypeScript web UI over the Rust core disagreed, the owner settled two
points through the question input.

| # | Decision | Written into |
|---|---|---|
| 837 | three.js with `@pixiv/three-vrm` draws the figure on a canvas in the web UI, on every client. Our own Rust renderer on wgpu is dropped: the `figure-render` crate, drawing into Slint and Compose, Filament as the fallback, and the two renderer experiments. This replaces the renderer of decisions 780, 791 and 831 | [figure framework](design/technical/figure/README.md), [rendering](design/technical/figure/rendering.md), [standards](design/technical/figure/standards.md), [figure data](design/technical/figure/figure-data.md), [character control](design/technical/voice/character-control.md), [character](design/technical/voice/character.md), [assistant visuals](design/visual/assistant-visuals.md), [voice page](design/technical/clients/web-voice.md), [clients](design/technical/clients/README.md), [desktop](design/technical/clients/desktop.md), [repository](design/technical/repository.md), [licensing](design/technical/licensing-and-hardware.md) |
| 838 | The Rust core still decides the pose and the behaviour, so the character acts the same on every client. The framework is one crate, `figure`, with no graphics, and a small TypeScript module of the web UI owns the canvas, loads the `.vrm` with three-vrm and applies the pose it is given. What decision 823 said for another engine is now the normal case | [figure framework](design/technical/figure/README.md), [standards](design/technical/figure/standards.md), [animation](design/technical/figure/animation.md), [character control](design/technical/voice/character-control.md) |
| 839 | Tags and speech are timed without compromising the voice: the speech is never cut or broken for a tag, a tag does not start a new clause, and its moment is estimated from its place in the text; exact timings from the voice are used later, where a voice gives them. This replaces the cut of decision 725. Decision 750, on a tag with no audio after it, stays (a reading) | [reply tags](design/technical/voice/reply-tags.md), [character](design/technical/voice/character.md), [character control](design/technical/voice/character-control.md), [text to speech](design/technical/voice/text-to-speech.md) |
| 840 | The owner confirmed the reading of decision 839: the speech is never cut or broken for a tag, a tag does not start a new clause, and its moment is estimated from its place in the text, with exact timings from the voice later | [reply tags](design/technical/voice/reply-tags.md), [character](design/technical/voice/character.md), [character control](design/technical/voice/character-control.md), [text to speech](design/technical/voice/text-to-speech.md) |
| 841 | The `figure` crate is compiled to WebAssembly and runs in the page beside three.js, as the core already builds for the browser (decision 709). It hands over the bones and the face's weights each frame. three-vrm runs the spring bones and applies look-at. Springs still own the feelers, gills and tails, and clips move only the first bone of each chain | [figure framework](design/technical/figure/README.md), [animation](design/technical/figure/animation.md), [rendering](design/technical/figure/rendering.md), [standards](design/technical/figure/standards.md) |
| 842 | There is no simpler figure on Linux and no setting for one: the same figure is drawn on every machine. This replaces the "simpler figure as a setting" part of decision 711; the flat tint for the glass in 711 stays. A machine whose WebGL is too slow is met by the existing ladder: drawn more cheaply when over the budget, then the still picture | [figure rendering](design/technical/figure/rendering.md), [figure framework](design/technical/figure/README.md), [assistant visuals](design/visual/assistant-visuals.md), [desktop](design/technical/clients/desktop.md), [glass](design/visual/glass.md) |
| 843 | The power the figure uses is not measured or designed for now. The frame-rate policy stays as written, and a problem is fixed when it shows up | [figure rendering](design/technical/figure/rendering.md) |
| 844 | Glass over the figure blurs the figure's canvas, like anything else behind it. The test page of the first build task (decision 730) stays as the place where this is seen on each engine | [figure rendering](design/technical/figure/rendering.md), [desktop](design/technical/clients/desktop.md) |
| 845 | The owner's own machine gets its builds from GitHub: CI builds the programs and publishes them as a release candidate on GitHub's releases page, and the owner downloads them from there. This is how the first build task reaches the owner's Linux machine | [repository](design/technical/repository.md), [desktop](design/technical/clients/desktop.md) |
| 846 | The first build task no longer comes before everything else. It runs beside the set-up of the repository and the contracts, since only the glass layer and the launcher wait for its outcome | [repository](design/technical/repository.md) |
| 847 | Until the agent runtime is decided, the first working path uses one AI provider, OpenRouter or Ollama, called with `genai` behind the `AiProvider` interface. It is kept or replaced when the agent runtime is decided | [AI providers](design/technical/server/ai-providers.md) |
| 848 | The UI is built with Vite, React and TypeScript, tested with Vitest, and formatted and checked with Biome. Components are developed in isolation in Storybook, and the library is written so that other people can use it to build on top of the project. The tools for Rust are researched first | [repository](design/technical/repository.md) |
| 849 | Everything of the first release is published on GitHub's releases page, with no app store: the server as one program for x86-64 and ARM64 with a systemd unit and as a container image, the desktop app as an AppImage and a `.deb`, the Android app as a signed APK | [repository](design/technical/repository.md) |
| 850 | The owner starts and manages the implementation threads himself, and decides how many run at once and how tests are limited on the development machine. The plan's job is the order of the work and as much work at the same time as possible | [implementation plan](implementation-plan.md) |
| 851 | The layout of the repository: `crates/`, `packages/` and `apps/`, with `figures/` and later `xtask/` at the root. A folder keeps a short name and its package carries the `heem-` prefix. The Tauri project sits inside `apps/client`. The tokens and the bundled assets are packages. Chosen after research into nine similar repositories | [repository](design/technical/repository.md) |
| 852 | The tools for Rust: rustfmt, Clippy, cargo-nextest, a pinned Rust version, `just`, cargo-deny, cargo-shear, sccache and rust-cache, wasm-bindgen with wasm-opt, GitHub's ARM runners, Tauri's Android build and tauri-action. No task orchestrator | [repository](design/technical/repository.md) |
| 853 | pnpm is not used. Bun installs the packages and runs the scripts; plain npm is the fallback, and Yarn only if nothing else works. This replaces the pnpm workspace of the earlier design | [repository](design/technical/repository.md) |
| 854 | Most of the components are styled with Tailwind CSS, in place of importing the hand-written CSS of the component pages. Component animations use Motion (once Framer Motion) | [repository](design/technical/repository.md), [design tokens](design/technical/design-tokens.md) |
| 855 | CI publishes the Storybook as a web page with every release candidate. The component library goes to npm after the first release, when the owner has reviewed it | [repository](design/technical/repository.md) |
| 856 | The token generator writes the CSS custom properties and, from the same source, a Tailwind theme that points at them, so the components' Tailwind classes resolve to tokens. The approved component pages with their hand-written CSS stay in `docs/` as the picture each component is checked against, and are not shipped | [design tokens](design/technical/design-tokens.md), [repository](design/technical/repository.md) |
| 857 | Feedback reports become issues in the public repository `ianwijma/virtual-assistant-feedback`, apart from the code | [feedback](design/technical/server/feedback.md) |
| 858 | The feedback repository is a server setting whose default is the project's feedback repository. An admin can change it, but this is discouraged | [feedback](design/technical/server/feedback.md) |
| 859 | A thread does not merge its own pull request. It stops when the pull request is ready, and the owner reviews the output, answers its open questions and merges. Threads may merge on their own later | [kick-off](implementation-kickoff.md) |
| 860 | A pull request that changes what a person sees shows before and after side by side, as an image, or as a film only where that is really needed. This is also in the owner's global instructions | [kick-off](implementation-kickoff.md) |
| 861 | The implementation plan for the first release is agreed: seven stages, three milestones, and the work packages with their one-line goals | [implementation plan](implementation-plan.md) |
| 862 | Code may start. The owner starts every implementation thread himself, to pace how much usage the project takes; no agent starts one unasked | [repository](design/technical/repository.md), [kick-off](implementation-kickoff.md) |
| 863 | The default local speech model and voice are downloaded when the server is first set up, not bundled. This keeps the package small and lets the set-up suggest or download other models. A package with everything inside may come later; it is not part of the first release | [licensing and hardware](design/technical/licensing-and-hardware.md) |
| 864 | Every pull request is reviewed by Astra and fixed, in two or three rounds, before the owner reviews it; fewer when a round finds nothing major. This replaces "at most two rounds by a different model" | [repository](design/technical/repository.md), [kick-off](implementation-kickoff.md) |
| 865 | Each one-line goal names `$delegate`, covers one work package only, and is shown with a copy button in the Heem Build Plan | [kick-off](implementation-kickoff.md) |
| 866 | A release candidate is made by hand with a workflow that follows the release workflow of the earlier assistant: pick a patch, minor or major bump, with a dry run that is on by default. It is always marked `rc`, as in `v1.3.0-rc.0`, and is published as a pre-release on GitHub | [repository](design/technical/repository.md) |
| 867 | A TypeScript package is called `@heem/<folder>`, as the crates are called `heem-<folder>` | [repository](design/technical/repository.md) |
| 868 | Every thread adds the dependencies it needs at the root in its own pull request, in alphabetical order. Only a change to an existing version goes in a small pull request of its own | [repository](design/technical/repository.md), [kick-off](implementation-kickoff.md) |
| 869 | Our own code is under "GPLv3 or later" (`GPL-3.0-or-later`) | [licensing and hardware](design/technical/licensing-and-hardware.md) |
| 870 | The release candidate workflow has no approval step. Starting it is the approval | [repository](design/technical/repository.md) |
| 871 | The release workflow has a choice of release type from the start: a release candidate, which is the default, or a stable release. This adds to decision 866 | [repository](design/technical/repository.md) |
| 872 | The release workflow runs from `develop` only, and commits the new version to it | [repository](design/technical/repository.md) |
| 873 | For now all work and every release is made from `develop`, and `main` is left as it is. The owner expects to change this later | [repository](design/technical/repository.md) |
| 874 | `apps/web-voice` is created empty at the set-up, with the other apps. Its content comes after the first release | [repository](design/technical/repository.md) |
| 875 | The licence check allows MIT, Apache-2.0, BSD-3-Clause, ISC, MPL-2.0 and Unicode-3.0. Any other licence fails until it is added by hand, after checking that it fits GPLv3 and hardware that is sold | [repository](design/technical/repository.md) |
| 876 | While every release is made from `develop`, the release pull request into `main` at the end of the first release is not needed. It is decided again when the branches change | [repository](design/technical/repository.md) |
| 877 | Every thread of the plan updates the Heem Build Plan page as part of its work, so the page shows the state of the build | [kick-off](implementation-kickoff.md) |
| 878 | Every control message travels in one envelope: a JSON object with `type`, `id`, `re` and `body`. An unknown `type` or field is ignored. Each message names its own `type`, with no central list, and the message interface between a UI and the core uses the same envelope | [protocol](design/technical/server/protocol.md) |
| 879 | `session.hello` carries the protocol version as a major and a minor number, the app's own version, the device's credential and its capabilities, and the credential travels inside the hello. `session.welcome` carries the server's versions, the household's name, and the device and the person. `session.update_needed` says which side is behind, and `session.capabilities` reports a change of capabilities | [protocol](design/technical/server/protocol.md) |
| 880 | The capability record has one named yes-or-no field for each capability, and a field left out means no. A2UI holds the catalog version and Character holds live or still. Personal or household is set at pairing, not a capability | [protocol](design/technical/server/protocol.md) |
| 881 | Signing in a device uses `signin.email`, `signin.code_sent`, `signin.code`, `signin.invite` and `signin.register`, and ends in `signin.granted`, `signin.waiting` or `signin.refused` with a reason | [pairing](design/technical/server/pairing.md) |
| 882 | Sync uses `sync.follow`, `sync.events`, `sync.read_to`, `sync.push` and `sync.push_result`. Each pushed change carries a random id the device made (a UUID), so that a change sent twice is applied once, and the version of a thing is the sequence number of the event that last changed it | [data and sync](design/technical/server/data-and-sync.md) |
| 883 | `voice.typed` carries typed text and names the assistant. The server sends the conversation as `voice.text` lines that grow piece by piece, with `voice.state` and `voice.closed`. A conversation has no id of its own, and a device is not told that a tool is called | [protocol](design/technical/server/protocol.md) |
| 884 | The id of a person, a device, an assistant or a list is a string the server makes. A position in a log and a version are whole numbers. A time is the number of milliseconds since 1 January 1970, UTC | [protocol](design/technical/server/protocol.md) |
| 885 | A platform fills in storage, network, clock and sound as Rust traits that the core calls and awaits, written with `async-trait` and with one small error type | [repository](design/technical/repository.md) |
| 886 | The first interfaces between parts are the ones in `crates/core/src/ports`, one file for each: event log, permission check, tool, lists, AI provider, speech to text, text to speech, wake word and speaker match. A thread that needs a different shape changes it in a small pull request | [repository](design/technical/repository.md) |
| 887 | One frame of the figure's pose holds a rotation for each bone named as in VRM, the position of the hips, a weight from 0 to 1 for each expression, and where the eyes look. The type lives in the protocol crate | [figure framework](design/technical/figure/README.md) |
| 888 | A UI checks the core with `health.ping`, the message a device checks the server with, and the core answers `health.pong` itself. Until the core has logic of its own, a stand-in behind the bridge answers only this message | [the bridge](design/technical/clients/bridge.md) |
| 889 | The bridge carries one envelope as JSON text in each direction. In Rust the core sits behind one trait: it gets every message from the UI, and a handle with which it sends to the UI at any time. A message for the UI that is made before a page listens is kept, and handed over in order once it does. In TypeScript there is one `Bridge` with send, request, subscribe, on and close. An adapter only carries text | [the bridge](design/technical/clients/bridge.md) |
| 890 | In the mock bridge the page plays the device. When the page sends a message, the mock moves to the next device message of that type in the recorded reference conversation and delivers the server's messages around it, with `re` pointing at the page's own message. It can also deliver every server message at once. A dropped connection in the recording is passed over, since no message tells a UI about the connection yet | [the bridge](design/technical/clients/bridge.md) |
| 891 | The Tauri glue of the bridge is in `crates/bridge` behind a Cargo feature that is off by default, since CI has no WebKitGTK; the desktop shell switches it on. The demo that sends one message round is in `packages/bridge/demo`, with its small Tauri app outside the Cargo workspace, and is removed once the desktop shell and the admin panel exist. The licences of Tauri's own dependencies are checked when the desktop shell brings Tauri into the workspace | [the bridge](design/technical/clients/bridge.md) |
| 892 | When an app has more than one window, each window has its own bridge to the one core. An answer goes only to the window that asked, and a message the core sends on its own goes to every window. It is built with the first package that opens a second window | [the bridge](design/technical/clients/bridge.md) |
| 893 | Four light colours are darkened a little so that every checked pair reaches a contrast of 4.5 to 1 on what is really drawn, the background with its 3% of the accent and a plain panel with its tint: Blossom `#D6457F` to `#C43370`, Cherry `#D0343C` to `#CD313A`, Tide `#0B74B8` to `#0772B6`, and `success` `#1B7F45` to `#167C42`. The logo keeps the Tide it was drawn in until it is drawn properly. Decided on 2 December 2026 | [tokens](design/visual/tokens.md) |
| 894 | The Storybook is published with every release candidate in two forms: a live web page on GitHub Pages and an archive attached to the release. A dry run publishes neither. Decided on 2 December 2026 | [repository](design/technical/repository.md) |
| 895 | The logo is kept in one place, `packages/assets/logo`. The `assets/` folder at the root is removed and the README points at the package. Decided on 2 December 2026 | [design tokens](design/technical/design-tokens.md) |
| 896 | The first set of sounds is three plain tones: a notification, an alarm that also serves a timer and is repeated while it rings, and the tone when an assistant starts to listen. "Feedback" names no event of its own yet, so it has no sound. Decided on 2 December 2026 | [design tokens](design/technical/design-tokens.md) |
| 897 | For TypeScript packages these licences are allowed beside the usual ones: 0BSD, BSD-2-Clause and Blue Oak 1.0.0 in general; OFL-1.1 only for the two font packages; and CC BY 4.0 only for `caniuse-lite`, a build tool's data that is not shipped. Decided on 2 December 2026 | [licensing and hardware](design/technical/licensing-and-hardware.md) |
| 898 | The token source in `packages/tokens/src` holds the token values. The visual tokens document describes them, and the example `tokens.css` is kept in step by hand. Where the document words a value differently from what is drawn, the source follows what is drawn. The font families are named as the bundled fonts name themselves, "Inter Variable" and "JetBrains Mono Variable". Decided on 2 December 2026 | [design tokens](design/technical/design-tokens.md) |
| 899 | The type sizes are relative to the device's base text size, written in `rem`. At the usual base of 16 pixels they are the sizes of the approved pages. Each client passes the device's setting to the page. Decided on 2 December 2026 | [design tokens](design/technical/design-tokens.md) |
| 900 | The Rust crate of the glass trial, `apps/glass-trial/src-tauri`, stands outside the Cargo workspace while the trial exists, with its own `Cargo.lock` and a throwaway identifier, `dev.heem.glass-trial`. Its licences were checked by hand. The desktop shell brings Tauri into the workspace. Decided on 2 December 2026 | [repository](design/technical/repository.md) |
| 901 | A built copy of the axolotl is kept in git in `apps/glass-trial/public/figure` while the glass trial exists, because CI has no Blender. How built figures are packaged is for the figure package to decide. Decided on 2 December 2026 | [repository](design/technical/repository.md) |
| 902 | On Linux the glass is drawn by one canvas, which draws our backdrop, the figure and the blurred area under each glass panel on the graphics card. CSS `backdrop-filter` is not used for it there. Glass over page content gets a thicker tint and no blur. The owner chose it after running the glass trial (v0.0.1-rc.3) on his own machine, where the canvas glass looked better on our own elements. Decided on 2 December 2026 | [glass](design/visual/glass.md), [desktop](design/technical/clients/desktop.md) |
| 903 | The Express compiler is the community `a2ui-express` crate, used as it is and pinned to the exact version 0.3.0. It is not forked and we do not write our own. A fork stays possible later. Our own code around it adds a type check and holds a screen back until it checks out. The crate reports one mistake at a time, with no line number on a checking mistake. The licence Zlib is allowed for the crate's dependency `foldhash` only. The owner chose it from a trial of the crate. This settles decision 767. Decided on 2 December 2026 | [A2UI](design/technical/a2ui.md), [repository](design/technical/repository.md) |
| 904 | The lists area is one quiet row per entry, with the icon of its kind, the title, what is left or the first words of a note, and at its end who it is shared with or a lock. The entries are in the sections "Household" and "Private", with a quiet "New list" row at the foot. The owner chose "A. Rows" from four designs. Decided on 2 December 2026 | [lists and timers screens](design/visual/lists-and-timers.md) |
| 905 | The timers area is one stream with the section labels Timers, Alarms and Reminders. Every item is a card row: a timer with its small button, an alarm with a toggle, a reminder with its time. One accent "New" button offers the three kinds. The owner chose "A. Sections" from four designs. Decided on 2 December 2026 | [lists and timers screens](design/visual/lists-and-timers.md) |
| 906 | The owner approved the eight phone screens of the lists area from previews: the area, an open list, an open note, the New list sheet, adding an item, the menu of a held row, the empty area and home out of reach. The action that puts a list on the tab bar is worded "Pin list". Decided on 2 December 2026 | [lists and timers screens](design/visual/lists-and-timers.md) |
| 907 | A checklist and a note are one kind of entry. In a checklist every line is an item that can be ticked. An entry can be switched between the two at any time, in the New list sheet and in the open entry, and the ticks are kept. Decided on 2 December 2026 | [lists](design/technical/server/lists.md), [lists and timers screens](design/visual/lists-and-timers.md) |
| 908 | The owner approved the eight phone screens of the timers area from previews: the area, a ringing timer, a timer as a sheet, the New menu, the sheets for a new timer, alarm and reminder, the empty area and home out of reach. Decided on 2 December 2026 | [lists and timers screens](design/visual/lists-and-timers.md) |
| 909 | An open entry is switched between checklist and note in the menu at the end of its top bar, which holds Rename, Turn into a note, Pin list and Make private. The owner chose "B. In the top bar's menu" from three designs. Decided on 2 December 2026 | [lists and timers screens](design/visual/lists-and-timers.md) |
| 910 | The owner approved the wide screens of the lists and timers areas from previews: both areas at tablet width, both in the desktop launcher, an open list in the launcher and a new timer in the launcher. Decided on 2 December 2026 | [lists and timers screens](design/visual/lists-and-timers.md) |
| 911 | A touch on the text of a list item turns it into a field in place, the round tick alone ticks it, and holding an item opens its menu with Edit and Delete. In the desktop launcher Enter ticks the highlighted item, as Ctrl D does, and Ctrl E edits its text. Decided on 2 December 2026 | [lists and timers screens](design/visual/lists-and-timers.md) |
| 912 | Talking to an assistant is the stage from 600 wide. The call, with its folded form, is only for a screen below 600. Decided on 2 December 2026 | [talking screens](design/visual/talking-screens.md) |
| 913 | Reading: on a personal screen of medium or wide width the side bar is not shown during a call or on the stage. A button at the top left of the stage shows the side bar, which slides in from the side over the stage, and hides it again. Decided on 2 December 2026 | [talking screens](design/visual/talking-screens.md) |
| 914 | The assistant screen at a medium and a wide width is the figure alone, as on the phone: the figure large in the room beside the side bar, its name and state, and the one line on how to start. Reading: a Chat button on this screen shows and hides the glass column with the conversation and the field to type, as Chat does on the stage. The column is hidden at first. Decided on 2 December 2026 | [talking screens](design/visual/talking-screens.md) |
| 915 | The chat at a medium and a wide width has a list of conversations: the side bar, then a column that lists earlier conversations by day, then the thread. At a medium width the side bar becomes the rail of icons, as the three-level rule says. Decided on 2 December 2026 | [talking screens](design/visual/talking-screens.md) |
| 916 | With several assistants, the name in the top bar opens a menu of the assistants, on the assistant screen and on the chat. Decided on 2 December 2026 | [talking screens](design/visual/talking-screens.md) |
| 917 | A touch on the person's chip during a call only reports the wrong match. The menu has one item, "This is not" and the person's name. The assistant then carries on by its rules for a voice it does not recognise. There is no list of other people and no "Carry on as a guest" item. Decided on 2 December 2026 | [talking screens](design/visual/talking-screens.md), [components](design/visual/components.md) |
| 918 | Reading: on a narrow screen the tab bar stays during a call, and the round buttons Mute, Chat and End sit above it. The agreed phone mockup, which draws the call without the bar, is redrawn on the screens pages. Decided on 2 December 2026 | [talking screens](design/visual/talking-screens.md) |
| 919 | On a very wide screen the stage fills the window. The column stays 400 wide against the far edge. The figure grows with the height of the window and stands in the middle of the room beside the column. Decided on 2 December 2026 | [talking screens](design/visual/talking-screens.md) |
| 920 | On a narrow screen the tab bar also stays under the folded call: it is at the foot with Chat selected, and the field to type sits above it, the same as the unfolded call and the chat. Decided on 2 December 2026 | [talking screens](design/visual/talking-screens.md) |
| 921 | On a narrow screen the chat opens on the latest conversation, and a back link in the top bar leads to the list of conversations, as the levels do at one column. Decided on 2 December 2026 | [talking screens](design/visual/talking-screens.md) |
| 922 | The owner approved the four screens (the assistant, the call with its folded form, the stage and the chat) from previews, at every width, as drawn on the screens pages. This confirms the readings in 913, 914 and 918. Decided on 2 December 2026 | [talking screens](design/visual/talking-screens.md) |
| 923 | Before a call the state line of the assistant screen says "Ready", at every width. "Listening" is shown only once the assistant hears a request. Decided on 2 December 2026 | [talking screens](design/visual/talking-screens.md) |
| 924 | Reading: the menu at the foot of the side bar is the account switch. It changes which person's profile the device shows, and its heading "Switch person" stands. It never changes who the assistant takes the speaker to be: a wrong match of a voice can only be reported. On a personal device the signed-in person is taken to be the one talking, as the speaker identification design already says. Decided on 2 December 2026 | [components](design/visual/components.md) |
| 925 | Reading: a conversation is not deleted by default, and a person can always continue an old one. An option, off by default, archives a conversation not touched for a month, or for a time that can be set, and deletes it later. The assistant's short memory does not change. A new conversation starts with the "New conversation" button, or by itself when the person speaks or types after the earlier one is no longer remembered. Decided on 2 December 2026 | [assistants](design/technical/voice/assistants.md), [talking screens](design/visual/talking-screens.md) |
