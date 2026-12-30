# The work packages of the implementation plan

What each part of [the implementation plan](implementation-plan.md) is
expected to do: what it builds, which folders it owns, what it needs
first, and when it is done. A thread is started with the one-line goal
in [the kick-off](implementation-kickoff.md), which points at its entry
here.

Status: agreed by the owner on 1 December 2026, with the plan.

- **Owns** names the folders the package writes in. The paths follow
  [the layout](design/technical/repository.md#layout). Where two
  packages share a crate or an app, each owns a module folder in it.
- **Needs** is the one list of what must be in place first. The "Start
  when" of the kick-off names the same things.
- **Done when** is a check the thread can run on its own, at its own
  interface, with fakes or a test client where another part is not
  merged yet. The joined packages (M1, M2, M3) and the release check the
  parts together.
- **Backend first.** A package that builds a screen, a page or another
  front end starts only when the backend packages it needs are merged,
  and its "Done when" is checked against the real server or core, not
  the mock. Its `Needs` line names those backend packages. Fakes stay
  for work between backend packages.
- **Dispatch changes.** Several backend packages add lines or hooks to
  the connection (`apps/server/src/connection`) or a route to
  `apps/server/src/bootstrap/routes.rs`, both owned by S2:
  Notifications wired in the server, Device form at sign-in, Voice wired in the server, Admin
  backend, Admin logs backend, Call messages, Rooms list message, Layout messages, Figure
  files to devices (hook and route), Speaker messages, Device control,
  Media sources, Clipboard, New-email notifications, Wallpapers,
  Updates and backups, Claude Code and Codex, Report a bug from the
  apps, and Push-to-talk message. Each lands its lines
  in its own small pull request and rebases on whichever landed first.
  There is no fixed order, so the packages stay parallel.

## Stage 0: Your decisions

1 thread. Ends when: the questions are answered.

### Code may start

Needs the owner.

- Done on 1 December 2026.
- Confirm that planning is finished far enough to write code.

Needs: Nothing.

Done when: The reading stands or is corrected.

Design: [open-questions](open-questions.md).

### The plan

Needs the owner.

- Done on 1 December 2026.
- Agree to the stages, the three milestones and the rules for working at the same time.

Needs: Nothing.

Done when: The plan is approved or changed.

Design: [implementation-plan](implementation-plan.md).

## Stage 1: Set-up

5 packages in 1 thread. Ends when: an empty workspace builds and CI is green.

### Both workspaces

A building thread.

- A Cargo workspace and a Bun workspace.
- Every crate, package and app of the layout, created empty. Not `apps/glass-trial`: the first build task creates that one.
- Every dependency and version declared once at the root.

Owns: `Cargo.toml`, `package.json`, and the empty folders of every crate, package and app.

Needs: The plan, pull request 14.

Done when: `just check` passes on the empty workspace.

Design: [repository](design/technical/repository.md).

### Lint and formatting

A building thread.

- Biome for TypeScript; rustfmt and Clippy for Rust.
- The pinned Rust version.
- One command, `just check`, that runs every check.

Owns: `justfile`, `rust-toolchain.toml`, `rustfmt.toml`, `biome.json`.

Needs: The plan, pull request 14.

Done when: The one command passes.

Design: [repository](design/technical/repository.md).

### CI

A building thread.

- On every pull request: formatting, lint, tests, the type check, and the core built for the browser.
- A job that builds the programs and publishes a release candidate on GitHub.
- The server built for ARM64 as well as x86-64 in every release candidate, on GitHub's ARM runners.

Owns: `.github/workflows`.

Needs: The plan, pull request 14, Both workspaces.

Done when: A pull request shows green checks, and a release candidate with an x86-64 and an ARM64 server can be downloaded.

Design: [repository](design/technical/repository.md), [licensing-and-hardware](design/technical/licensing-and-hardware.md).

### Machine tools

A building thread.

- The tools are already installed on the development machine; the list is in the development machine file.
- A script in the repository that installs the same tools on a fresh machine.
- The Rust version pinned in the repository, and the wasm-bindgen CLI installed at the version the workspace pins.
- The example environment file with the names of the keys.

Owns: `scripts/`, `.env.example`.

Needs: The plan, pull request 14.

Done when: A fresh worktree builds without manual steps.

Design: [repository](design/technical/repository.md), [development-machine](development-machine.md).

### Rules for agents

A building thread.

- A section in `AGENTS.md` for implementation: how to run the checks, which folders a thread owns, how a contract changes, which tests a subagent runs.

Owns: The implementation section of `AGENTS.md`.

Needs: The plan, pull request 14.

Done when: A new thread can start from `AGENTS.md` and its package alone.

Design: [AGENTS](../AGENTS.md).

## Stage 2: Contracts

3 contract threads, two at once at first, and the first build task; 4 research and 4 design threads beside them. Ends when: shared types and interfaces are merged, each with a fake.

### C1 Protocol and core interfaces

A building thread.

- The message envelope, first, in a small pull request of its own, so that C2 can start.
- Hello and welcome, the capability record, the first messages.
- The interfaces a platform fills in: storage, network, clock, sound.
- The interfaces between parts: event log, permission check, tool, list, AI provider, speech to text, text to speech, wake word, speaker match, audio frame, figure pose.
- An in-memory fake for each.
- One runnable example, the reference conversation: pairing, reconnecting, a write from the outbox and its acknowledgement, a typed request, a tool result and a streamed reply. The Rust fakes and the TypeScript mock replay it.
- TypeScript types generated from Rust.

Owns: `crates/protocol`, `crates/core` (its root, `src/ports` and `src/fakes`), `packages/bridge/src/types`.

Needs: Set-up.

Done when: Another thread can build against every interface using only the fakes, and the reference conversation replays against the fakes.

Design: [protocol](design/technical/server/protocol.md), [repository](design/technical/repository.md), [core-in-the-browser](reference/core-in-the-browser.md).

### C2 The bridge

A building thread.

- The one message interface of the UI in Rust, built natively and for the browser.
- The TypeScript package with three adapters: Tauri, the browser worker, and a mock with fixture data.
- The mock replays the reference conversation of C1.

Owns: `crates/bridge`, `crates/bridge-wasm`, `packages/bridge` (except `src/types`).

Needs: Set-up, the envelope pull request of C1 Protocol and core interfaces.

Done when: One message goes from a React page to the core and back, in Tauri and in the browser, and the mock replays the reference conversation.

Design: [clients](design/technical/clients/README.md), [tauri](reference/tauri.md), [core-in-the-browser](reference/core-in-the-browser.md).

### C3 Tokens, assets and the UI base

A building thread.

- The token source and its generator.
- The contrast check in CI.
- The bundled fonts, icons and sounds.
- The Tailwind theme made from the tokens.
- The empty component library, with Motion for its animations.
- Storybook, in which every component is developed on its own.

Owns: `packages/tokens`, `packages/assets`, `packages/ui` (its root and Storybook set-up), `xtask`.

Needs: Set-up.

Done when: Storybook shows one component in light and dark, in both densities, from generated tokens.

Design: [design-tokens](design/technical/design-tokens.md), [tokens](design/visual/tokens.md), [components](design/visual/components/README.md).

### First build task

A building thread.

- Done on 2 December 2026: the owner ran the trial on his machine and chose one canvas.
- The launcher with the glass in two forms, the figure and a long list, in Tauri 2.
- A test page for glass over the figure.
- A trial app in its own folder, so it does not collide with the desktop shell.
- Built by CI and published as a release candidate; you download and run it.

Owns: `apps/glass-trial`, removed since (decision 2192).

Needs: The plan. Publishing its release candidate needs Set-up.

Done when: You have seen both forms of the glass on your machine and chosen one.

Design: [desktop](design/technical/clients/desktop.md), [glass](design/visual/glass.md), [figure](design/technical/figure/README.md).

### Research: agent runtime

Runs beside the building threads.

- Pull request 9: how a model calls tools, and which providers are in on day one.

Needs: Nothing. It continues in pull request 9.

Done when: Pull request 9 is merged.

Design: [ai-providers](design/technical/server/ai-providers.md).

### Research: speaker model

Runs beside the building threads.

- Which model matches a speaker, and its licence.
- The wake word is found in a transcript in the first release, so it needs no research now. Which small model finds the wake word later, with its licence, is a question for after the first release.

Needs: Nothing.

Done when: The speaker model is named in the design.

Design: [speaker-identification](design/technical/voice/speaker-identification.md), [wake-word](design/technical/voice/wake-word.md).

### Research: a2ui-express

Runs beside the building threads.

- Whether the community crate covers our catalogue, the checking and compiling while the model writes.

Needs: Nothing.

Done when: Use it, fork it or write our own is decided. Decided on 2 December 2026: the crate is used as it is, pinned (decision 903).

Design: [a2ui](design/technical/a2ui.md).

### Research: tag timing

Runs beside the building threads.

- Done on 2 December 2026: the owner chose the voice's own timings for every voice, with the estimate as the fallback.
- How a reply tag is lined up with its moment in the speech.
- Measured on the local voice and on ElevenLabs and Cartesia, with the keys on the development machine.
- It is built in the first release, by the Speech parts, Cloud speech and Reply tags packages.

Needs: Nothing.

Done when: A way is chosen; until then the estimate stands.

Design: [reply-tags](design/technical/voice/reply-tags.md), [development-machine](development-machine.md), [tag-timing](reference/tag-timing.md).

### Design: overview and timeline screens

Runs beside the building threads.

- The Overview and the Timeline of the phone and tablet app, at each width.
- The open visual questions of these screens.

Needs: Nothing.

Done when: Each screen is approved from a preview.

Design: [components](design/visual/components/README.md), [phone](design/visual/phone.md), [tablet](design/visual/tablet.md).

### Design: assistant, call and chat screens

Runs beside the building threads.

- The assistant screen, the call and the stage, and the chat, at each width.
- The open visual questions of these screens.

Needs: Nothing.

Done when: Each screen is approved from a preview.

Design: [components](design/visual/components/README.md), [phone](design/visual/phone.md), [tablet](design/visual/tablet.md).

### Design: lists and timers screens

Runs beside the building threads.

- The lists and timers screens, drawn as the bundled A2UI layouts they are.
- The open visual questions of these screens.

Needs: Nothing.

Done when: Each screen is approved from a preview.

Design: [components](design/visual/components/README.md), [a2ui](design/technical/a2ui.md).

### Design: the four cards

Runs beside the building threads.

- The four cards with no design: email, note, feedback preview, media player.

Needs: Nothing.

Done when: Each card is approved from a preview.

Design: [components](design/visual/components.md), [a2ui](design/technical/a2ui.md).

## Stage 3: Milestone 1: the walking skeleton

8 threads, then 1 that joins them. Ends when: on a new server, the first admin is set up, a paired desktop sends typed text, an assistant calls a tool, and the reply shows.

### S1 Storage and sync

A building thread.

- SQLite with migrations.
- The event log per person and for the household.
- Catching up from a position.
- Refusing a change based on an old version.
- The filtered logs: a household device follows the household log only; a personal device follows its person's log, the household log and what is shared with that person.

Owns: `crates/core/src/sync`, `apps/server/src/db`, `apps/server/migrations`.

Needs: C1 Protocol and core interfaces.

Done when: Two devices of one person see each other's changes after reconnecting, and in a test an approved household device receives no event of a person's private log.

Design: [data-and-sync](design/technical/server/data-and-sync.md).

### S2 Server, identity and pairing

A building thread.

- The server program and the connection.
- Starting from an empty database: the server sets itself up and serves the admin panel's build. Until S6 has a real build, a plain test page stands in for it.
- The server's own certificate authority, and the steps a browser takes to trust it once.
- The outgoing mail account and the one-time sign-in codes sent through it.
- Creating the first admin.
- People, the admin and member roles, and the permission check.
- The vault as a plain file.
- Pairing a personal device with a code, found over mDNS.
- A household device: its announcement or its invite, waiting for an admin's approval, and a credential the admin can revoke.

Owns: `apps/server` (its root, `src/main.rs`, `src/connection`, `src/bootstrap`, `src/tls`, `src/mail`, `src/identity`, `src/pairing`, `src/vault`).

Needs: C1 Protocol and core interfaces.

Done when: A server started on an empty database serves a test page in place of the admin panel's build over HTTPS, sends a sign-in code through a test mail server and creates the first admin; a new personal device finds the server, pairs with a code and reconnects with its key; a household device that is waiting for approval receives no household data, and once approved gets a credential that an admin can revoke.

Design: [server](design/technical/server/README.md), [identity-and-sharing](design/technical/server/identity-and-sharing.md), [pairing](design/technical/server/pairing.md), [networking](design/technical/server/networking.md), [vault](design/technical/server/vault.md), [web-admin](design/technical/clients/web-admin.md).

### S3 AI and tools

A building thread.

- One AI provider, OpenRouter, through `genai` behind the `AiProvider` interface.
- The tool gateway that checks person, module and risk.
- The assistant record.
- The typed conversation.
- One tool: add an item to a list. It calls the list interface of C1, with its fake; the Lists package provides the real one.

Owns: `crates/ai` (its root and `src/openrouter`), `crates/modules` (its root and `src/gateway`), `apps/server/src/assistants`, `apps/server/src/conversation`.

Needs: C1 Protocol and core interfaces.

Done when: A typed request makes the assistant call the tool on the fake list, and the reply streams back.

Design: [ai-providers](design/technical/server/ai-providers.md), [modules](design/technical/modules/README.md), [assistants](design/technical/voice/assistants.md).

### S4 Desktop shell

A building thread.

- The Tauri 2 project on Linux with the core inside.
- The set-up and pairing screens.
- A chat screen.

Owns: `apps/client` (its root, `src-tauri` and `src/setup`, `src/chat`).

Needs: C2 The bridge, C3 Tokens, assets and the UI base.

Done when: The app starts, pairs and shows a typed conversation, against the replayed reference conversation.

Design: [desktop](design/technical/clients/desktop.md), [clients](design/technical/clients/README.md).

### S5 Core components

A building thread.

- The 25 core components in React with Tailwind, built to match the approved pages.
- Each with its stories in Storybook, in every state.

Owns: `packages/ui/src/core`.

Needs: C3 Tokens, assets and the UI base.

Done when: The stories match the approved pages.

Design: [components](design/visual/components.md), [components](design/visual/components/README.md).

### S6 Admin panel

A building thread.

- The panel's frame with the core built for the browser.
- The first-run set-up flow: the welcome, the mail account, the first admin's code, the household, the AI provider and speech.
- The default household assistant, made when the AI provider pane is saved, with `setup.ai_provider` (decision 1048). It starts with one wake phrase, "Hey" plus its name (decision 1216).

Owns: `apps/web-admin` (its root, `src/frame`, `src/setup`), `apps/server/src/setup`.

Needs: C2 The bridge, C3 Tokens, assets and the UI base.

Done when: Against the mock, a browser runs the first-run set-up from the welcome to the people page, and the default assistant is made through the fake assistant interface.

Design: [web-admin](design/technical/clients/web-admin.md), [admin-panel](design/visual/admin-panel.md), [assistants](design/technical/voice/assistants.md).

### S7 Figure

A building thread.

- The `figure` crate: reading a package, the animation layers, built for the browser too.
- The view in TypeScript with three.js, first on a fake pose.
- The built figure files, packaged.
- The drivers that move extra parts, such as the butterfly's wing beat, built now and not later.
- Once the figure stands: the butterfly on the welcome of the first-run set-up, in place of S6's placeholder, waving in a loop on a canvas that holds only the butterfly, with no background or frame of its own; the welcome grows taller. The butterfly's wave is a one-shot gesture (`loops = false`), so it is made to play in a loop there. The welcome lives in S6's folder `apps/web-admin/src/setup`, so this is a small pull request there. It is not part of S7's pull request: the owner starts it in a thread of its own. Tracked in [issue #76](https://github.com/ianwijma/virtual-assistant/issues/76).

Owns: `crates/figure`, `packages/figure-view`.

Needs: C1 Protocol and core interfaces.

Done when: A figure stands on a page, idles, blinks and moves its mouth to a sound file.

Design: [figure](design/technical/figure/README.md), [figure-data](design/technical/figure/figure-data.md), [animation](design/technical/figure/animation.md), [rendering](design/technical/figure/rendering.md).

### S8 Speech parts

A building thread.

- Sound in and out on a device, with the playback position.
- Finding speech.
- Local speech to text.
- Local text to speech: the Piper and Kokoro voice files run directly with `ort`, linked to the ONNX Runtime that sherpa-onnx 2 brings, with espeak-ng built from source making the phonemes.
- The server changing a downloaded or added voice file so that it gives its durations.
- The voice's timings returned with the audio, for the local voices (Piper, Kokoro) and for ElevenLabs and Cartesia, with the estimate as the fallback. A local voice's word times come from lining up each word's phonemes with the sentence's phonemes.

Owns: `crates/voice` (its root and `src/audio`, `src/vad`, `src/stt`, `src/tts`).

Needs: C1 Protocol and core interfaces.

Done when: A recorded sentence becomes text, and a sentence of text becomes sound, each behind its interface.

Design: [voice](design/technical/voice/README.md), [speech-to-text](design/technical/voice/speech-to-text.md), [text-to-speech](design/technical/voice/text-to-speech.md).

### M1 The joined path

A building thread.

- The real parts of S1 to S4 and S6 swapped in for the fakes.
- One test that runs the whole path, from an empty database.
- What does not fit is fixed, or filed as a GitHub issue.
- The message that tells a device which assistants it has.

Owns: `apps/server/tests/joined_path`.

Needs: S1 Storage and sync, S2 Server, identity and pairing, S3 AI and tools, S4 Desktop shell, S6 Admin panel.

Done when: A server starts on an empty database and serves the real admin panel's build, the first admin is set up in the admin panel, a desktop pairs, sends typed text, the assistant calls a tool, and the reply shows.

Design: [implementation-plan](implementation-plan.md).

## Stage 4: Milestone 2: voice and the first features

64 threads and 1 check by you. Ends when: a person talks and the figure answers; notifications, timers and lists work, on the screens and in the admin panel against the real server.

### Voice loop

A building thread.

- Sound through the server on the device's connection.
- The conversation loop: speech in, the assistant, speech out.
- Interruption, keeping only what was heard.
- The numbers for interrupting are settled here, starting from about half a second of speech.
- The request timeline.

Owns: `apps/server/src/voice`, `crates/voice/src/stream`.

Needs: S3 AI and tools, S8 Speech parts.

Done when: A recorded request sent as audio frames over a test connection comes back as the answer's audio, and an interruption keeps only what was heard.

Design: [voice](design/technical/voice/README.md), [assistants](design/technical/voice/assistants.md).

### Summoning

A building thread.

- The states of a device and every change logged.
- Picking which device answers.
- The follow-up window.
- The wake word and the speaker match plug in through their interfaces; until they are merged, through their fakes.

Owns: `apps/server/src/summoning`.

Needs: Voice loop.

Done when: In a test, two fake devices hear one request, one answers, and the decision is logged with its reason.

Design: [summoning](design/technical/voice/summoning.md).

### Wake word

A building thread.

- The wake word found in a transcript of a small, fast model, as the design chooses for the first release.
- Sensitivity per device and a log of false wakes.

Owns: `crates/voice/src/wake`.

Needs: S8 Speech parts.

Done when: A recorded clip with the wake word starts a request, a clip without it does not, and a false wake is logged.

Design: [wake-word](design/technical/voice/wake-word.md).

### Speaker match

A building thread.

- Enrolling a voice from five recordings of each wake word and about five read sentences.
- A strict match, or carrying on as a guest.
- Reporting a wrong match.

Owns: `crates/voice/src/speaker`, `apps/server/src/enrolment`.

Needs: S8 Speech parts, Research: speaker model.

Done when: From recorded clips, enrolled people are told apart, an unknown voice is treated as a guest, and a wrong match is reported and logged.

Design: [speaker-identification](design/technical/voice/speaker-identification.md).

### Echo cancelling

A building thread.

- The device ignores its own voice and still hears "stop".

Owns: `crates/voice/src/echo`.

Needs: S8 Speech parts.

Done when: In a test with a recorded answer playing, a recorded "stop" is still heard.

Design: [voice](design/technical/voice/README.md).

### Reply tags and character state

A building thread.

- Reading tags out of the reply and stripping them before speech.
- The character's state and tag events sent to the device.
- The tag section of the prompt, built from the manifest.
- A tag's time within its clause from the voice's timings, or the estimate when the voice gives none or the timings fail.

Owns: `apps/server/src/tags`, `crates/core/src/character`.

Needs: Voice loop, S7 Figure.

Done when: In a test, a tag in a reply is stripped from the speech and reaches a fake device at its moment.

Design: [reply-tags](design/technical/voice/reply-tags.md), [character](design/technical/voice/character.md), [character-control](design/technical/voice/character-control.md).

### Figure driven by the server

A building thread.

- The figure follows the state, the tag events and the speech.
- Expressions, gestures and where it looks.
- The character and figure of an assistant are stored with it in the database (from Assistant voice and character); the figure files are kept in the data folder. Built against a fake until Assistant voice and character is merged.

Owns: `crates/figure/src/drive`, `packages/figure-view/src/drive`.

Needs: S7 Figure, Reply tags and character state.

Done when: On a test page, the figure follows a recorded stream of state, tag events and speech: it listens, thinks and speaks.

Design: [figure](design/technical/figure/README.md), [character-control](design/technical/voice/character-control.md).

### Settings and audit log

A building thread.

- The three scopes and which wins.
- Saving a batch and refusing stale fields.
- Every change logged, with undo.
- Every value is stored in the database in tables of its own (one table per scope with a column per setting, built in Settings tables), and each change is also an event in its log. The audit log is a table too (suggested: `setting_changes`: who, when, the key, the old and the new value, and whether it can be undone).
- Routing rules, quiet hours, morning time, wake sensitivity per device, a tablet's comfort settings, the choice of glance bars and the four areas are settings.

Owns: `crates/core/src/settings`, `apps/server/src/settings`, `apps/server/src/audit`.

Needs: S1 Storage and sync, S2 Server, identity and pairing.

Done when: A setting saved by a test client reaches a second fake device, a stale field is refused, and the change is undone from the audit log.

Design: [settings](design/technical/server/settings.md).

### Settings tables

A building thread, run from the Device store thread in a pull request of its own. Follow-up to Settings and audit log: its values are kept in `setting_values`, a table of keys and JSON values, and the owner wants well-defined tables (decisions 1239 to 1245 and 1248 to 1251).

- `setting_values` is replaced by `household_settings`, `person_settings` and `device_settings`, one row per owner with a typed column per setting, and row tables for settings that are lists, such as `device_glance_bar_lists`.
- Every designed setting in [settings](design/technical/server/settings.md#the-settings) gets its column now, not only the ones built today, as listed in [the columns](design/technical/server/settings.md#the-columns).
- A save with an unknown setting or a value of the wrong type is refused with a reason, and the device is told.
- `notification_main_action` has no household value.
- The audit log `setting_changes` keeps its old and new values as JSON.
- A new migration folder drops `setting_values` and makes the new tables; `06-settings` is not edited. The owner reviews the table and column names in the pull request.
- The four notification settings (`household_time_zone`, `notification_routing_rules`, `quiet_hours`, `morning_time`) move from JSON values into the columns and row tables listed in [the columns](design/technical/server/settings.md#the-columns); their names and shapes on the wire stay (decision 1249).
- Settings are named and shaped on the wire as [settings](design/technical/server/settings.md#how-a-setting-is-named-and-shaped-on-the-wire) says (decision 1251).

Owns: `apps/server/src/settings`, `crates/core/src/settings` (the setting keys and their types), a new migration folder of its own, the lines of `apps/server/src/feedback` that read the feedback repository setting, and the lines of `apps/server/src/bootstrap/notifications.rs` that read the notification settings.

Needs: Settings and audit log.

Done when: The settings tests pass on tables with proper columns, a test shows that a save with an unknown setting or a value of the wrong type is refused with a reason, the four notification settings save and read back through their tables with their wire shape unchanged, and no key-value settings table is left.

Design: [settings](design/technical/server/settings.md).

### Notifications and routing

A building thread.

- The item with its sections, seen and snooze.
- Rules for where and how an item arrives.
- Quiet hours.
- Items, seen marks, deliveries and the offline queue are stored in database tables, so they survive a restart; an event in the person's log tells their devices. Held and queued notifications survive a restart: a notification held back by quiet hours is delivered when they end, also when the server restarted in between. Rules and quiet hours are stored by Settings.
- The open pull request (#137) already stores items in five tables of its own, which is what this asks for. Before it merges: a notification held by quiet hours is in a table, not only in memory, and an event in the person's log tells the devices. Until Settings is merged, rules and quiet hours may come from a fake.
- The tables allow several answers per notification: answers are rows in a table of their own, keyed by the notification, not a column on the notification. Pull request #137 needs this before it merges.
- A notification forwarded from a device's own application, and an action on it sent back to its source.
- The Notifications module: its tools to send a notification or an announcement to a person or a device.

Owns: `crates/core/src/notifications`, `apps/server/src/notifications`, `crates/modules/src/notifications`.

Needs: S1 Storage and sync, S2 Server, identity and pairing.

Done when: In a test, a notification sent with the module's tool reaches the right fake device by its rule and can be answered or snoozed there; a notification forwarded from one fake device reaches a second, and an action on it returns to its source.

Design: [notifications-and-routing](design/technical/server/notifications-and-routing.md), [modules](design/technical/modules/README.md).

### Approvals

A building thread.

- The three kinds of approval and questions.
- Expiry and reminders.
- A tool that needs an approval ends the turn; the answer starts a new turn.
- Pending approvals and questions are stored in a database table (suggested: `approvals`) with their expiry and the waiting tool call, so a restart loses none.

Owns: `crates/core/src/approvals`, `apps/server/src/approvals`.

Needs: Notifications and routing, S3 AI and tools.

Done when: In a test, a tool that needs approval waits until a fake person answers, and an approval left unanswered is settled as expired.

Design: [approvals](design/technical/server/approvals.md).

### Timers and reminders

A building thread.

- Timers, alarms and reminders, with repeats.
- Ringing, and the fallback when a device is away.
- Timers, alarms and reminders are stored in a database table (suggested: `timers`) with the next time each is due.
- Its module.

Owns: `crates/core/src/timers`, `apps/server/src/timers`, `crates/modules/src/timers`.

Needs: Notifications and routing.

Done when: A timer set through the module's tool rings on a fake device at its time, and a device that is away gets the fallback.

Design: [timers](design/technical/server/timers.md), [modules](design/technical/modules/README.md).

### Lists

A building thread.

- Checklists and notes, shared or private.
- Working while the server is out of reach.
- Its module.
- The real list interface behind the tool of S3.
- Lists and their entries, with the tick memory, are stored in database tables (`lists` and `list_items`), and each change is also an event in the owner's log.

Owns: `crates/core/src/lists`, `apps/server/src/lists`, `crates/modules/src/lists`.

Needs: S1 Storage and sync, Device store.

Done when: An item added through the module's tool shows on a second fake device, and a change made while that device was cut off is kept after it reconnects.

Design: [lists](design/technical/server/lists.md), [modules](design/technical/modules/README.md).

### Feedback

A building thread.

- Reports with logs attached.
- Preview and sending to GitHub by an admin.
- Issues go to `ianwijma/virtual-assistant-feedback`; tests use the token on the development machine.
- Reports and drafts are stored in a database table (suggested: `feedback_reports`), and the attached logs in another (suggested: `feedback_attachments`).
- Its module.
- The facts and log lines an app attaches are built by Report a bug from the apps, with its "Report a bug" screen (decision 1616); this package has the seam and the server's own log lines are added later with it.

Owns: `apps/server/src/feedback`, `crates/modules/src/feedback`.

Needs: Notifications and routing.

Done when: A report filed through the module's tool reaches every admin as a notification, and sending it creates an issue equal to its preview, which the test then closes.

Design: [feedback](design/technical/server/feedback.md).

### Timer and list messages

A building thread. The backend that the lists and timers screens and the four cards need: the protocol has no timers or lists file.

- The protocol messages for timers, alarms and reminders, and for lists and their entries, each in a file of its own: `crates/protocol/src/timers.rs` and `crates/protocol/src/lists.rs`, in a small protocol pull request of their own.
- Their sync to clients: each change is an event in the owner's or the household's log, and a client catches up from its position, as S1 does for every log. Where Lists already carries its entries in the log, this package adds only what is missing.
- The real timers built in the running server, through a small wiring pull request, since the server's start-up is owned by S2.
- The sync of timers to clients, which issue 163 listed for Timers follow-up.
- The device side: a device with its own copy fires a due timer while the server is out of reach, and on reconnect settles with the server so it does not ring twice (household-tablet and timers designs).
- An admin's read of the household's timers and lists, for the timers and lists pages of Admin pages: features. It returns names and counts only (decision 1673). A read that counts another person's private reminders or private lists writes an access-log entry for each such person.
- Pause, resume, "+1 minute", restart and editing a timer by hand (label, where it rings, length, time and weekdays), as protocol messages, in the server, the core and the device.

- A message that reads lists from the device's synced copy, for lists in the launcher (decision 1574), in a small pull request of its own.
- A core command that edits a timer from the device's synced copy, for the timer keys in the launcher (decision 1577), in a small pull request of its own.

The first merged implementation of this package stays. The extras above are added on top of it in further small pull requests.

Owns: `crates/protocol/src/timers.rs`, `crates/protocol/src/lists.rs`, `crates/core/src/timers` and `crates/core/src/lists` (the sync and the device-side firing only), `apps/server/src/bootstrap` (the timers wiring only), `apps/client/src-tauri` (the desktop app's timers: the device tables, the event apply, the due runner and the `timer.rang_on_device` report only, decision 1398), `crates/bridge` (the relay's live sending of the outbox only, decision 1399).

This thread may also write in the server folders of Timers, Admin and S2 (`apps/server/src/timers`, `apps/server/src/admin`, `apps/server/src/connection`, a new migration folder) and in the device store folder, in small pull requests named per folder. The device store gets the tables `timers` and `timer_repeat_days` in a small pull request of its own.

Needs: Timers and reminders, Lists, S1 Storage and sync, S2 Server, identity and pairing.

Done when: In a test against the real server, a timer set and a list item added by one test client reach a second test client through sync, and a client that was cut off catches up on both after it reconnects; a test device cut off from the server fires its due timer, and after reconnecting the timer does not ring again; and an admin's test client reads the household's timers and lists.

Design: [timers](design/technical/server/timers.md), [lists](design/technical/server/lists.md), [data-and-sync](design/technical/server/data-and-sync.md), [protocol](design/technical/server/protocol.md).

### Composed components: frames and settings

A building thread.

- 12 composed components in React with Tailwind, each with its stories: card, sheet, leave sheet, save bar, top bar, tab bar, all-areas sheet, side bar, list column, page head, settings group, danger section.

Owns: `packages/ui/src/composed/frames`.

Needs: S5 Core components.

Done when: The stories match the approved pages.

Design: [components](design/visual/components.md), [components](design/visual/components/README.md).

### Composed components: notifications and conversation

A building thread.

- 10 composed components in React with Tailwind, each with its stories: notification card, notification list, quiet states, call header, call controls, folded call, conversation, chat bar, stage column, idle shelf.

Owns: `packages/ui/src/composed/conversation`.

Needs: S5 Core components.

Done when: The stories match the approved pages.

Design: [components](design/visual/components.md), [components](design/visual/components/README.md).

### Composed components: tools

A building thread.

- 15 composed components in React with Tailwind, each with its stories: set-up pane, accent picker, colour wheel, device preview, request timeline, audit log, image gallery, character card, launcher head, launcher results, launcher foot, action panel, clipboard item, person picker, timeline.

Owns: `packages/ui/src/composed/tools`.

Needs: S5 Core components.

Done when: The stories match the approved pages.

Design: [components](design/visual/components.md), [components](design/visual/components/README.md).

### Launcher

A building thread.

- Search, chips, the list of actions and the action panel.
- Keys for every action.
- The chosen form of the glass.
- How often each action is used is kept on the device, in the device store (Device store).
- Running timers on top, the notification centre and the lists and timers, from the server through the device's synced copy (desktop design); the order of actions stays local.
- Lists in the launcher follow in a pull request after the first one, once the lists-read message of Timer and list messages is merged (decision 1574).
- Pause (Ctrl P), +1 minute and Cancel on a running timer in the launcher follow in a pull request after the first one, once the core command that edits a timer from the device copy is merged (decision 1577). Until then Enter opens the timer sheet and the three actions are dimmed.

Owns: `apps/client/src/launcher`.

Needs: S4 Desktop shell, Composed components: tools, Device store, Device store wired in the client, the owner's glass choice from First build task, Timer and list messages, Timers follow-up, Notifications wired in the server, Shared screens in the desktop app.

Done when: In the app with a test server, the launcher opens on its key, finds an action and runs it from the keyboard; and a timer running on the server shows on top and a notification sent to the person shows in the notification centre.

Design: [desktop](design/technical/clients/desktop.md), [desktop](design/visual/desktop.md), [glass](design/visual/glass.md).

### Notification cards and settings view

A building thread.

- The cards at the top right and the notification list.
- The row menu of a notification, with the `notifications.acted`
  messages.
- The desktop's settings view with the save bar.
- A captured Linux notification shows as a local card at once (decision 1794); until then the gap is accepted in development builds.
- The settings page shows a short notice asking the person to log out once after the app installs the GNOME extension (decision 1797).

- Merged on the mock, before the backend-first rule. Shared screens in the desktop app puts it on the real server.

Owns: `packages/app-frame/src/notifications`, `packages/app-frame/src/settings`.

Needs: S4 Desktop shell, Composed components: frames and settings, Composed components: notifications and conversation, Notifications and routing, Settings and audit log.

Done when: Against the mock, a notification shows as a card and leaves after about 8 seconds, and a setting changed in the settings view is saved with the save bar. The same check against the real server is part of the "Done when" of Shared screens in the desktop app.

Design: [desktop](design/technical/clients/desktop.md), [desktop](design/visual/desktop.md).

### Layout messages

A building thread. The backend of a layout the server sends: the protocol names only the catalog a device has (`a2ui_catalog` in `crates/protocol/src/session.rs`), and no package sends a newer layout.

- The message that sends a device a newer layout of one of our own screens, with its name and version, in a file of its own (`crates/protocol/src/layouts.rs`).
- The server keeps the newest layout of each screen and sends it to a device that has an older one, on connecting, from `apps/server/src/layouts`.

- Sending the layouts on connect needs a hook in the connection, added by a small wiring pull request of its own, which rebases on whichever dispatch change landed first.

Owns: `crates/protocol/src/layouts.rs`, `apps/server/src/layouts`, `apps/server/src/connection` (the layouts hook only).

Needs: S2 Server, identity and pairing, S1 Storage and sync.

Done when: In a test against the real server, a test device that reports an older layout gets the newer one on connecting, and a device that has the newest gets none.

Design: [a2ui](design/technical/a2ui.md).

### A2UI renderer and bundled layouts

A building thread.

- The A2UI renderer in React, on `@a2ui/react`.
- The catalog components lists and timers use: timer card, alarm card, checklist, note, and the very long list.
- The layouts of the lists and timers screens, bundled in the client build, drawn from the device's own data.
- Keeping a newer layout that the server sends (Layout messages), in the device store (Device store), so it survives a restart.
- Copying synced list changes into the device's list tables in the device store (Device store), with a read for lists.
- The four cards draw the lists and timers the device got through the sync of Timer and list messages, with stop and snooze on Timers follow-up's messages.

Owns: `packages/ui/src/a2ui`, `packages/screens/layouts`, `crates/core/src/layouts`.

Needs: S5 Core components, C2 The bridge, Device store, Device store wired in the client, Design: the four cards, Design: lists and timers screens, Timer and list messages, Layout messages, Timers follow-up.

Done when: With a test server, the bundled list and timer layouts draw the lists and timers synced from it; with the server then cut off, they still draw from local data; and a newer layout sent by the server replaces a bundled one. This is checked in tests against the real server; the running desktop app is checked by Shared screens: lists and timers.

Design: [a2ui](design/technical/a2ui.md), [lists](design/technical/server/lists.md), [timers](design/technical/server/timers.md).

### Shared screens: overview and timeline

A building thread.

- The Overview: Notifications with the assistant's card on top.
- The Timeline: everything of today in one stream, newest first. It is one of a new person's four on the phone.
- The bar with four chosen buttons and All, and the layout by width, for phone, tablet and desktop.

- Merged on the mock, before the backend-first rule. Shared screens in the desktop app puts it on the real server.

Owns: `packages/screens` (its root, `src/layout`, `src/overview`, `src/timeline`).

Needs: Composed components: frames and settings, Composed components: notifications and conversation, Composed components: tools, Design: overview and timeline screens, Notifications and routing.

Done when: Each screen works against the mock at phone, tablet and desktop width, and a new person's phone shows Overview, the assistant, Timeline and Chat on its bar. The check against the real server is part of the "Done when" of Shared screens in the desktop app.

Design: [mobile](design/technical/clients/mobile.md), [phone](design/visual/phone.md), [tablet](design/visual/tablet.md).

### Shared screens: assistant, call and chat

A building thread.

- The assistant screen, where the character has the screen.
- The call and the stage, with Mute, Chat and End.
- The chat.

- Merged on the mock, before the backend-first rule. Shared screens in the desktop app puts it on the real server.

Owns: `packages/screens/src/assistant`, `packages/screens/src/call`, `packages/screens/src/chat`.

Needs: Composed components: frames and settings, Composed components: notifications and conversation, S7 Figure, Design: assistant, call and chat screens, M1 The joined path, Voice loop.

Done when: Each screen works against the mock at phone, tablet and desktop width, and the call folds into the chat and back. The check against the real server is part of the "Done when" of Shared screens in the desktop app.

Design: [mobile](design/technical/clients/mobile.md), [phone](design/visual/phone.md), [tablet](design/visual/tablet.md).

### Notifications wired in the server

A building thread. A small backend package: the running server builds no `NotificationService` and sends no notifications to devices (`apps/server/src/notifications/mod.rs`).

- One `NotificationService` built in the running server, with the real clock, a directory over the people and devices tables, the household's time zone and a sender over the connection registry.
- The connection hands every message from a signed-in device to the service, and tells it when a device connects and when its last connection ends.
- A tick about once a minute; the routing rules and quiet hours loaded from Settings.
- The Notifications module's tools get the service as their sender.
- The two other services that are built but not hooked up and send through notifications, Approvals (`apps/server/src/approvals/mod.rs`) and Feedback (`apps/server/src/feedback/mod.rs`), built in the running server the same way, with their modules' tools. The unused fakes re-exported by approvals go.
- Small wiring pull requests for the server's start-up and the connection, which S2 owns. It lands its dispatch lines in its own pull request and rebases on whichever dispatch change landed first (see "Dispatch changes" at the top).
- The three parts a tool needs before it can wait for an approval (decision 1223), each in a small pull request of its own:
  - The approval check in the tool gateway (`crates/modules/src/gateway`): a tool states that it needs an approval and its kind, and the gateway asks instead of running it.
  - The turn that follows a settled approval, in the conversation (`apps/server/src/conversation`): the answer starts a new turn, which runs the waiting tool when it was approved.
  - The device message that approves or refuses: approve and refuse actions on a notification (`crates/protocol/src/notifications.rs`), read by the server's notifications and approvals.

Owns: `apps/server/src/bootstrap` (the notifications, approvals and feedback wiring only), `apps/server/src/connection` (the notifications and approvals dispatch only), `crates/modules/src/gateway` (the approval check only), `apps/server/src/conversation` (the turn after an approval only), `crates/protocol/src/notifications.rs` (the approve and refuse actions only), `crates/core/src/ports/tool.rs` (the approval kind of a tool only).

Needs: Notifications and routing, Settings and audit log, Approvals, Feedback.

Done when: In a test against the real server, a notification sent with the module's tool reaches a test client as `notifications.delivered`, and an action on it comes back; a tool that needs an approval waits for the test client's answer; and a report filed through the Feedback module's tool reaches the admins as a notification.

Design: [notifications-and-routing](design/technical/server/notifications-and-routing.md).

### Device form at sign-in

A building thread. A small backend package (decision 1224): the sign-in message does not say the device's form, and the devices table does not keep it, so the notification routing cannot find a person's phone (`phone_of` in `crates/core/src/notifications/directory.rs`).

- A form field on the `signin.register` message (`Register` in `crates/protocol/src/signin.rs`): phone, tablet or desktop. The apps say it when they sign in.
- The server keeps the form with the device, in a table. The thread chooses the shape of that table and the owner reviews it in the pull request, as the kick-off rule on tables says. It has a migration of its own and is read and written by the identity code (`apps/server/src/identity/devices.rs`).
- The phone fallback in notification routing: the directory finds a person's phone from the kept form, so a personal notification that matches no rule goes to its owner's phone, and a household one to the phone of every admin.
- Small pull requests for the protocol field and for the connection's handling of the sign-in, which S2 owns.

Owns: `crates/protocol/src/signin.rs` (the form field only), `apps/server/src/identity` (the kept form only), `apps/server/src/connection` (the form from the sign-in only), `apps/server/migrations` (the new migration only), `crates/core/src/notifications/directory.rs` and `apps/server/src/notifications` (the phone lookup only).

Needs: S2 Server, identity and pairing, Notifications and routing, Notifications wired in the server.

Done when: In a test against the real server, a test client signs in as a phone and another as a desktop for the same person; a personal notification that matches no rule reaches the phone and not the desktop, and a household notification that matches no rule reaches the phone of an admin.

Design: [notifications-and-routing](design/technical/server/notifications-and-routing.md), [pairing](design/technical/server/pairing.md).

### Call messages

A building thread. The backend of the call (decision 1191): the protocol has no message to start, mute or end a call (`crates/protocol/src/voice.rs` has only typed text, text, state and closed).

- One device message each for starting, muting and ending a call, in a file of their own (`crates/protocol/src/call.rs`), in a small protocol pull request of their own.
- Their handling on the server: starting a call opens a conversation with the device's sound; muting stops the server from taking that sound while the call stays open; ending closes the conversation and sends `voice.closed`.
- Handed its messages by the connection through a small wiring pull request of its own, which rebases on whichever dispatch change landed first.

Owns: `crates/protocol/src/call.rs`, `apps/server/src/voice` (the call handling only), `apps/server/src/connection` (the call dispatch only).

Needs: Voice loop, Summoning, S2 Server, identity and pairing, Voice wired in the server.

Done when: In a test against the real server, a test client starts a call and is answered; while it is muted its sound reaches no turn; unmuted it is heard again; and ending the call closes the conversation with `voice.closed`.

Design: [mobile](design/technical/clients/mobile.md), [voice](design/technical/voice/README.md), [summoning](design/technical/voice/summoning.md).

### Figure files to devices

A building thread. A backend package: the server names an assistant's figure by id, version, hash and choices, and the device fetches the figure's zip by hash (figure-data design), but no message or route does this yet (`crates/protocol/src/figure.rs` has no message).

- The message that tells a device the figure of each of its assistants: id, version, hash and choices, from the assistant record (Assistant voice and character).
- The figure's zip served by hash over the server's HTTPS, and kept by the device in its store, so it is fetched once.
- A shipped figure handed to the core is used without a fetch; the app itself ships none and fetches each figure once (decision 1413).
- The message in a file of its own (`crates/protocol/src/figure_files.rs`); the server part in `apps/server/src/figures`; the device side in `crates/core/src/figures`.

- Telling a device its figures on connect needs a hook in the connection, and serving the zip needs an HTTPS route in S2's `apps/server/src/bootstrap/routes.rs`; both by small wiring pull requests of their own, which rebase on whichever dispatch change landed first.

Owns: `crates/protocol/src/figure_files.rs`, `apps/server/src/figures`, `crates/core/src/figures`, `apps/server/src/connection` (the figures hook only), `apps/server/src/bootstrap` (the figure route only).

Needs: S2 Server, identity and pairing, S7 Figure, Assistant voice and character, Device store.

Done when: In a test against the real server, a test device is told its assistant's figure, fetches its zip by hash, checks the hash, and the second time uses its stored copy; a shipped figure is used without a fetch.

Design: [figure-data](design/technical/figure/figure-data.md), [assistants](design/technical/voice/assistants.md), [character](design/technical/voice/character.md).

### Shared screens in the desktop app

A building thread. A wiring package: `@heem/screens` is used only by its own demo, and the desktop app's settings view runs on a fake store.

- The shared screens mounted in the desktop app (`apps/client`): Overview, Timeline, the assistant, the call and Chat, on the app's real bridge.
- Overview and the notification cards on the notifications the server sends (`notifications.delivered`, `changed`, `removed`), and the row menu's `notifications.acted` sent back.
- Chat on the real conversation: `voice.typed` out, the assistant's reply in.
- The call's start, Mute and End on the messages of Call messages. This package writes no protocol.
- The Timeline on the timers and reminders synced by Timer and list messages.
- The settings view on the core's settings, saved through sync, in place of the fake settings store.
- The assistant screen and the call show the assistant's own figure, fetched through Figure files to devices and moved by the server (Figure driven by the server, Reply tags and character state).
- People show with their photos from the server; the drawn stand-in (`packages/ui/src/core/avatar/Avatar.tsx`) stays only as the initial in the ring for a person without a photo, as the identity design says.
- The fakes of the app leave the release build (see [the fake inventory](#the-fake-inventory)): the browser run with its fake core, fake feed, samples and reference conversation (`apps/client/src/bridge.ts`, `fakeCore.ts`, `packages/app-frame/src/notifications/feed.fake.ts`), and the Tauri side's fake core and reference conversation behind `HEEM_CLIENT_FAKE` and `HEEM_CLIENT_WALK` (`apps/client/src-tauri/src/fake_core.rs`, `main.rs`), are kept for development builds and tests only.
- By the ownership rule, small pull requests of their own: the wiring in the app's root component and in `src-tauri/src/main.rs`, which S4 owns; the real settings store in `packages/app-frame/src/settings`, which Notification cards and settings view owns; and the fake feed in `packages/app-frame/src/notifications`, which the same package owns.

Owns: `packages/app-frame/src/screens`.

Needs: Shared screens: overview and timeline, Shared screens: assistant, call and chat, Notification cards and settings view, M1 The joined path, Notifications and routing, Settings and audit log, Device store, Notifications wired in the server, Call messages, Timer and list messages, Reply tags and character state, Figure driven by the server, Figure files to devices, Admin backend, Voice wired in the server, Desktop voice.

Done when: On the desktop app with a test server, a notification sent with the Notifications module's tool shows on the Overview and as a card and is answered from its row menu; a timer set on a second device shows on the Timeline; text typed in Chat gets the assistant's reply; a call is started, muted, unmuted and ended, with the assistant's own figure moving to the reply; a person's uploaded photo shows; a setting changed in the settings view reaches a second device; and the release build constructs none of the app's fakes.

Design: [desktop](design/technical/clients/desktop.md), [mobile](design/technical/clients/mobile.md), [notifications-and-routing](design/technical/server/notifications-and-routing.md), [settings](design/technical/server/settings.md).

### Desktop set-up on the real server

A building thread. A wiring package: the desktop set-up finds servers and rooms from stand-ins in every build (`packages/app-frame/src/setup/serverSearch.ts`, `rooms.ts`).

- Finding the server over mDNS on the device, in place of the fixed list of the server search.
- The rooms from the server's rooms list (`rooms.list`, built by Rooms list message), in place of the local list (decision 1206).
- By the ownership rule, small pull requests to S4's `packages/app-frame/src/setup` and `src-tauri` for the wiring.

Owns: `apps/client/src-tauri/src/discovery`.

Needs: S4 Desktop shell, S2 Server, identity and pairing, Admin backend, Rooms list message.

Done when: A desktop app on the same network as a test server finds it over mDNS, pairs, and offers that server's rooms; the release build has no fixed server or room list.

Design: [pairing](design/technical/server/pairing.md), [desktop](design/technical/clients/desktop.md), [networking](design/technical/server/networking.md).

### Rooms list message

A building thread. A small backend package: no message gives a device the existing rooms, so the desktop set-up suggests rooms from a local list (decision 1206).

- `rooms.list`, answered by `rooms.listed` with the names of the household's rooms, in a file of its own in the protocol crate, merged in a small pull request of its own before the server handling.
- The server's handling: a device whose code or invite was accepted, but which is not yet registered, may ask, and so may any signed-in device; any other sender is answered `permission.denied`.
- The dispatch line in its own pull request (see "Dispatch changes" at the top).

Owns: `crates/protocol/src/rooms.rs`, `apps/server/src/connection` (the rooms list dispatch only).

Needs: S2 Server, identity and pairing.

Done when: Against the real server, a test client whose sign-in code was accepted sends `rooms.list` and gets the rooms of the paired devices; a client that has given no accepted code is answered `permission.denied`.

Design: [pairing](design/technical/server/pairing.md), [protocol](design/technical/server/protocol.md).

### Shared screens: lists and timers

A building thread.

- The lists and timers areas, which show the bundled layouts.
- A single list as one of the four buttons.
- Working while the server is out of reach, on the desktop client.
- Offline edits wait in the outbox of the device store (Device store).
- Mounted in the desktop app beside the other shared screens, in the place Shared screens in the desktop app made for them.
- Snooze of a ringing alarm and of a due reminder, on the messages of Timers follow-up.
- Switching on the timer card's pause, resume, +1 minute, cancel and restart buttons.
- A snooze kept by a device that rings from its own copy, and its report to the server (decision 1764).
- The save of the four pinned areas, in the settings module, in a small pull request of its own (decision 1765).
- Making and changing by hand: the sheets for a new list, timer, alarm and reminder, and the menus with Rename, Make private and Delete, with the server parts they miss (decision 1766, issue 249).
- "Send to a device" on a list, with its server part (decision 1770).

Owns: `packages/screens/src/lists`, `packages/screens/src/timers`.

Needs: A2UI renderer and bundled layouts, Lists, Timers and reminders, Timer and list messages, Timers follow-up, Timer commands from a client, Shared screens in the desktop app, S4 Desktop shell, Composed components: frames and settings, Design: lists and timers screens, Device store, Device store wired in the client.

Done when: On the desktop app with a test server, a list and a timer made on a second device show; a ringing alarm is snoozed and rings again at its time; cut off from the server, one list edit and one timer firing work; after reconnecting there is no duplicate item and no second ring; and a newer layout sent by the server replaces a bundled one in the app.

Design: [a2ui](design/technical/a2ui.md), [lists](design/technical/server/lists.md), [timers](design/technical/server/timers.md), [phone](design/visual/phone.md).

### Timers follow-up

A building thread. Issue 163 holds the details.

- Snooze of a ringing alarm and of a due reminder.
- A running timer as a "being worked on" item in Notifications.
- The sync of timers to clients is built by Timer and list messages, not here.
- Settling the other ring notifications of a timer when one is acknowledged.
- The backend comes before the screens that show snooze and the running timer (Shared screens: lists and timers, A2UI renderer and bundled layouts, Launcher), by the backend-first rule; it no longer waits for them.

Owns: `crates/core/src/timers`, `apps/server/src/timers`, `crates/modules/src/timers` (the folders of Timers and reminders). The screens are Shared screens: lists and timers'.

Needs: Timers and reminders, Timer and list messages, Notifications wired in the server.

Done when: In a test against the real server, a test client snoozes a ringing alarm and a due reminder and each returns at the chosen time; a running timer reaches the test client as a "being worked on" item in Notifications; and acknowledging one ring settles the others.

Design: [timers](design/technical/server/timers.md).

### Timer commands from a client

A building thread.

- The messages a client sends to pause, resume, add time to, cancel and restart a timer, answered with the sync events the protocol already has (`timer.paused`, `timer.resumed`, `timer.extended`, `timer.cancelled`, `timer.restarted`).
- The messages sit in a file of their own in the protocol crate.
- The card's buttons are switched on by Shared screens: lists and timers; the A2UI package draws them switched off.

Owns: `crates/core/src/timers`, `apps/server/src/timers`, `crates/modules/src/timers` (the folders of Timers and reminders), and its own file in the protocol crate.

Needs: Timers and reminders, Timer and list messages, Timers follow-up.

Done when: In a test against the real server, a test client pauses, resumes, extends, cancels and restarts a timer and each change reaches a second test client through the sync.

Design: [timers](design/technical/server/timers.md).

### Ollama provider

A building thread.

- Ollama as a second AI provider, behind the same `AiProvider` interface.
- Checks that `genai` can set the window size, keep the model loaded and handle tool calls without an id.

Owns: `crates/ai/src/ollama`.

Needs: S3 AI and tools.

Done when: The tool call of S3's check runs through Ollama on the development machine, with a small model and no cloud access.

Design: [ai-providers](design/technical/server/ai-providers.md), [development-machine](development-machine.md).

### OpenRouter without genai

A building thread.

- Our own client for OpenRouter behind the same `AiProvider` interface, in the form the "OpenRouter" row of the backends table asks: usage asked for, a model's thinking sent back as it came, prompt-keeping markers for the models that take them, and the serving company steered.
- `genai` removed from the workspace: its line and its `preserve_order` comment in the root `Cargo.toml`.

Owns: `crates/ai/src/openrouter`.

Needs: Ollama provider.

Done when: The tool call of S3's check runs through our own OpenRouter client, and `genai` is no longer in `Cargo.lock`.

Design: [ai-providers](design/technical/server/ai-providers.md), [backends](design/technical/harness/backends.md).

### Android shell

A building thread.

- The Android build of the same Tauri project.
- Set-up and pairing on a phone.
- CI builds an installable APK with every release candidate.
- The Android tools and the emulator are already on the development machine.

Owns: `apps/client/src-tauri/gen/android`, the Android job in `.github/workflows`.

Needs: S4 Desktop shell, M1 The joined path.

Done when: The APK from a release candidate installs on the emulator, pairs with a test server and shows a typed conversation with its assistant.

Design: [mobile](design/technical/clients/mobile.md), [tauri](reference/tauri.md).

### Android voice service

A building thread.

- The Kotlin service that keeps the microphone and the connection alive.
- Bindings to the core with UniFFI, or by hand over JNI.
- Notifications on Android.
- The phone's and the tablet's microphone and speaker, with echo cancelling, sending audio frames to the server over the connection of Voice wired in the server and playing the reply; the Android counterpart of Desktop voice.

Owns: The voice service's Kotlin package in `apps/client/src-tauri/gen/android`, `crates/bridge/src/uniffi`.

Needs: Android shell, Voice loop, Wake word, Summoning, Voice parts wired with their stores, Notifications wired in the server, Voice wired in the server, Echo cancelling.

Done when: On the emulator, with recorded sound fed to its microphone, a recorded wake word starts a request against a test server while the screen is off, through the summoner the running server builds; and a notification sent with the module's tool shows as an Android notification.

Design: [mobile](design/technical/clients/mobile.md).

### Shared screens on the phone

A building thread. A wiring package: no package mounts the shared screens in the Android build.

- The shared screens mounted in the phone app, by width: Overview, the assistant, Timeline and Chat, the bar with four chosen buttons, and the All sheet with lists, clipboard, settings and modules (mobile design).
- The phone's settings, and in the All sheet the quick link that opens the admin panel already signed in (Admin backend).
- On the same real bridge and data as the desktop app; no fakes in the release build.

Owns: `packages/app-frame/src/phone`.

Needs: Android shell, Shared screens in the desktop app, Shared screens: lists and timers, Admin backend, Figure files to devices.

Done when: On the emulator with a test server, a new person's phone shows Overview, the assistant, Timeline and Chat on its bar with real data; a notification and a timer from another device show; and the quick link opens the admin panel signed in.

Design: [mobile](design/technical/clients/mobile.md), [phone](design/visual/phone.md).

### Admin backend

A building thread. The backend the admin pages need and no package owns. Checked against the code on 9 December 2026: the connection hands only the people and devices messages to a handler (`apps/server/src/connection/session.rs`), and the protocol has no message for the rest.

- Assistants: create, read, change and delete, with their identity, brain and abilities, and which modules each has; and assigning an assistant to a person or a device (assistants design). Today the protocol only tells a device which assistants it has (`crates/protocol/src/assistants.rs`).
- Wake phrases: when an assistant's wake phrases change, the server sends `assistants.assigned` again to the connected devices of that assistant (wake word design).
- AI providers: the list of providers with their state, and a test of one. Today there is only `setup.ai_provider` at first run.
- Speech: the speech settings (provider, language, voice, the wake word's sensitivity per device), stored through Settings, and a test of each. The first-run set-up's speech step gets its message too (`setup.speech`, stored through the same settings): `crates/protocol/src/setup.rs` has none today.
- Modules: the list of modules, and turning one on or off per assistant, by changing the assistant's module list (`assistants.change`).
- The vault: the names of the stored secrets, and setting, replacing or removing a secret, such as a provider's key. A stored secret is never sent back to the panel (decision 1203).
- Settings read and write for the admin panel, in the household's, a person's and a device's scope, through the Settings service. A device already writes its own settings through sync.
- Feedback reports: the list, the preview of the issue, and sending it. Feedback has no protocol messages.
- People and devices: the list of devices (`devices.list`) and a device's page, with renaming a device and setting its room (a device's kind cannot change), and the list of rooms, kept in a `rooms` table; a person's page, changing their role, their photo (uploaded and served over an HTTP route of the server), and removing a person and restoring a removed one; `devices.invite_list` with `devices.invites` (decision 1006), and the code given in person: an admin-issued code, written through the code module of Sign-in codes kept. Only an admin makes a sign-in code; a signed-in app never shows one, and there is no `signin.code_for_device`. Today the protocol has only `people.list`, `people.invite` and the waiting, approve, revoke and invite messages of devices. A household tablet's settings are written through the settings messages above.
- The quick link from a signed-in app: a device that is signed in asks for a one-time link that opens the admin panel already signed in (mobile and web-admin designs).
- Each handler checks the permission: an admin reaches everything, a member only their own things, so Admin pages: a member's own things is filtered by the server.
- The messages in a file of their own (`crates/protocol/src/admin.rs`), in a small protocol pull request of their own. The handlers in `apps/server/src/admin`, handed their messages by the connection through a small wiring pull request, since S2 owns the connection.
- The logs' messages are not here: Admin logs backend adds them.
- It lands its dispatch lines in its own wiring pull request and rebases on whichever dispatch change landed first.

Owns: `crates/protocol/src/admin.rs`, `apps/server/src/admin`, `apps/server/src/connection` (the admin dispatch only).

Needs: M1 The joined path, S2 Server, identity and pairing, S3 AI and tools, S8 Speech parts, Settings and audit log, Assistant voice and character, Feedback, Sign-in codes kept.

Done when: In a test against the real server, an admin's test client creates, reads, changes and deletes an assistant and gives it a module; lists the providers and tests one; saves a speech setting and tests the voice; takes a module from an assistant and gives it back; lists the secret names, sets, replaces and removes a secret, and never gets a stored secret back; reads and writes a setting in each scope; lists a feedback report with its preview; lists the devices and opens one, renames a device and sets its room, lists the device invites, and issues a sign-in code that then signs a person in; assigns an assistant to a person and to a device; uploads a person's photo over the HTTP route, removes the person and restores them; saves the set-up's speech step; and a signed-in test device gets a quick link that opens the panel signed in. A member's test client gets only their own things and is refused the rest.

Design: [web-admin](design/technical/clients/web-admin.md), [assistants](design/technical/voice/assistants.md), [ai-providers](design/technical/server/ai-providers.md), [settings](design/technical/server/settings.md), [vault](design/technical/server/vault.md), [modules](design/technical/modules/README.md), [feedback](design/technical/server/feedback.md), [identity-and-sharing](design/technical/server/identity-and-sharing.md).

### Admin panel on the real server

A building thread. A wiring package: the panel's bridge opens the mock unless it is built with `VITE_HEEM_SERVER=1` (`apps/web-admin/src/frame/bridge.ts`).

- The build the server serves talks to the real server with no build flag. The mock stays for the development server and for tests.
- The bridge's worker and its wasm module are put where the served build looks for them.
- Each admin page package wires its own pages to the real server; this package only makes the real server the panel's default.
- The stand-ins of the panel leave the served build (see [the fake inventory](#the-fake-inventory)): the fake server transport, the fake assistant maker of the set-up (`apps/web-admin/src/setup/assistants.ts`) and the people drawn from set-up data in the frame (`Frame.tsx`) are used only by the development server and tests.
- The server always serves the panel's build: the plain test page it serves at `/` without `--admin-dir` (`apps/server/src/bootstrap/routes.rs`) is kept for tests only, and a shipped server finds the build in its install folder.

Owns: `apps/web-admin/src/frame` (the bridge choice and the frame's people source only), `apps/web-admin/src/setup` (the fake assistant maker only), the panel's build set-up at the root of `apps/web-admin`, `apps/server/src/bootstrap` (the admin build fallback only).

Needs: S6 Admin panel, M1 The joined path.

Done when: The panel served by a test server, opened in a browser, signs an admin in and runs on the real server without a build flag, and the development server still opens on the mock; the served build contains no fake transport and no fake assistant maker; and a server started without `--admin-dir` serves the installed panel, not the test page.

Design: [web-admin](design/technical/clients/web-admin.md), [bridge](design/technical/clients/bridge.md).

### Admin logs backend

A building thread. The backend of Admin pages: logs. Checked against the code on 9 December 2026: the protocol has no message for request timelines, the summoning log, the audit log or an access log.

- Reading the request timelines, from the tables of Request timelines kept, for admins only.
- Reading the summoning log, from `summoning_decisions`, with the reason for each decision.
- Reading the audit log of settings changes, from Settings, and asking for an undo.
- The log of admin access to other people's data: a table of its own (suggested: `admin_access_entries`), read by the logs page. Its writer is this package's access-log module (`apps/server/src/access_log`); this package also adds the call to it in Admin backend's handlers wherever an admin reads or changes another person's things, in a small pull request to `apps/server/src/admin`.
- Filters on each log: by time, person and device.
- The messages in a file of their own (`crates/protocol/src/admin_logs.rs`), in a small protocol pull request of their own. The handlers in `apps/server/src/admin_logs`, handed their messages by the connection through a small wiring pull request of its own, which rebases on whichever dispatch change landed first.
- A migration folder of its own for the access log.

Owns: `crates/protocol/src/admin_logs.rs`, `apps/server/src/admin_logs`, `apps/server/src/access_log`, `apps/server/src/connection` (the logs dispatch only), `apps/server/src/admin` (the access-log calls only), a migration folder of its own.

Needs: S2 Server, identity and pairing, Request timelines kept, Settings and audit log, Voice parts wired with their stores, Admin backend.

Done when: In a test against the real server, an admin's test client reads a request's timeline, a summoning decision with its reason, a settings change from the audit log, and the access-log entry written when it opened another person's page, each filtered; undoes the change; and a member's test client is refused every log.

Design: [web-admin](design/technical/clients/web-admin.md), [server](design/technical/server/README.md), [settings](design/technical/server/settings.md), [summoning](design/technical/voice/summoning.md).

### Admin pages: people and devices

A building thread.

- People and roles, a person's page with their photo, inviting a person, and removing and restoring a person.
- Devices and a device's page, with its name and room, which an admin sets, its kind, which is only shown, and the settings of a household tablet.
- The household device invites, and the devices waiting for approval.
- The codes given in person: a code an admin issues, with a screen. A code
  from a device that is already signed in has no admin screen; it is
  proven in the end-to-end test only.
- A self-made accent on a person's Accent page sends four hex colours, a light and a dark one for each of the first and second colour; it merges after the server pull request ([issue #364](https://github.com/ianwijma/virtual-assistant/issues/364)).
- Its backend is the people and devices messages the server already handles, and those Admin backend adds: `devices.list`, a device's page, a person's page and role, `devices.invite_list` and the two sign-in codes, stored by Sign-in codes kept. A household tablet's settings are written through Admin backend's settings messages. This package writes no protocol or server code. Its pages run on the real server.

Owns: `apps/web-admin/src/pages/people`, `apps/web-admin/src/pages/devices`.

Needs: S6 Admin panel, Composed components: frames and settings, Composed components: tools, Sign-in codes kept, Admin backend, Admin panel on the real server.

Done when: Against the real server, an admin invites a person, uploads their photo, removes and restores them, opens a device's page, renames it and sets its room (its kind is shown, not set), and approves a waiting household device. A person can sign in with a code from an admin.

Design: [web-admin](design/technical/clients/web-admin.md), [admin-panel](design/visual/admin-panel.md), [pairing](design/technical/server/pairing.md).

### Admin pages: assistants, AI and speech

A building thread.

- Assistants: their identity, brain and abilities, and which modules each has.
- The AI providers page, with the two risks of a Claude subscription.
- The Speech page: the speech to text provider and the text to speech provider (`speech_to_text_provider`, `text_to_speech_provider`), language, voice, the sensitivity of the wake word, and a test of each.
- The server part stores what these pages change: wake phrases, voice and character on the assistant (Assistant voice and character), and speech settings through Settings. The messages and handlers are Admin backend's.
- The first-run set-up's speech pane sends `setup.speech` (Admin backend), in a small pull request to S6's `apps/web-admin/src/setup`.
- Assigning an assistant to a person or a device, on Admin backend's messages.
- Held: pull requests 175 and 177 were built on the mock. They wait until Admin backend is merged; then this thread wires the pages to the real server and finishes.

Owns: `apps/web-admin/src/pages/assistants`, `apps/web-admin/src/pages/ai`, `apps/web-admin/src/pages/speech`.

Needs: S6 Admin panel, Composed components: frames and settings, Composed components: tools, Admin backend, Admin panel on the real server, Assistant voice and character.

Done when: Against the real server, an admin adds an assistant, gives it a module, assigns it to a person, and changes its provider and voice; and the set-up's speech step is saved on the server.

Design: [web-admin](design/technical/clients/web-admin.md), [admin-panel](design/visual/admin-panel.md).

### Admin pages: logs

A building thread.

- The request timeline, for admins only.
- The log of summoning decisions, with the reason for each.
- The log of admin access to other people's data.
- The audit log of settings changes, with undo.
- The page of one request, opened from a row of the Requests log, with that request's bars.
- Its backend is Admin logs backend: the messages and handlers for every log, the audit log's undo, and the admin access log's table. This package writes no protocol or server code.

Owns: `apps/web-admin/src/pages/logs`.

Needs: S6 Admin panel, Composed components: frames and settings, Composed components: tools, Admin logs backend, Admin panel on the real server.

Done when: Against the real server, each log shows and filters, and a change is undone from the audit log.

Design: [web-admin](design/technical/clients/web-admin.md), [admin-panel](design/visual/admin-panel.md), [server](design/technical/server/README.md).

### Admin pages: features

A building thread.

- Each person's notification routing, which an admin can view and change.
- The feedback reports, with the preview of the issue.
- The wallpaper galleries.
- The backup overview of the copies made before updates, read from the list of database copies of Updates and backups.
- A page for each other feature of the system: timers, lists, email and clipboard.
- Held: pull requests 167 and 168 were built on the mock. They wait until Admin backend is merged; then this thread wires the pages to the real server and finishes.
- This package finishes with the routing, feedback, timers and lists pages. The wallpaper, backup, email and clipboard pages read backends of milestone 3; Admin pages: features of milestone 3 adds them (decision 1202). Their page code stays in pull request 168 on the fake and is not wired into the frame (decision 1458).
- The timers and lists pages finish read-only: the real server has only their admin reads, and any admin writes come with the design of those pages (decision 1459).

Owns: `apps/web-admin/src/pages/features`.

Needs: S6 Admin panel, Composed components: frames and settings, Composed components: tools, Admin backend, Admin panel on the real server, Timer and list messages.

Done when: Against the real server, the routing, feedback, timers and lists pages each show their data, and the routing and feedback pages save a change with the save bar (decision 1459).

Design: [web-admin](design/technical/clients/web-admin.md), [admin-panel](design/visual/admin-panel.md), [server](design/technical/server/README.md).

### Admin pages: a member's own things

A building thread.

- A member who is not an admin signs in to the admin panel and manages
  their own things: own profile, own devices, own assistant and own
  settings, as the web-admin design states.
- The existing admin pages are shown to a member with what they may not
  see or do left out: pages, list entries, fields and actions. There is
  no separate design for a member's pages.
- The pages are filtered to the member's own things: the devices list,
  for example, shows only their own devices. What a member may create and
  delete is in [web-admin](design/technical/clients/web-admin.md)
  (decisions 1356 and 1357), and the server does the leaving-out
  (decision 1355).
- The purpose is that a member can set up their own things when needed,
  for example create their own assistant, also a second one. The client
  apps have no such pages (decision 69), which is why the panel offers
  them.
- The start-up routing sends a person who is not an admin to these pages.
- The stand-in refusal of M1 ("Only an admin can sign in to the admin
  panel.") is removed.
- The server filters what a member gets: Admin backend checks the
  permission in each handler.
- A member's own settings page (the person scope of settings) is built
  by this package, in `pages/member`.
- The package is built against the real server. There is no mock data
  for a member; tests sign in as a member on a test server.
- The package is built in two parts, each with its own pull request
  (decision 1361, which replaces decision 1351):
  - Part 1: the role, the routing of a member into the panel, the
    removal of the refusal, and showing a member only the destinations
    they may reach. It is in pull requests 255 (the role in the welcome
    and the sign-in grant), 256 (a member gets no removed devices), 281
    (the member pages) and 280 (the wiring), and one more pull request
    with the end-to-end check below.
  - Part 2: the member's own devices, own profile and own assistants.
    A member sees no feature pages for now (decision 1539). What a
    member sees is decided in decisions 1367 to 1373 (own profile as
    the landing page, a "Profile" entry, and the People, AI providers,
    Speech, AI command-line tool, Feedback, log and household assistant
    pages hidden; galleries read-only with pictures added). The role
    field on the own profile page is read-only. A member's Devices
    list hides household devices, the guest setting is left out on an own
    assistant, and a member removes only pictures they added themselves.
    It waits for "Admin pages:
    people and devices" and "Admin pages: assistants, AI and speech" to
    be merged.
- An end-to-end job in CI checks that a member signs in on a real
  server: it builds the server and the panel and drives the panel in a
  browser. It is added before part 1 merges.
- Pull request 166 holds the decisions and the open questions only.

Owns: `apps/web-admin/src/pages/member`.

Needs: Part 1: M1 The joined path, S6 Admin panel, Composed components: frames and settings, Composed components: tools, Admin backend, Admin panel on the real server. Part 2 adds: Admin pages: people and devices, Admin pages: assistants, AI and speech.

Done when: Part 1: against the real server, a person who is not an admin signs in to the panel, is routed in, the refusal is gone, and they see only the destinations a member may reach; the end-to-end job in CI passes. Part 2: against the real server, a member who is not an admin sees the admin pages with what they may not reach left out, changes their own things, and cannot see or change anything of another person.

Design: [web-admin](design/technical/clients/web-admin.md), [identity-and-sharing](design/technical/server/identity-and-sharing.md).

### Admin pages: vault

A building thread. The page for the vault, which the web-admin design lists and no page package built.

- The names of the stored secrets, and setting, replacing or removing a secret. A stored secret is never shown back (decision 1203).
- On Admin backend's vault messages. This package writes no protocol or server code.

Owns: `apps/web-admin/src/pages/vault`.

Needs: S6 Admin panel, Composed components: frames and settings, Composed components: tools, Admin backend, Admin panel on the real server.

Done when: Against the real server, an admin sees the names of the stored secrets, replaces a provider's key and removes a secret, and no secret's value reaches the page.

Design: [web-admin](design/technical/clients/web-admin.md), [vault](design/technical/server/vault.md), [admin-panel](design/visual/admin-panel.md).

### Voices kept

A building thread. Follow-up to Speaker match: its enrolment stores are in memory and lose everything on a restart.

- The enrolment recordings, the voiceprints and the enrolment attempts stored in database tables, as blobs, in place of the memory store.
- The wrong-match reports with their snippet, the whole utterance that was matched (wake word and request, decision 1532), in a table; a snippet is removed with its notice, or after 30 days at the latest.
- A person deletes their own recordings and voiceprint in one transaction.
- A migration folder of its own. The table names are suggestions the thread may change, for example `voice_recordings`, `voiceprints` and `wrong_match_reports`; the owner reviews them in the pull request.

Owns: `apps/server/src/enrolment` (its stores), a migration folder of its own.

Needs: Speaker match.

Done when: In a test, a voice enrolled, a wrong-match report made and a database that is closed and opened again: the voiceprint still matches, the report is still there, a snippet older than 30 days is gone, and a deleted person's recordings and voiceprint are gone.

Design: [speaker-identification](design/technical/voice/speaker-identification.md).

### Assistant voice and character

A building thread. Follow-up to Wake word and S3 AI and tools: the wake phrases are passed in as arguments and are stored nowhere.

- The wake phrases of an assistant, with their other spellings, stored in a table of their own.
- The assistant's voice and its character and figure reference stored as fields on its record.
- The phrases sent to every device from that record.
- A migration folder of its own. The table and column names are suggestions the thread may change, for example `assistant_wake_phrases`; the owner reviews them in the pull request.

Owns: `apps/server/src/assistants` (its stores), a migration folder of its own.

Needs: S3 AI and tools, Wake word.

Done when: In a test, an assistant saved with two wake phrases, a voice and a character keeps all of them after the database is closed and opened again, and a fake device is sent the phrases.

Design: [assistants](design/technical/voice/assistants.md), [wake-word](design/technical/voice/wake-word.md), [character](design/technical/voice/character.md).

### Request timelines kept

A building thread. Follow-up to Voice loop, whose request timeline is kept in memory (decision 1098).

- Each request timeline, with its steps, written to database tables, so the Admin pages: logs can show it.
- The last 50 in memory may stay as a cache, or go.
- A migration folder of its own. The table names are suggestions the thread may change, for example `request_timelines` and `request_timeline_steps`; the owner reviews them in the pull request.

Owns: `apps/server/src/voice` (the timeline store only), a migration folder of its own.

Needs: Voice loop.

Done when: In a test, a request's timeline is read back in full from the database after it is closed and opened again.

Design: [voice](design/technical/voice/README.md).

### Device storage ports

A building thread, with one small contract pull request. Follow-up to C1 Protocol and core interfaces and S1 Storage and sync: the core's `Storage` port is a generic store of keys and values, and the owner wants dedicated tables per functionality (decisions 1236, 1237 and 1246).

- The key-value `Storage` port in `crates/core/src/ports` is replaced by five typed stores: the outbox, the read positions, the saved events, the bridge's sign-in details and the bridge's last page.
- Each typed store has a fake for tests in `crates/core/src/fakes`. A fake is never the store of a running app; nothing that must survive a restart is kept only in memory.
- The sync client, the bridge's relay and the browser's tab storage move onto the typed stores.
- The `MemoryStorage` fake, the reference conversation and the tests that use the port (`apps/server/tests/joined_path`, `crates/core/tests/fakes.rs`) move onto the typed stores (decision 1247).

Owns: `crates/core/src/ports` (the storage port), `crates/core/src/fakes` (its fakes), and only the lines of `crates/core/src/sync`, `crates/bridge`, `crates/bridge-wasm`, `apps/server/tests/joined_path` and `crates/core/tests/fakes.rs` that use the port.

Needs: C1 Protocol and core interfaces, S1 Storage and sync.

Done when: The existing sync tests and the reference conversation pass on the typed stores, and no key-value `Storage` port is left.

Design: [repository](design/technical/repository.md), [data-and-sync](design/technical/server/data-and-sync.md).

### Device store

A building thread. Follow-up to Storage and sync and Desktop shell: no device has a store that survives a restart.

- Dedicated SQLite tables per functionality, with proper columns, behind the typed stores of Device storage ports, for the Tauri clients (desktop, and phone and tablet), so the saved copy, the outbox and the read positions survive a restart. Each typed store keeps its state in a table of its own. There is no generic key-value table.
- Pull request 179 is this package. It stays a draft until Device storage ports is merged; it keeps its SQLite set-up, migrations loader and restart test, and drops the `stored_values` table and its migration.
- A migration folder of its own on the device. The thread chooses the table names, and the owner reviews them in the pull request.
- The browser keeps its tab storage.
- What the Launcher and the Clipboard keep on the device goes in this store, in tables of their own, not in rows of a shared table.

Owns: `apps/client/src-tauri/src/storage`.

Needs: S1 Storage and sync, S4 Desktop shell, Device storage ports.

Done when: In a test, what is written through each typed store, the outbox among it, is read back after the store is closed and opened again, and the sync client catches up from its saved position.

Design: [repository](design/technical/repository.md), [data-and-sync](design/technical/server/data-and-sync.md).

### Device store wired in the client

A building thread. Follow-up to Device store: the store exists but nothing opens it.

- The app opens the device store in its data folder at start.
- The app builds its core with the sync client, which it does not have today (it builds only `FakeCore` or `RelayCore`).
- The app hands the store's typed stores to the core.
- The dead-code allowance in the storage module is removed.
- The credential leaves `server.json` and is kept only in the device store's sign-in table. `server.json` keeps the server address and the pinned key.
- The device store's sync state (saved events, read positions, outbox) is emptied when the device forgets its sign-in, and when it pairs with a server whose address or pinned key differs from the stored one.

Owns: the lines in `apps/client/src-tauri` (`src/main.rs` and the app set-up) that build the core with the sync client, open the store and hand it to the core, `apps/client/src-tauri/src/stored_server.rs`, and the dead-code allowance line in `apps/client/src-tauri/src/storage/mod.rs`.

Needs: Device store, S4 Desktop shell, and the bridge pull request "RelayCore takes the sync client" (`crates/bridge`, `RelayCore::with_sync`).

Done when: The desktop app is closed and started again, and its saved copy and outbox are still there, checked in a test against the real store.

Design: [repository](design/technical/repository.md), [data-and-sync](design/technical/server/data-and-sync.md).

### Sign-in codes kept

A building thread. Follow-up to S2 Server, identity and pairing: its sign-in codes are in memory and are lost on a restart.

- Every emailed sign-in code stored in a database table until it is used or runs out. The same table holds the codes an admin issues, which Admin pages: people and devices adds.
- The same limits as today: 10 minutes, and the tries allowed.
- A migration folder of its own. The table name is a suggestion the thread may change, for example `sign_in_codes`; the owner reviews it in the pull request.
- The household devices waiting for an admin's approval, today held only in memory (`WaitingDevices` in `apps/server/src/bootstrap/state.rs`), stored in a table of their own (for example `waiting_devices`), so a restart loses none.

Owns: `apps/server/src/pairing/codes.rs`, `apps/server/src/pairing` (the waiting devices store only), a migration folder of its own.

Needs: S2 Server, identity and pairing.

Done when: In a test, a code made, then the database closed and opened again, still signs in once, and a used code and a code past its time do not; and a household device waiting for approval is still waiting after the server is started again.

Design: [identity-and-sharing](design/technical/server/identity-and-sharing.md#signing-in), [pairing](design/technical/server/pairing.md).

### Voice parts wired with their stores

A building thread. Follow-up to Summoning, Wake word and Speaker match: the running server builds none of them yet, and the one table of the summoning log is never written.

- The summoner built in the running server with the summoning log in its table, the stores of Voices kept, and the wake sensitivity from settings (a fake until Settings is merged).
- The false wake count worked out from the summoning log, as a query in the summoning module.
- A small wiring pull request, since the server's start-up is owned by S2.

Owns: `apps/server/src/bootstrap` (the voice wiring only), `apps/server/src/summoning` (the false wake query only).

Needs: Voices kept, Summoning, Wake word, Speaker match.

Done when: In a test, the server started on a new database writes a summoning decision into its table, and an enrolled voice is still known after the server is started again.

Design: [summoning](design/technical/voice/summoning.md), [speaker-identification](design/technical/voice/speaker-identification.md).

### Voice wired in the server

A building thread. A backend package: the running server builds none of the voice session, the reply tags or the enrolment (`apps/server/src/bootstrap/state.rs`), and the connection routes only typed text from the voice messages, with no audio frames (`apps/server/src/connection/session.rs`).

- The voice session of Voice loop, the reply tags and character state of Reply tags and character state, and the enrolment of Speaker match built in the running server, with the summoner and stores of Voice parts wired with their stores.
- The connection carries a device's audio frames to the voice session and the reply's audio frames, text, state and character tags back, and hands the enrolment messages to the enrolment.
- Small wiring pull requests for the server's start-up and the connection, which S2 owns; each rebases on whichever dispatch change landed first.

Owns: `apps/server/src/bootstrap` (the voice session, tags and enrolment wiring only), `apps/server/src/connection` (the audio frames and the voice and enrolment dispatch only).

Needs: Voice loop, Reply tags and character state, Speaker match, Voice parts wired with their stores, S2 Server, identity and pairing.

Done when: In a test against the real server, a test client streams recorded speech with the wake word as audio frames over the connection and gets the reply as audio frames with its text, state and character tags; "stop" sent while it plays interrupts it; and an enrolment made over the connection is kept after the server is started again.

Design: [voice](design/technical/voice/README.md), [reply-tags](design/technical/voice/reply-tags.md), [speaker-identification](design/technical/voice/speaker-identification.md), [protocol](design/technical/server/protocol.md).

### Speech engines in the server

A building thread. A backend package: the running server builds no speech engine (text to speech or speech to text), so the voice test and the transcription test of Admin backend fail outside tests (`apps/server/src/bootstrap/state.rs`).

- The server's start-up builds the speech engines of S8 Speech parts from the household's speech settings (`speech_to_text_provider`, `text_to_speech_provider`, `speech_language`, `speech_voice`), local engines only. No vault key is read here; a cloud engine comes with a package of its own. The model files are in `<data_dir>/models/`. When no engine can be built, the server still starts and logs a warning.
- The split of the single `speech_provider` setting into `speech_to_text_provider` and `text_to_speech_provider` is a small pull request of its own, merged before this package's pull request.
- The settings store's write notice (a notice after each committed household settings write) is a small pull request of its own, merged before this package's pull request.
- The engines are handed to the admin handlers of Admin backend, so its voice test and transcription test run on the real engines.
- The start-up also builds the real speaker matcher (CAM++) and the real speech gate, and hands them, with the speech to text and text to speech engines, to the voice engines slot that Voice wired in the server leaves.
- A change to a speech setting takes effect on the engines without a restart.
- A small wiring pull request for the server's start-up, which S2 owns; it rebases on whichever dispatch change landed first.

Owns: `apps/server/src/bootstrap` (the speech engines wiring only), `apps/server/src/admin` (handing the engines to the handlers only).

Needs: S2 Server, identity and pairing, S8 Speech parts, Settings and audit log, Admin backend.

Done when: In a test against the real server started on an empty database, an admin's test client saves a speech setting and the voice test returns audio from the real engine, and the transcription test, which speaks a fixed sentence with the household's voice, returns that sentence's text; neither fails for want of an engine. That test uses the local Piper and Moonshine engines, is marked ignored, and is run by hand where the models are.

Design: [settings](design/technical/server/settings.md), [voice](design/technical/voice/README.md), [ai-providers](design/technical/server/ai-providers.md).

### Desktop voice

A building thread. A device package: the desktop app never turns on the `device-sound` feature of `crates/voice`, so it has no microphone or speaker.

- The microphone and the speaker in the desktop app, through `device-sound` of `crates/voice`, with the playback position.
- Echo cancelling (Echo cancelling) between the reply that plays and the microphone.
- The audio frames to and from the server over the app's connection, on Voice wired in the server.
- A small wiring pull request to S4's `src-tauri` for the app's start-up.
- The microphone stays off in the app until "Desktop listening setting" adds the listening setting (decision 1469).

Owns: `apps/client/src-tauri/src/voice`.

Needs: S4 Desktop shell, S8 Speech parts, Echo cancelling, Voice wired in the server.

Done when: In a test with the real speech models that runs through the desktop app's own start-up wiring against a test server, with listening switched on by the test, recorded speech played into the microphone with the wake word gets the assistant's reply on the speaker; the reply's own sound does not wake it again; and "stop" said while it plays interrupts it. Showing this in the running app belongs to "Desktop listening setting" (decisions 1469 and 1471).

Design: [desktop](design/technical/clients/desktop.md), [voice](design/technical/voice/README.md).

### Desktop listening setting

A building thread. A device package: the desktop app has no stored listening setting, no push-to-talk key and no lock check, so the microphone of "Desktop voice" stays off in the app (decision 1469).

- The stored listening setting, in tables of the package's own with its own migration folder; the thread chooses the table names.
- Push-to-talk with a global shortcut as the default way to start talking. No keys are set for it at first. The shortcut is registered through the GlobalShortcuts portal on Wayland and through the Tauri global-shortcut plugin on X11. For now it only opens the microphone while the key is held; the wake word is still needed.
- The setting is stored per device, not per account.
- Always listening as a switch that is off until a person turns it on, and on only while the computer is unlocked, with the lock check (decision 1544: logind `LockedHint`, polled every 500 ms; a lock state that cannot be read counts as locked). Only the passcode rule for computers with several accounts is still a "Reading" to confirm.
- Switching the microphone of "Desktop voice" on and off through the listening switch and push-to-talk.
- A small wiring pull request to S4's `src-tauri` for the app's start-up.
- The screen for the setting is designed and built by this package, as a further pull request. It is a page in the Voice group of the desktop settings. The three app commands of the setting are called by that screen, and there is no interim way to switch listening on.

Owns: `apps/client/src-tauri/src/listening`.

Needs: S4 Desktop shell, Desktop voice.

Done when: On the desktop app with a test server, with push-to-talk held or always listening switched on, recorded speech with the wake word gets the assistant's reply on the speaker; with both off, or the computer locked, no audio leaves the device; and the setting survives a restart. In the running app, the setting can be switched on and the key chosen on that screen.

Design: [desktop](design/technical/clients/desktop.md), [voice](design/technical/voice/README.md).

### Harness instructions

A building thread. The model's real instructions, in place of the fixed text of decision 1017 that the running server uses (`apps/server/src/conversation/turn.rs`) (decision 1205).

- The model's instructions as the harness core design describes, with the assistant's personality and purpose from its record (decision 1021).
- Kept the same at the start of every turn, so the provider can cache them.
- A small pull request to S3's `apps/server/src/conversation` to use them.

Owns: `apps/server/src/harness` (the instructions only).

Needs: S3 AI and tools, Assistant voice and character.

Done when: In a test against the real server, a turn's instructions follow the harness core design and carry the assistant's personality and purpose, and the fixed stand-in text is gone.

Design: [harness core](design/technical/harness/core.md), [assistants](design/technical/voice/assistants.md).

### Speaker messages

A building thread. A backend package: Speaker match is server-side only, and no message tells a household device who was recognised or carries a wrong-match report back (`crates/protocol/src/voice.rs` has none; `VoiceMatchReport` is only a notification kind).

- The message that tells a household device, for the current turn, the recognised person's name, photo and accent, or that the speaker is a guest, for the chip and the Guest chip of the tablet design.
- The wrong-match report a person sends with a touch on the chip, stored by Voices kept with its snippet: the whole utterance that was matched (decision 1532).
- In a file of its own (`crates/protocol/src/speaker.rs`); the handling in the enrolment module, through a small pull request there, since Speaker match and Voices kept own it.

- The wrong-match report reaches the server through the connection's dispatch, added by a small wiring pull request of its own, which rebases on whichever dispatch change landed first.

Owns: `crates/protocol/src/speaker.rs`, `apps/server/src/enrolment` (the speaker messages only), `apps/server/src/connection` (the speaker dispatch only).

Needs: Speaker match, Voices kept, Voice parts wired with their stores, Voice wired in the server, Admin backend.

Done when: In a test against the real server, a stand-in voice matched to an enrolled person makes a test household device get that person's name and photo, an unknown voice makes it get the guest state, and a wrong-match report from the device is stored with its snippet. The voice is stand-in sound frames with a matcher written in the test; real recorded speech is tested in M2 The joined voice path.

Design: [speaker-identification](design/technical/voice/speaker-identification.md), [household-tablet](design/technical/clients/household-tablet.md), [tablet](design/visual/tablet.md).

### Design: voice enrolment screens

A design thread (decision 1628). Runs beside the building threads.

- The screens where a person enrols their voice: recording the wake words of the assistants they use, reading the five sentences, and deleting their voice, on the desktop app and the phone app.
- The open visual questions of these screens.

Needs: Speaker match.

Done when: Each screen is approved from a preview.

Design: [speaker-identification](design/technical/voice/speaker-identification.md), [voice-enrolment](design/visual/voice-enrolment.md), [components](design/visual/components.md), [desktop](design/visual/desktop.md), [phone](design/visual/phone.md).

### M2 The joined voice path

A building thread.

- The real voice, figure and feature parts swapped in for the fakes.
- One test that runs them together, with recorded speech.
- What does not fit is fixed, or filed as a GitHub issue.

Owns: `apps/server/tests/joined_voice`.

Needs: M1 The joined path, Voice loop, Summoning, Wake word, Speaker match, Echo cancelling, Figure driven by the server, Notifications and routing, Timers and reminders, Lists, Voices kept, Assistant voice and character, Voice parts wired with their stores, Voice wired in the server, Desktop voice, Desktop listening setting.

Done when: On the desktop client with a test server, a recorded voice says the wake word, is recognised, sets a timer and adds a list item; the figure answers, "stop" interrupts it, the timer rings and the item shows on a second device.

Design: [implementation-plan](implementation-plan.md), [voice](design/technical/voice/README.md).

### M2 The joined screens

A building thread. M2 The joined voice path joins the voice only; this joins the screens and the admin panel of milestone 2 on the real server.

- The real server behind the desktop app's shared screens and the admin pages, with no mock.
- One test that runs them together, from an empty database.
- What does not fit is fixed, or filed as a GitHub issue.

Owns: `apps/server/tests/joined_screens`.

Needs: M1 The joined path, Shared screens in the desktop app, Shared screens: lists and timers, A2UI renderer and bundled layouts, Admin panel on the real server, Admin pages: people and devices, Admin pages: assistants, AI and speech, Admin pages: logs, Admin pages: features, Admin pages: a member's own things, Admin pages: vault, Timer and list messages, Timers follow-up, Admin backend, Admin logs backend, Notifications wired in the server, Call messages, Figure files to devices, Layout messages, Desktop set-up on the real server, Shared screens on the phone, Launcher, Harness instructions, Voice wired in the server, Desktop voice.

Done when: On the desktop app, the phone on the emulator and the admin panel with a test server started on an empty database: the desktop finds the server over mDNS and pairs; an admin adds an assistant in the panel, gives it a module and assigns it, and the desktop shows it with its own figure; a notification sent with the module's tool shows on the Overview, as a card and in the launcher, and is answered; a typed turn in Chat gets its reply; a list item and a timer made on their screens show on the phone and the timer rings and is snoozed; a setting changed in the desktop's settings view shows in the audit log on the logs page; and no fake, mock or fixture is constructed by a shipped program outside tests, stories and the demo, checked against every row of milestone 2 in [the fake inventory](#the-fake-inventory).

Design: [implementation-plan](implementation-plan.md), [web-admin](design/technical/clients/web-admin.md), [desktop](design/technical/clients/desktop.md).

### Early hardware check

Needs the owner.

- One local voice turn on a small ARM computer, when one is available, with the ARM64 build from CI.
- One wake with the screen off, and one interruption, on a real Android phone.
- The time from the end of speech to the first sound, noted against the speed target.
- "Stop" said once while the assistant speaks, on the tablet or phone and on the desktop.

Needs: M2 The joined voice path, Android voice service.

Done when: You have confirmed both runs, and the times are noted.

Design: [voice](design/technical/voice/README.md#speed-targets), [mobile](design/technical/clients/mobile.md).

## Stage 5: Milestone 3: the rest of the first release

25 threads, one of them research. Ends when: every piece in the first release table works, joined on the real server.

### Web app 1: one address for the household

A building thread. Slice 1 of [the web app plan](https://artifact.wijma.cloud/page/uqvy0o27), which keeps the state of these slices in place of the Heem Build Plan.

- The first set-up asks for the household's address. It suggests the number address of now, with the advice to keep it fixed, or takes a domain name the admin owns.
- It is kept as a household setting, and is fixed once the AI provider, the next step, is saved.
- The server serves a certificate for it at once, without a restart.
- The installed apps hear it too, next to the addresses they know.
- Two pull requests: the server part first, then the pane of the set-up.
- Not in it: changing the address later, which is [issue 907](https://github.com/ianwijma/virtual-assistant/issues/907), and the page at `/app`.

Owns: `crates/protocol/src/setup.rs`, `apps/server/src/bootstrap/addresses.rs`, `apps/server/src/connection/session.rs` (the household step only), and the household pane in `apps/web-admin/src/setup`.

Needs: Nothing. The design of the web app is merged.

Done when: A new server has one chosen address, and its certificate is valid for it during the set-up and after a restart.

Design: [networking](design/technical/server/networking.md#the-households-address).

### Web app 3: the app's screens run without Tauri

A building thread. Slice 3 of [the web app plan](https://artifact.wijma.cloud/page/uqvy0o27), which keeps the state of these slices in place of the Heem Build Plan.

- What a device offers (its settings, full screen, opening a link, the search for a server) goes behind one interface. The installed app fills it in with Tauri.
- The frame of the app (the menu, the pages and the set-up) moves to where the installed app and the web app can both use it.
- Two pull requests: the interface first, then the move.
- Not in it: what one feature still needs from Tauri, such as recording a voice, which moves in the slice of that feature. Nothing looks or behaves differently.

Owns: `apps/client/src`, `packages/app-frame`.

Needs: Nothing. The design of the web app is merged.

Done when: The installed app works as before, and its frame and set-up no longer import Tauri.

Design: [clients](design/technical/clients/README.md), [the bridge](design/technical/clients/bridge.md), [web app](design/technical/clients/web-voice.md).

### Web app 5: a page at /app

A building thread. Slice 5 of [the web app plan](https://artifact.wijma.cloud/page/uqvy0o27), which keeps the state of these slices in place of the Heem Build Plan.

- `apps/web-voice` becomes a real page that starts the Rust core in the browser.
- The server serves it at `/app`. Other addresses are sent on to the household's address, except the Tailscale address.
- It keeps its own sign-in and storage, apart from the admin panel.
- The certificate page and the admin panel ("Open web app") lead to it. Opened at the Tailscale address, those links stay there.
- The server package holds it, and an update or a step back brings the right version.
- Three pull requests: the server first, then the page with its links and the package, then the new look of the certificate page.
- Not in it: signing in on the page, which is slice 6, and the service worker.

Owns: `apps/web-voice`, `apps/server/src/bootstrap/web_app.rs` and the certificate page, `packaging/server`, and the jobs in `.github/workflows` that build and check the server package.

Needs: Web app 1.

Done when: On an installed server, the link in the admin panel opens an empty page at `/app` that is connected to the server. After an update and a step back, the page is the one that belongs to the running server.

Design: [web app](design/technical/clients/web-voice.md#where-it-opens), [networking](design/technical/server/networking.md#the-households-address).

### Web app 6: set up in the browser

A building thread. Slice 6 of [the web app plan](https://artifact.wijma.cloud/page/uqvy0o27), which keeps the state of these slices in place of the Heem Build Plan.

- The choice screen: personal or household, without a search for the server.
- Personal: a code by email or from an admin, or Google. A note explains a shared computer.
- Household: wait for an admin, also after a restart, or type an invite.
- The page runs on the saved copy, which keeps the sign-in and the choice.
- One tab works at a time, for each address. Another tab offers "Use here", also when the browser paused the first one, and without home. The server ends the old connection first.
- Until the first set-up of the server is finished, the page only leads to the admin panel, and the server signs in no web app.
- Reset, sign out, and hiding the copy when home removed the device.
- Set-up and reset end only when the browser really saved or cleared the copy. Otherwise: "Try again". A damaged copy can be reset.
- Several pull requests: the server, the switch to the saved copy, the set-up, one tab at a time, then reset.
- Not in it: recording a voice (slice 10), and the app's own screens (slice 7). After the set-up there is only a simple first screen.

Owns: `apps/web-voice`, the web app's side of `crates/bridge-wasm` and `packages/bridge`. It also changes `packages/app-frame/src/setup`, `crates/device-store`, `crates/device-copy` and `apps/server/src/connection`.

Needs: The server knows a web app, Web app 3, A saved copy in the browser, Web app 5.

Done when: A browser is set up in either form, is still set up after a restart, and can be reset, also without home.

Design: [web app](design/technical/clients/web-voice.md#personal-or-household), [pairing](design/technical/server/pairing.md#the-web-app), [Google sign-in](design/technical/server/google-sign-in.md), [settings](design/technical/server/settings.md#reset).

### Web app 7: the personal app

A building thread. Slice 7 of [the web app plan](https://artifact.wijma.cloud/page/uqvy0o27), which keeps the state of these slices in place of the Heem Build Plan.

- Overview, Timeline, lists, timers and settings in the browser, on the app's own frame and the shared screens.
- Chatting by typing.
- The phone's menu of all areas, and copy and paste by touch.
- The links to the admin panel, About you and Help, with the phone's one-time sign-in link.
- The forms for a bug or a suggestion.
- The layout follows the width of the window. Settings that need the installed app are left out.
- Each page has an address of its own under `/app`, which the server answers with the page.
- Several pull requests: the server first, then the app's screens, then their addresses and links.
- Not in it: notifications (slice 8), voice (slices 9 and 10), the household screen (slice 11), a ringing timer (slice 12) and opening without home (slice 13).

Owns: `apps/web-voice`, without its sound. It also changes `packages/app-frame`, `packages/screens` and `apps/server/src/bootstrap/web_app.rs`.

Needs: Web app 6.

Done when: A person does in the browser what they do in the phone app, by touch and by typing.

Design: [web app](design/technical/clients/web-voice.md), [phone and tablet app](design/technical/clients/mobile.md), [the look of the phone app](design/visual/phone.md), [feedback](design/technical/server/feedback.md).

### Web app 8: notifications while it is open

A building thread. Slice 8 of [the web app plan](https://artifact.wijma.cloud/page/uqvy0o27), which keeps the state of these slices in place of the Heem Build Plan.

- A notification that no rule matches goes to the person's phone, and now also to each personal web app of theirs that is open. A household one goes to those of the admins.
- What went elsewhere while a web app was closed is in its list when it opens, without an alert.
- The same list, cards and actions as in the app.
- The browser's own notifications on a personal page, with title and text, while the page is open but not in view. A card in the Overview switches them on, and a switch in Settings turns them off.
- They go away when they are settled, and all of them at a sign-out, a reset or when home removed the browser.
- A touch opens the same as a touch on the row. A report opens its review in the admin panel.
- They are shown through a small service worker for `/app` only, which leaves room for push and for keeping the page itself.
- Several pull requests: the server first, then the page.
- Not in it: a closed page. Push is a part of its own in [the plan for iPhone and iPad](web-app-iphone-plan.md#push-from-the-server). Nor the household's screen (slice 11), nor opening without home (slice 13).

Owns: the notifications and the service worker in `apps/web-voice`. It also changes `crates/core/src/notifications`, `apps/server/src/bootstrap/notifications.rs`, `packages/app-frame` and one line in `apps/web-admin`.

Needs: Web app 7.

Done when: A notification reaches a person who has the page open, also when they look at another tab, and what they do with it shows on their other devices.

Design: [web app](design/technical/clients/web-voice.md#notifications), [notifications and routing](design/technical/server/notifications-and-routing.md#routing).

### Web app 9: sound in the browser

A building thread. Slice 9 of [the web app plan](https://artifact.wijma.cloud/page/uqvy0o27), which keeps the state of these slices in place of the Heem Build Plan.

- First, on its own: the core in the browser pings home, so the page notices within 45 seconds that home went away (issue 977).
- The microphone goes to the server in the same small frames as from the desktop. The assistant's voice plays in the page, which tells the server how much of it was heard.
- Voice starts with a touch. A page that is not visible lets go of the microphone. A call then stays open, as if muted, for as long as the browser keeps the connection.
- On an iPhone and an iPad the microphone is opened once and kept while the page is visible, so that iOS asks as rarely as it can. When a phone call takes the microphone, the page takes it back afterwards. Nothing of this was tried on an iPhone yet.
- On a personal page every voice counts as the owner's (decision 2587). A household page checks who speaks.
- Clear words when there is no trusted certificate, no microphone or no sound. Typing keeps working.
- Several pull requests: the ping, whose voice counts, then the sound.
- Not in it: the call screen, the figure, recording a voice and the switch for the wake word (slice 10). The server finds the wake word, as for the desktop.

Owns: the voice in `apps/web-voice`, and the web app's side of `packages/bridge` and `crates/bridge-wasm`. It also changes `apps/server/src/bootstrap/voice_session.rs`, `crates/bridge` and `apps/client/src-tauri/src/voice`.

Needs: Web app 6.

Done when: A test page has a spoken conversation with the real server, and recovers after the microphone was refused. The test page is not in the released web app.

Design: [web app](design/technical/clients/web-voice.md#voice-and-chat), [summoning](design/technical/voice/summoning.md), [wake word](design/technical/voice/wake-word.md), [protocol](design/technical/server/protocol.md#playback-position-and-stopping-speech).

### Web app 10: the call, with the figure

A building thread. Slice 10 of [the web app plan](https://artifact.wijma.cloud/page/uqvy0o27), which keeps the state of these slices in place of the Heem Build Plan.

- The call screen with Mute, Chat and End, which folds into the chat. On a wide window the call is the stage.
- The words under the figure follow the speech. A typed message gets a silent answer.
- A bar says why talking does not work, with one button.
- The moving figure, drawn in the browser, with a still picture where that fails.
- Recording a voice, in the set-up and in the settings.
- A personal page hears the wake word while it is visible, when the person switched that on. Listening on after an answer is off at first.
- Several pull requests: the call, the figure, recording a voice, then the wake word.
- Not in it: the household screen (slice 11), and the speed on an old tablet (slice 14). Nothing of this was tried on an iPhone yet.

Owns: `apps/web-voice`, without its notifications and service worker (slice 8), and `packages/figure-view`. It also changes `packages/app-frame`, `packages/screens`, `packages/bridge`, `crates/bridge-wasm`, `crates/bridge`, `crates/device-store` and `figures`.

Needs: Web app 7, Web app 9.

Done when: A person holds a call in the browser, as on the phone.

Design: [web app](design/technical/clients/web-voice.md#voice-and-chat), [its look](design/visual/voice-page.md), [talking screens](design/visual/talking-screens.md), [rendering](design/technical/figure/rendering.md), [voice enrolment screens](design/visual/voice-enrolment.md), [wake word](design/technical/voice/wake-word.md).

### Web app 11: the household screen

A building thread. Slice 11 of [the web app plan](https://artifact.wijma.cloud/page/uqvy0o27), which keeps the state of these slices in place of the Heem Build Plan.

- The idle screen of the household tablet in a browser: clock, wallpaper, glance bars and figure.
- Talking, the household's lists and timers, and shared notifications. They say no more than on the household tablet.
- It hears the wake word while the page is visible, and checks who speaks.
- It asks the browser to keep the screen on.
- Its settings are reached as on the household tablet. What a browser cannot do, such as brightness, is left out.
- Two measurements, written down: several listening pages on a small server, and the figure. The figure on a real tablet of about four years old is measured in slice 14 (decision 2750), so here it is a rough number from a slowed-down browser.
- Several pull requests: the server part, the screen, listening and the screen that stays on, then the measurements.
- Not in it: ringing (slice 12), opening without home (slice 13), and kiosk mode, since a browser cannot lock itself. It is also to be tried on an iPad, on the Home Screen, which waits for the part "Heem on the Home Screen".

Owns: the household page in `apps/web-voice`. It also changes `packages/app-frame`, `packages/screens`, `packages/bridge` and `apps/server/src/connection`.

Needs: Web app 8, Web app 10.

Done when: A browser in a room works like the household tablet, and both measurements are written down.

Design: [web app](design/technical/clients/web-voice.md), [its look](design/visual/voice-page.md), [household tablet](design/technical/clients/household-tablet.md), [its look](design/visual/tablet.md), [the web app on iPhone and iPad](web-app-iphone-plan.md).

### Web app 12: timers that ring

A building thread. Slice 12 of [the web app plan](https://artifact.wijma.cloud/page/uqvy0o27), which keeps the state of these slices in place of the Heem Build Plan.

- An open page of either form rings from its saved copy, also when it lost home.
- It tells the server that it rang only once the sound plays.
- When the server hears nothing within 10 seconds, the setter's phone rings. The other household devices ring when the setter has no phone or was not recognised.
- When no device can ring, the page shows it as missed, and rings once when it can make a sound again.
- A web app that comes back as another form does not count as holding its own timers ([issue 950](https://github.com/ianwijma/virtual-assistant/issues/950)).
- The installed apps ring as before.
- Several pull requests: the server's rule, the core, then the page.
- Not in it: ringing on a closed page, its notification (decision 2631, in [the iPhone plan](web-app-iphone-plan.md)), and opening without home (slice 13).

Owns: `apps/server/src/timers`, `crates/core/src/timers` and the ringing in `apps/web-voice`. It also changes `crates/device-copy`, `crates/bridge-wasm` and `packages/app-frame`.

Needs: Web app 11.

Done when: With sound blocked on an open page, another device rings after 10 seconds. With no other device, the page shows it as missed. A daily alarm still rings the next day.

Design: [timers](design/technical/server/timers.md), [web app](design/technical/clients/web-voice.md).

### Web app 13: it opens and works without home

A building thread. Slice 13 of [the web app plan](https://artifact.wijma.cloud/page/uqvy0o27), which keeps the state of these slices in place of the Heem Build Plan.

- The service worker of slice 8 also keeps the page itself, for `/app` only, so it opens without the server.
- It says when it is ready to work without home, and how old the copy is.
- It shows what waits and what was refused, as in the app.
- The page asks which version the server has before it sends anything.
- When the server has a newer page, it offers to load that as a whole. What waits is kept.
- When the server is the older one, the page goes on with its copy and holds its changes until home is ready again.
- When the browser deleted the copy, the set-up starts again.
- A wrong or broken kept page never locks a browser: a new version replaces the old one as a whole, and a broken cache falls back to home.
- Several pull requests: the server's version and the core, keeping the page, then what the person sees.
- Not in it: the assistant and voice, which need home, and push and "Heem on the Home Screen", in [the iPhone plan](web-app-iphone-plan.md). Safari may delete the copy after 7 days of use without a visit to the page.

Owns: the service worker and the kept page in `apps/web-voice`. It also changes `apps/server/src/bootstrap`, `crates/bridge`, `crates/bridge-wasm`, `crates/protocol`, `packages/app-frame` and `packages/screens`.

Needs: Web app 12.

Done when: With the server off, both forms open. A person adds to a list and a timer rings. The change arrives when the server is back.

Design: [web app](design/technical/clients/web-voice.md), [data and sync](design/technical/server/data-and-sync.md), [protocol](design/technical/server/protocol.md#versions).

### Web app 14: tested as a whole and released

A building thread. Slice 14 of [the web app plan](https://artifact.wijma.cloud/page/uqvy0o27), which keeps the state of these slices in place of the Heem Build Plan.

- One browser test for each form, on the packaged server: set up, chat, go offline, come back.
- The check of the package also reads the service worker's list: every file in it is served as it was built.
- A try by the owner on real devices, at home and at the Tailscale address, from a short list of steps. It also measures the figure on an older tablet (decision 2750).
- The web app's part of the install guide: the certificate, the Tailscale address, and what works without home.
- A fault of the web app that the try finds is fixed in this thread. Anything else becomes an issue.
- It does not wait for [the iPhone plan](web-app-iphone-plan.md) (decision 2811).
- Not in it: making a release, the rest of the install guide, the public domain ([issue 905](https://github.com/ianwijma/virtual-assistant/issues/905)) and moving to a new address ([issue 907](https://github.com/ianwijma/virtual-assistant/issues/907)).

Owns: `packages/bridge/e2e/package` and `docs/install-web-app.md`. It also changes `packaging/server`, `.github/workflows/server.yml` and the helpers of the browser tests.

Needs: Web app 13. For the try: a release candidate on the owner's test server.

Done when: The tests pass on the package of a release candidate, the guide part is merged, and the owner has tried the web app on real devices or said that it can close without that.

Design: [web app](design/technical/clients/web-voice.md), [networking](design/technical/server/networking.md), [implementation plan](implementation-plan.md).

### Clipboard

A building thread.

- History kept on the device and the server.
- Search, pins and sending to another device.
- Cleaning copied HTML.
- Images and files, with their own transfer path, and the history limit sent to the devices.
- Detecting password-manager copies and recording the source application on the desktop.
- The assistant's tool that searches the clipboard, asking first through Approvals.
- The launcher's other actions (pin, send to a device, delete, open, save to a file, copy as plain text) and the notice when an item is sent to the desktop.
- History and pins are stored in a database table (suggested: `clipboard_items`) with a full-text index (FTS5, trigram); the retention limit is a setting. The device's own index is kept in the device store (Device store).
- The thread supplies the admin messages of its page and does not touch `apps/web-admin/src/pages/features`: Admin pages: features of milestone 3 replaces the page's fake with them.

- Its protocol messages in a file of their own (`crates/protocol/src/clipboard.rs`), with the admin messages the clipboard page of Admin pages: features of milestone 3 needs: the retention setting and how much history is kept. Handed their messages by the connection through a small wiring pull request of its own, which rebases on whichever dispatch change landed first.
- The desktop side (decision 1614): watching the clipboard on X11, on Wayland through the data-control protocol, and on GNOME through our extension. The GNOME extension's part is a small pull request in Linux glue's folder (`apps/client/gnome-extension`). The Android behaviour of the clipboard is built by the phone app's packages (decision 1598), not here.

Owns: `crates/core/src/clipboard`, `apps/server/src/clipboard`, `apps/client/src/clipboard`, the clipboard files in `apps/client/src-tauri/src` (`clipboard_watch.rs` and the files beside it), `crates/protocol/src/clipboard.rs`, `apps/server/src/connection` (the clipboard dispatch only).

Needs: S1 Storage and sync, Approvals, Launcher, Device store, Admin backend; the Wayland and GNOME watching also needs Linux glue.

Done when: In a test, something copied on one fake device is found by search, pinned and sent to another; copied HTML is cleaned; in the launcher with a test server the history shows and an item is pasted; and text copied in another application under X11 and under one Wayland desktop shows in the history.

Design: [clipboard](design/technical/server/clipboard.md).

### New-email notifications

A building thread.

- Watching a mailbox over IMAP with an app password.
- Three levels of notification and copying a code.
- A reply sent over SMTP only after it is read back and approved.
- A turn that has read an email is marked; from then on a tool that sends a message, spends money or touches security needs an approval.
- The assistant's tools `email_read` and `email_search`: search the kept emails first, and the inbox at the mail provider only when nothing is found there (decision 1698).
- The household model for background work, server part: its own table, the admin messages to set, clear and read it, and its use for email summaries and login codes. Until it is set, no email text goes to an AI (decision 1710). Admin pages: features of milestone 3 builds its control.
- A real Copy code button in the desktop app, which asks the server for the code of a new-email notification and writes it to the device's clipboard (decision 1708). It is built after the server part, by another worker of this package. Built: the notification's `has_login_code` mark (table `notification_login_code_marks`, cleared for a household device), the device message `clipboard.device_write_secret` that writes the code with the password manager's hint and outside every clipboard history, and the small primary Copy code on the email's row in the Overview, with the tick after a copy. The rest of the email card (Reply, the sheet and its actions) and the composed A2UI card stay with Cards an assistant composes.
- The text of each new email is stored in a database table (suggested: `emails`) and removed after the kept period, a week by default. The account credential is in the vault. That a turn read an email is stored with the conversation entry.
- The thread supplies the admin messages of its page and does not touch `apps/web-admin/src/pages/features`: Admin pages: features of milestone 3 replaces the page's fake with them, and adds the control for the household model.
- Every device confirms the notifications it received, for every notification, not only email; the server keeps the unconfirmed ones in a table and sends them again when the device connects (decision 1717). Changes and removals are confirmed the same way (decision 1718).
- Built as a stack of pull requests, merged in order: the turn mark in the gateway (#460), the email service with its tools and tables (#457), its wiring into the server (#458), devices confirming deliveries (#465), changes and removals (#476), Copy code in the desktop app (#466), and the approval view (#467).
- The approval view for a tool without a read-back of its own: label and value rows instead of raw JSON, sent as separate fields, drawn in the desktop launcher and kept as the shared component `ApprovalView` in `packages/ui` (decisions 1730 to 1732).

- The admin messages the email page of Admin pages: features of milestone 3 needs: the mailboxes watched, their notification level and the kept period, set and read, with the account credential going to the vault and never sent back. In a file of their own (`crates/protocol/src/email.rs`), handed their messages by the connection through a small wiring pull request of its own, which rebases on whichever dispatch change landed first.

Owns: `apps/server/src/email`, `crates/protocol/src/email.rs`, `apps/server/src/connection` (the email dispatch only).

Needs: Notifications and routing, S3 AI and tools, Approvals, Admin backend.

Done when: With a test mail server, a new email arrives as a notification at the chosen level, a login code is copied, and a reply is sent over SMTP only after its approval; and an admin's test client sets up a mailbox and reads its settings back without its credential.

Design: [email](design/technical/server/email.md), [approvals](design/technical/server/approvals.md).

### Wallpapers

A building thread.

- Galleries and upload; the picture is kept as uploaded (decision 1687, [wallpapers](design/technical/server/wallpapers.md)).
- Assigning a wallpaper to a device or all household devices.
- Each picture records the person who added it. A member may add pictures where the gallery allows it and remove only their own; galleries and other people's pictures are the admin's, and the handler refuses the rest (decision 1537).
- Galleries, pictures and assignments are stored in the database (suggested: `wallpaper_galleries` and `wallpaper_pictures`, assignments as settings); the pictures are files in the data folder.
- The thread supplies the admin messages of its page and does not touch `apps/web-admin/src/pages/features`: Admin pages: features of milestone 3 replaces the page's fake with them.

- Its protocol messages in a file of their own (`crates/protocol/src/wallpapers.rs`): the upload, the galleries and their pictures, and the assignment, which the wallpaper page of Admin pages: features of milestone 3 uses, and the wallpaper a device is sent. Handed their messages by the connection through a small wiring pull request of its own, which rebases on whichever dispatch change landed first.

Owns: `crates/core/src/wallpapers`, `apps/server/src/wallpapers`, `crates/protocol/src/wallpapers.rs`, `apps/server/src/connection` (the wallpapers dispatch only).

Needs: Settings and audit log, Admin backend.

Done when: A picture uploaded by a test client is kept as uploaded (following the reading on wallpaper pictures in the open questions), an admin's test client lists the galleries and assigns one, and a test device assigned to its gallery receives it and changes it at the gallery's interval.

Design: [wallpapers](design/technical/server/wallpapers.md).

### Glance bars

A building thread.

- The server picks at most three bars for an idle tablet.
- The bars are worked out, not stored; the tablet's choice is a device setting.

- The message that carries the picked bars to the tablet, in a file of its own (`crates/protocol/src/glance.rs`), sent when the bars change.

Owns: `apps/server/src/glance`, `crates/protocol/src/glance.rs`.

Needs: Timers and reminders, Notifications and routing, Lists, Timer and list messages.

Done when: For a test tablet client that is idle with an alarm set, the server picks at most three bars and sends them, and the next alarm is one of them.

Design: [glance-bars](design/technical/server/glance-bars.md).

### Device control

A building thread.

- The module with which an assistant acts on a device.
- Window control on the Linux desktop.
- The message that carries a command such as "open the settings" from the server to one device, in a file of its own (`crates/protocol/src/device_control.rs`), sent through the connection by a small wiring pull request of its own, which rebases on whichever dispatch change landed first. The protocol has no such message today.
- A later step: window control on Wayland and GNOME (decision 1796).

Owns: `crates/modules/src/device`, `apps/client/src-tauri/src/windows`, `crates/protocol/src/device_control.rs`, `apps/server/src/connection` (the device control dispatch only).

Needs: S3 AI and tools, S4 Desktop shell, Voice wired in the server, Desktop voice.

Done when: Against the real server, through the module's tool, only the desktop app that was spoken to receives "open the settings" and opens its settings; a second paired device receives nothing.

Design: [modules](design/technical/modules/README.md), [desktop](design/technical/clients/desktop.md).

### Household tablet

A building thread.

- Kiosk mode.
- The idle screen with the clock, the shelf and the figure.
- Dark by light or by hours, and the comfort settings. The comfort settings are device settings, stored by Settings.
- The wallpaper assigned to the tablet (Wallpapers), the assistant's own figure moved by the server, waking by its wake word through the Android voice service, the chip of the recognised person, the Guest chip and the wrong-match touch (Speaker messages).

Owns: `packages/app-frame/src/tablet`, `packages/screens/src/idle`.

Needs: Android shell, Android voice service, Shared screens: overview and timeline, Shared screens: assistant, call and chat, Shared screens in the desktop app, S7 Figure, Figure driven by the server, Reply tags and character state, Figure files to devices, Settings and audit log, Glance bars, Wallpapers, Voice parts wired with their stores, Speaker messages.

Done when: On the emulator at tablet size with a test server, kiosk mode holds, the idle screen shows the clock, the shelf with the glance bars the server picked, the assigned wallpaper and the assistant's figure, and it turns dark by the hours set in its comfort settings; a recorded wake word starts a turn, the recognised person's chip or the Guest chip shows, and a touch on the chip files a wrong-match report.

Design: [household-tablet](design/technical/clients/household-tablet.md), [tablet](design/visual/tablet.md).

### Linux glue

A building thread.

- The tray and the global shortcut on X11 and Wayland.
- The GNOME extension.
- The crate that blurs the desktop behind a window.
- Capturing a notification from a Linux application, and carrying out its source actions.
- A follow-up step, after the first pull request: the source application of a copy on Wayland and GNOME (decisions 1603 and 1796).
- On KDE Plasma nothing is captured for now (decision 1798).

Owns: `apps/client/src-tauri/src/linux`, `apps/client/gnome-extension`, the blur crate in `crates/` under its own name.

Needs: S4 Desktop shell.

Done when: In test desktop sessions, the global shortcut reaches the app under GNOME, KDE and one more desktop; a notification sent with `notify-send` is captured and forwarded to a fake server, and an action sent back reaches its source.

Design: [desktop](design/technical/clients/desktop.md), [notifications-and-routing](design/technical/server/notifications-and-routing.md).

### Cards an assistant composes

A building thread.

- Checking and compiling A2UI while the model writes.
- The rest of the catalogue: notification card, email card, approval prompt, device and person pickers, settings fields, feedback preview, media player. The email card's Copy code button is built in New-email notifications (decision 1708), on the Overview row (`packages/app-frame/src/notifications/CopyCodeButton.tsx`); this package uses it, and draws the rest of the email card: Reply on the row, the sheet with its actions and Open in mail. The large form is built later, as an item of its own. The approval prompt uses the approval view built in New-email notifications (`ApprovalView` in `packages/ui`, decisions 1730 to 1732).
- Sending what a person enters back to the assistant.
- Timer, alarm, reminder, checklist and note cards are offered to an assistant and point at the real timer or list by its id.
- The small playing row outside Chat: the media player's compact row with the title, the time left, Next and Pause (decisions 2055 and 2057).
- Its protocol and server side first, in a file of its own (`crates/protocol/src/a2ui.rs`): the message that carries a composed card in a conversation, and the message that returns what a person enters, handled in `apps/server/src/a2ui`. The front end of the cards follows once that is merged, by the backend-first rule.
- The media player's front end, playing what Media sources serves (decision 1207). For a YouTube item the card holds YouTube's own embedded player, kept visible and not covered or restyled (decision 1524).

Owns: `apps/server/src/a2ui`, `packages/ui/src/a2ui/cards`, `crates/protocol/src/a2ui.rs`.

Needs: S3 AI and tools, A2UI renderer and bundled layouts, Shared screens in the desktop app, New-email notifications, Feedback, Approvals, Media sources, Research: a2ui-express, Design: the four cards.

Done when: From a recorded model reply, the server checks and compiles a card while it streams, the desktop app draws it in Chat, and what a person enters in it comes back to the assistant; and a media player card plays a track from a self-hosted source of Media sources, and plays a YouTube item in YouTube's own visible player.

Design: [a2ui](design/technical/a2ui.md), [components](design/visual/components.md), [email](design/technical/server/email.md), [approvals](design/technical/server/approvals.md), [feedback](design/technical/server/feedback.md), [open-questions](open-questions.md).

### Research: media sources

A research thread. The back end of the media player starts with research (decisions 1207 and 1208).

- Done on 12 December 2026.
- How music reaches the media player from self-hosted media servers (Plex, Jellyfin, and open-source self-hostable music servers), from YouTube and from Spotify. Which can be integrated, and through which interface.
- Whether each one's terms and licence allow GPLv3 and hardware that is sold. A platform whose terms forbid it is a finding for the owner, by the research rules; it is not dropped quietly.
- Other platforms are out of scope: they come after the first release (decision 1613).
- A report, mostly visual, ending with a recommendation; the choice is put to the owner.

Needs: Nothing.

Done when: The owner has chosen which sources Media sources builds, and the choice is in the a2ui design.

Design: [a2ui](design/technical/a2ui.md), [licensing-and-hardware](design/technical/licensing-and-hardware.md).

### Media sources

A building thread. The back end of the media player (decisions 1207 and 1208).

- The integrations the owner chose (decisions 1522 to 1526), in the first release: OpenSubsonic and Jellyfin by plain HTTP, and YouTube by the official search API plus its embedded player, video only, with the install owner's own Google API key. Plex and Spotify are not in the first release. An admin connects a media server or an account, its credential goes to the vault, and an assistant can find and play its music. For the servers, the Heem server adds the login to the stream and passes it on.
- The messages that search, browse (albums and artists, decision 1889) and stream a source's tracks to a device, in a file of their own (`crates/protocol/src/media.rs`), handled in `apps/server/src/media` and handed their messages by the connection through a small wiring pull request of its own, which rebases on whichever dispatch change landed first.
- The tool with which an assistant finds music: tracks, and albums with their tracks (decision 1886). It returns the found tracks; the package "Cards an assistant composes" puts them in a media player card (decision 1888).

Owns: `crates/protocol/src/media.rs`, `apps/server/src/media`, `crates/modules/src/media`, `apps/server/src/connection` (the media dispatch only).

Needs: Research: media sources, Admin backend, S3 AI and tools.

Done when: Against a test instance or test account of each source the owner chose (an OpenSubsonic server, a Jellyfin server, and YouTube with a test API key), an admin's test client connects it, an assistant's tool finds a track, and for the two servers a test device streams it. For YouTube, with the install owner's key, the assistant's tool finds a video and returns its video id to the test client.

Design: [a2ui](design/technical/a2ui.md), [vault](design/technical/server/vault.md), [modules](design/technical/modules/README.md).

### Live information

A building thread, from the owner's feedback on the first release candidates.

- The module `live_information` with the tools `web_search` and `weather`.
- The search goes to a SearXNG of the household, with a limit for a day that an admin can set. The weather comes from OpenWeather or MET Norway, as an admin chooses.
- The page "Live information" in the admin panel, with a test of each.
- The calendar comes later, in a package of its own. A navigation system of the household's own is a longer project after that.

Owns: `crates/protocol/src/live_information.rs`, `crates/core/src/ports/live_information.rs`, `crates/modules/src/live_information`, `apps/server/src/live_information`, `scripts/make-town-list.ts`, and the page in `apps/web-admin/src/pages/features`.

Needs: S3 AI and tools, Admin panel on the real server.

Done when: Against a real SearXNG and a real weather service, an admin sets both up from the page, and an assistant answers a question about opening hours and one about the weather, each with its source.

Design: [live information](design/technical/modules/live-information.md).

### Claude Code and Codex

A building thread.

- The two vendor tools as providers.
- Installing and signing in from the admin panel, on a page of its own.
- The backend is a new interface beside `AiProvider`, added first in a small pull request of its own.
- Throws a turn away in a running Claude Code. A prepared turn still starts at the real end of the turn until copy is built.
- The admin panel states Codex's warning at its sign-in.
- Updating a tool to the new fixed version, from its card on the page (decision 1805). Signing out and removing come later, in small pull requests of their own.
- Our tool server (MCP, a key per conversation), so the vendors' tools call our tools through it (decision 1801).
- Claude Code and Codex listed on the AI providers page, with fixed lists of models pinned with the tool version (decision 1809).
- An assistant's turn runs through the tool, with the conversation's vendor session kept in a table of the package's own, as stored state is.
- The types for Claude Code's protocol are written by us; those for Codex come from Codex's own crate at the tool's fixed version.
- Its admin messages first, in a file of their own (`crates/protocol/src/vendor_tools.rs`): each tool's state, installing the vendor's signed release, updating a tool to the new fixed version, and the sign-in steps, handled in `apps/server/src/vendor_tools` and handed their messages by the connection through a small wiring pull request of its own, which rebases on whichever dispatch change landed first. The page follows on those messages, by the backend-first rule.

Owns: `crates/ai/src/cli`, `apps/web-admin/src/pages/vendor-tools`, `crates/protocol/src/vendor_tools.rs`, `apps/server/src/vendor_tools`, `apps/server/src/connection` (the vendor tools dispatch only).

Needs: S3 AI and tools, Research: agent runtime, Admin backend, Admin panel on the real server.

Done when: An assistant runs a turn through each tool, signed in on the development machine, and the tool calls one of our tools through the tool server; and against the real server, an admin installs a tool, signs in to it and updates it from its page.

The owner has put off the turn through each real, signed-in tool until the tools are in use (decision 1817). The rest of "Done when" stands.

Design: [ai-providers](design/technical/server/ai-providers.md), [harness backends](design/technical/harness/backends.md).

### Cloud speech

A building thread.

- Deepgram for speech to text.
- ElevenLabs and Cartesia for the voice.
- Cartesia has retired `sonic-2`; use `sonic-3` or `sonic-latest`.
- The timings of both voices returned with the audio: the time of each character from ElevenLabs, the time of each word from Cartesia.
- The ElevenLabs referral link, marked as a referral link next to it once the address is a referral address (until then it goes to the ElevenLabs website; reading under To confirm), where the Speech page and the set-up suggest ElevenLabs (decision 1619). It follows after the first pull request, once Admin pages: assistants, AI and speech is merged, in two small pull requests of their own: one in the admin panel's Speech page, and one in the speech pane of the first-run set-up, in S6's folder (`apps/web-admin/src/setup`).

Owns: `crates/voice/src/cloud`, `apps/web-admin/src/pages/speech` (the referral link only), `apps/web-admin/src/setup` (the referral link only).

Needs: S8 Speech parts.

Done when: Through their interfaces, a recorded sentence is written down by Deepgram, and one sentence is spoken by ElevenLabs and by Cartesia, with the keys on the development machine; and the speech pane of the first-run set-up against the real server, and the Speech page on the panel's preview until the server lists cloud voices (decision 1833), show the ElevenLabs link, with its referral mark once the address is a referral address.

Design: [speech-to-text](design/technical/voice/speech-to-text.md), [text-to-speech](design/technical/voice/text-to-speech.md), [development-machine](development-machine.md).

### Tailscale

A building thread.

- Reaching the server away from home.
- The node state of an embedded Tailscale (keys, login) is kept in its own state folder inside the data folder; the vault holds only the auth key.
- The test client "outside the home network" is a client in a network of its own on the development machine (a container that joins the tailnet with the test key) that can reach the server only on the server's tailnet address. A test from a real outside network, such as a phone on mobile data, is not part of this package.

Owns: `crates/tailnet`.

Needs: S2 Server, identity and pairing.

Done when: A test client outside the home network reaches the server over the tailnet, and logs out afterwards.

Design: [networking](design/technical/server/networking.md), [development-machine](development-machine.md).

### Updates and backups

A building thread.

- Checking for a release and verifying its signature.
- A copy of the database before an update.
- The database copies are files in the data folder, and their list (date, version, size) is read from the folder, not stored. An ignored version is a setting.
- Rolling back the program and the database when the new version fails to start.
- The notice that an update is ready (decision 1618): a notification to every admin, through Notifications and routing, with the actions Accept and "Skip this version"; skipping sets the ignored version.
- Tested with a test signing key and two throwaway signed candidates. The real release key comes after the first release (decision 2163).
- The admin messages the backup page of Admin pages: features of milestone 3 needs: the list of database copies, and the removal settings of the copies, in a file of their own (`crates/protocol/src/update.rs`) with the update's own messages. Handed their messages by the connection through a small wiring pull request of its own, which rebases on whichever dispatch change landed first.

Owns: `apps/server/src/update`, `crates/protocol/src/update.rs`, `apps/server/src/connection` (the update dispatch only).

Needs: Set-up, S1 Storage and sync, Notifications and routing, Admin backend.

Done when: An admin's test client gets the notice that a candidate is ready, with Accept and "Skip this version", and skipping one makes the next candidate be announced; the server moves from one throwaway candidate to the next after an admin accepts through a test client; a candidate whose migration fails is rolled back to the previous program and database, and the admins are told; and an admin's test client lists the database copies, while a member's is refused.

Design: [server](design/technical/server/README.md).

### Models and notices

A building thread.

- The approved local speech model and voice, downloaded during the first set-up of the server, not bundled in the package.
- Their attribution, shown where they are downloaded and on the Licences screen.
- The About → Licences screen, generated at build time, with every model, voice, font, icon and crate.

Owns: `xtask/src/licences`, `packages/ui/src/about`, the model step in `.github/workflows`.

Needs: Set-up, C3 Tokens, assets and the UI base, S8 Speech parts.

Done when: A release candidate installed on a clean virtual machine runs local speech to text and text to speech with no network once the first set-up has downloaded the models. Its Licences screen lists each model and voice with its licence.

Design: [licensing-and-hardware](design/technical/licensing-and-hardware.md), [design-tokens](design/technical/design-tokens.md).

### Admin pages: features of milestone 3

A building thread. Follow-up to Admin pages: features, for the pages whose backend is a milestone 3 package.

- The wallpaper galleries.
- The backup overview of the copies made before updates, read from the list of database copies of Updates and backups.
- The email and clipboard pages.
- The control for the household model for background work, on the AI providers page, on the admin messages New-email notifications adds (decisions 1710, 2082 and 2083). The Email page shows the model with a button that leads there.
- The email and clipboard pages and that control are designed in this thread (decision 2080).
- Each page on the real server, on the admin messages its backend package adds: Wallpapers, Updates and backups, New-email notifications and Clipboard. This package writes no protocol or server code, except for the order of the pictures.
- The order of the pictures of a gallery, changed by dragging: the database change, the message, the device part and the page, in extra pull requests (decisions 2086, 2088 and 2089).

Owns: `apps/web-admin/src/pages/features`, after Admin pages: features is merged.

Needs: Admin pages: features, Wallpapers, Updates and backups, New-email notifications, Clipboard.

Done when: Against the real server, the wallpaper, backup, email and clipboard pages each show their data and save a change with the save bar.

Design: [web-admin](design/technical/clients/web-admin.md), [admin-panel](design/visual/admin-panel.md), [wallpapers](design/technical/server/wallpapers.md), [email](design/technical/server/email.md), [clipboard](design/technical/server/clipboard.md).

### Voice enrolment: what is recorded

A building thread (decision 1754). A small server package, built before the voice enrolment screens.

- A new message from the server that tells a person's own apps the state of their voice: all that is recorded, in order (the sentences with their stable number and text, then per assistant its wake word phrases and which assistant it is), how many recordings of each, and which are still to record. It is sent when the app connects and after a submit, a delete and a change of the wake words or assistants. The thread names the message. See [the state message](design/technical/voice/speaker-identification.md#the-state-message).
- No date of enrolment is stored today (`voice_recordings` and `voice_enrolment_attempts` hold none), so the package stores since when the voice is recorded. The thread chooses how.
- The wiring that sends the message on connect and after those changes is in `apps/server/src/connection`, a small change in another package's folder, named in the pull request.
- `enrolment.submit` accepts the recordings of only an added wake word, adds them to the kept recordings and makes the voiceprint again from all. Recordings of the same wake word or sentence replace the kept ones, so sending twice does no harm. The message and this check use one list, worked out in one place: the wake words of the assistants on all the person's own devices and on the shared devices (decision 1760), where the server today takes only those of the sending device. The old voice stays until the new one is saved (decisions 1744 and 1750). Parts that are refused today are still refused.
- It starts from two facts, to check first: the server derives the wake word phrases at submit time (`apps/server/src/connection/session.rs`, around lines 765-786), and it refuses a submit without all recordings (`apps/server/src/enrolment/mod.rs`, around lines 135-166).

Owns: `crates/protocol/src/enrolment.rs`, `apps/server/src/enrolment`.

Needs: Voice wired in the server.

Done when: A test client of a person with no voice is told that none is recorded, with the wake word phrases and sentences to record and how many recordings of each; after a submit it is told since when the voice is recorded and that nothing is left to record; after a wake word is added to an assistant it is told that only that wake word is to record; a submit of only that wake word's recordings is answered with `enrolment.done` and the voiceprint is made again from all the kept recordings; a submit that is refused today is still refused; and after a refused submit the old voice is still recognised.

Design: [speaker-identification](design/technical/voice/speaker-identification.md), [protocol](design/technical/server/protocol.md#enrolment), [voice-enrolment](design/visual/voice-enrolment.md).

### Voice enrolment screens

A building thread (decision 1628). A front-end package: the enrolment messages are built and wired in the server.

- The screens drawn and approved in Design: voice enrolment screens: recording the sentences and then the wake words of the assistants the person uses, one after the other, and deleting their voice.
- The step in the app's first set-up, which can be skipped, and the card in the assistant's area while no voice is recorded (decision 1743). Both read the message of Voice enrolment: what is recorded.
- Sent with `enrolment.submit` and `enrolment.delete`, answered with `enrolment.done` or `enrolment.refused`. This package writes no protocol or server code.
- In the desktop app and the phone app, on the device's own microphone.
- The screens are mounted in the settings of each app by small pull requests in the folders that own them.

Owns: `packages/screens/src/enrolment`.

Needs: Design: voice enrolment screens, Voice enrolment: what is recorded, Voice wired in the server, Desktop voice, Android voice service, Shared screens in the desktop app, Shared screens on the phone.

Done when: On the desktop app with a test server, a person records the wake word and reads the five sentences and the server answers `enrolment.done`; their voice is then recognised in a request; after they delete their voice, the same voice is treated as a guest; and the same screens enrol a person on the phone on the emulator, with recorded sound fed to its microphone.

The phone part of "Done when" is proven after the merge, when the emulator can run (decision 1988).

Design: [speaker-identification](design/technical/voice/speaker-identification.md), [voice-enrolment](design/visual/voice-enrolment.md), [desktop](design/visual/desktop.md), [phone](design/visual/phone.md).

### Launcher: applications

A building thread (decision 1615).

- An index of the installed applications, read from their desktop entries on Linux, kept on the device in a table of its own in the device store.
- The index is kept up to date when applications are installed or removed.
- Applications found by name in the launcher's search and started from it, with the keyboard.

Owns: `apps/client/src-tauri/src/applications`, `apps/client/src/launcher` (the application results only).

Needs: Launcher, Device store.

Done when: In the app in a Linux test session, an application installed with a desktop entry is found by its name in the launcher and started with Enter; an application removed afterwards is no longer found.

Design: [desktop](design/technical/clients/desktop.md), [desktop](design/visual/desktop.md).

### Report a bug from the apps

A building thread (decision 1616). Backend first: part 1 is the message, part 2 the screen. Part 2 starts only once part 1 is merged.

- Part 1: a device message that files a report or a suggestion with the person's words, the app's version, platform, device type and its own recent log lines, in a file of its own (`crates/protocol/src/feedback.rs`); the server hands it to Feedback, which adds its own log lines and tells every admin. The connection hands it over through a small wiring pull request of its own, which rebases on whichever dispatch change landed first.
- Part 2: "Report a bug" and "Suggest a feature" in the settings of the desktop app and the phone app. The screen is drawn first and approved by the owner from a preview, then built against the real server. The person who files a report sees no preview of the issue.
- Part 2's screens are mounted in the settings of each app by small pull requests in the folders that own them.

Owns: `crates/protocol/src/feedback.rs`, `apps/server/src/feedback` (the device report only), `apps/server/src/connection` (the feedback dispatch only), `packages/screens/src/feedback`.

Needs: Part 1: Feedback, Notifications wired in the server. Part 2 adds: part 1 merged, Shared screens in the desktop app, Shared screens on the phone, Admin pages: features.

Done when: Part 1: in a test against the real server, a test client files a report with its facts and log lines, and every admin gets the notification; the admin's preview holds the app's facts and both sets of log lines. Part 2: on the desktop app and the phone on the emulator with a test server, a person files a bug and a suggestion from the settings, and both reach the admin panel's feedback page.

Design: [feedback](design/technical/server/feedback.md), [clients](design/technical/clients/README.md).

### Reset and sign out on the clients

A building thread (decision 1617). Mostly a front-end package: the server already removes a person's own device (`devices.revoke`). For the tablet it also builds the admin code check of issue #531 and lets the tablet remove itself.

- The section for dangerous actions at the end of the settings of the desktop app and the phone app, with the danger section component: reset and sign out.
- A reset asks the server to remove the device with `devices.revoke`, clears what the device holds (its device store and its credential) and returns it to its first-run screen. If home cannot be reached, or the server answers with an error, the device is still cleared and the record stays until an admin removes it. Sign out does the same on a server error, and does nothing without home.
- The household tablet gets it too (decision 1626): the same section in its settings, with reset and sign out, shown after an admin's code. While home cannot be reached it shows to everyone with both rows, and Sign out is greyed out and says "Needs home". The Sign out row says "Removes this tablet from the household." Five wrong admin codes block the tablet for 10 minutes. A refusal for lack of a valid admin code clears nothing and asks for the code again.
- A phone and a desktop set up as a household device follow the rule of the household tablet (decisions 2183 and 2189).
- A device that cannot be cleared shows the page of [settings](design/technical/server/settings.md#reset), with "Try again", and also "Reset this app" when a Sign out is stuck on damaged stored data.
- The web app gets it with its own package.

Owns: `packages/screens/src/danger`, `apps/client/src-tauri/src/reset`, `apps/server/src/connection` (the admin code check and the tablet's own removal only), a protocol file of its own in `crates/protocol/src` for that check.

Needs: Shared screens in the desktop app, Shared screens on the phone, Device store, Household tablet.

Done when: On the desktop app of a personal device with a test server, typing the word and resetting removes the device on the server, empties its device store and shows the first-run screen, and the device can be set up again as new; with the test server stopped the reset still clears the device; the same holds on the phone on the emulator; and on the household tablet on the emulator the section is shown to an admin and not to anyone else while the test server runs, and with it stopped anyone can reset after typing the word; Sign out removes and clears the device, keeps the computer's three choices and does nothing without home; a reset or a sign out that the server answers with an error still clears, except that on the tablet a refusal for lack of a valid admin code clears nothing and asks for the code again; on the tablet with the server stopped Sign out is greyed out and says "Needs home"; five wrong admin codes block the tablet for 10 minutes; a desktop set up as a household device shows Reset and Sign out only after an admin's code while the test server runs, and with it stopped anyone can reset it after typing the word; a device that cannot be cleared shows "This device could not be cleared" with "Try again", and also "Reset this app" when a Sign out is stuck on damaged stored data; and the server accepts the tablet's own removal within five minutes of a valid admin code on the same connection, and refuses it without a code, after the five minutes, on another connection and for another device.

Design: [settings](design/technical/server/settings.md), [clients](design/technical/clients/README.md), [components](design/visual/components.md).

### Push-to-talk message

A building thread (decision 1621). Backend first: the message and the server's handling come first, the desktop's part after.

- The "push-to-talk pressed / released" voice message, in a file of its own (`crates/protocol/src/push_to_talk.rs`), handed over by the connection through a small wiring pull request of its own, which rebases on whichever dispatch change landed first.
- On pressed, the server listens without the wake word; on released, it ends the request.
- The desktop sends pressed and released from its push-to-talk key, in place of only opening the microphone while the key is held.

Owns: `crates/protocol/src/push_to_talk.rs`, `apps/server/src/summoning` (push-to-talk only), `apps/server/src/connection` (the push-to-talk dispatch only), `apps/client/src-tauri/src/listening` (sending the message only).

Needs: Summoning, Voice wired in the server, Desktop voice, Desktop listening setting.

Done when: In a test against the real server, a test client sends pressed, streams recorded speech without the wake word, sends released and gets the reply; and in the desktop app with a test server, holding the push-to-talk key and speaking without the wake word gets an answer.

Design: [desktop](design/technical/clients/desktop.md), [summoning](design/technical/voice/summoning.md).

### Accents of the household and a device

A building thread (decisions 1622, 1625, 1626 and 2100 to 2104). Mostly front end: the server already keeps `accent_name` for the household and a device (decision 1250). The columns for their own colours are added to the server in this package (decision 2104).

- The household's page "Appearance" in the admin panel (decision 2103), with the accent picker and the preview on all four devices.
- An Accent page in the settings of the desktop app and the phone app, for that device, with the preview of that device only and "Follow the household". A device's own accent wins over the signed-in person's (decision 2101).
- The same Accent page in the settings of the household tablet, for an admin only (decision 1626), saved with an emailed admin code (decision 2100). It waits for the code check on the server (issue #531) and comes in a later pull request.
- Pairs and "Make your own" for the household and a device (decision 2102). The first pull request shows the built-in accents only; the columns on the server (decision 2104) and then the pages follow, each in a pull request of its own.
- Saved with the save bar, through the settings the server has. Where a write is missing, it is added first in a small backend pull request in the settings module.

Owns: `apps/web-admin/src/pages/household`, `packages/screens/src/accent`.

Needs: Admin pages: people and devices, Settings tables, Admin panel on the real server, Shared screens in the desktop app, Shared screens on the phone, Household tablet.

Done when: Against the real server, an admin changes the household's accent in the panel and a device that follows the household shows it; a person changes the accent of their desktop in its settings and only that desktop shows it; the same holds on the phone on the emulator; and an admin changes the accent of the household tablet in its settings on the emulator and only the tablet shows it.

Design: [web-admin](design/technical/clients/web-admin.md), [colour](design/visual/colour.md), [components](design/visual/components.md).

### Quiet states in the apps

A building thread (decision 1623).

- The states every client shows, built from the Quiet states component, in the screens of the desktop app, the phone app, the household tablet and the admin panel: the thin wait line, one sentence where a place is empty, the "Home cannot be reached" bar with the time of the saved copy and Try again, and the "Waiting to send" marks with their count.
- On the household tablet the bar runs across the top and the rest of the screen becomes a little smaller, and it shows no count of waiting changes.
- The admin panel says that home cannot be reached and shows no copy.
- Small pull requests in the folders of the screens it touches, named in the pull request.
- The Settings pages get these states in a small follow-up pull request, once the other Settings changes are merged (decision 2125).

Owns: `packages/screens/src/quiet`.

Needs: Shared screens in the desktop app, Shared screens: lists and timers, Shared screens on the phone, Household tablet, Device store wired in the client, Admin panel on the real server.

Done when: With a test server that is stopped and started again: the desktop app and the phone on the emulator show the bar with the time of the saved copy, a change made meanwhile shows "Waiting to send" and is counted, and the bar and the marks go once home is back; the household tablet on the emulator shows the bar across the top, without a count; an empty list shows its one sentence; and the admin panel says that home cannot be reached.

Design: [clients](design/technical/clients/README.md), [components](design/visual/components.md).

### Sounds and vibration

A building thread (decision 1624).

- The notification sound, on unless switched off, and the tone when an assistant starts to listen, off unless switched on, from `packages/assets`.
- Vibration on the phone, off unless switched on, with the three values of [motion](design/visual/motion.md#sound-and-vibration).
- The switches for sounds, per device, in the settings of the desktop app and the phone app, and the row for vibration on the phone. The setting keys are already in the settings module.
- Notification cards in windows of their own, so that a card and its sound also come while the main window is closed, are not part of this package (decision 2005).
- How a ringing timer reaches the person on the desktop is not part of this package: it is a system notification with the alarm sound (decision 1662, issue 473).

Owns: `packages/screens/src/sounds`, `apps/client/src-tauri/src/sounds`, the vibration in the Kotlin package of `apps/client/src-tauri/gen/android`.

Needs: Notifications wired in the server, Desktop voice, Android voice service, Settings tables, Shared screens in the desktop app, Shared screens on the phone.

Done when: On the desktop app with a test server, a notification plays the notification sound, and not once it is switched off; the listening tone plays only once switched on; and on the phone on the emulator, vibration is called when switched on and not otherwise. The phone part was proven on the emulator on 23 December 2026 (issue 632). A sound for a second notification on Android 16 is still to be built (decision 2008, issue 633).

Design: [motion](design/visual/motion.md), [notifications-and-routing](design/technical/server/notifications-and-routing.md).

### The server knows a web app

A building thread. Slice 2 of the web app (decision 2544). The server part is merged before the screen.

- Devices get two new forms: web app and admin panel. The server stores both, also with the request of a household device that waits for an admin.
- The rules know them: neither is a phone or a computer, and the admin panel holds no timers. Until the web app has its own timers, in a later slice, the server treats it as a device without a copy and sends it the ring.
- The admin panel stops saying that it is a desktop, and the list of devices names both.
- The setting that let any browser reach the guest assistant is removed (decision 2583).
- Not in it: the page at `/app`, and the timers and the voice of the web app.

Owns: `DeviceForm` in `crates/protocol/src/signin.rs`, `apps/server/src/identity/device_forms.rs`, `apps/server/src/pairing/waiting.rs`, `apps/server/src/timers/copies.rs`, `apps/web-admin/src/pages/devices`.

Needs: S2 Server, identity and pairing, Sign-in codes kept, Settings tables, the web app in the design (#906).

Done when: On a test server, a device signs in as a web app and another as an admin panel, and the list of devices names both. A household web app that is closed when an admin approves it is listed as a web app, before and after it comes back.

Design: [pairing](design/technical/server/pairing.md#the-web-app), [web admin](design/technical/clients/web-admin.md), [web app](design/technical/clients/web-voice.md).

### A saved copy in the browser

A building thread. Slice 4 of the web app (decision 2544). The database is merged before the shared logic.

- The core gets a database in the browser that lasts (decision 2628). Until now it keeps only the sign-in and the last page, for one tab.
- It holds what the app's screens read: lists, timers, notifications, settings, people, pictures and the clipboard. It also holds the changes and reports that wait.
- The logic around it, which sits inside the installed app, becomes shared.
- A save that fails is told, not hidden.
- Not in it: a screen that uses it (Set up in the browser), and opening without home.

Owns: `crates/device-store`, `crates/device-copy`, the storage of `crates/bridge-wasm`, `apps/client/src-tauri/src/device_copy_host.rs` and `device_clipboard.rs` next to it.

Needs: Device store wired in the client, the web app in the design (#906).

Done when: The browser and the installed app follow the same rules for the saved copy. In a real browser, a change to a list, made through the core, is still there and still waiting after a restart. A second tab can open the copy while the first is paused.

Design: [data and sync](design/technical/server/data-and-sync.md#local-first-then-sync), [web app](design/technical/clients/web-voice.md#while-home-cannot-be-reached), [the Rust core in a browser](reference/core-in-the-browser.md).

### M3 The joined release path

A building thread. Joins the parts of milestone 3 on the real server, in the manner of M1 The joined path.

- The real parts of milestone 3 swapped in for the fakes and the mock.
- One test that runs them together, from an empty database, on the desktop app and the tablet on the emulator.
- What does not fit is fixed, or filed as a GitHub issue.

Owns: `apps/server/tests/joined_release`.

Needs: M2 The joined voice path, M2 The joined screens, Media sources, Clipboard, New-email notifications, Wallpapers, Glance bars, Device control, Household tablet, Linux glue, Cards an assistant composes, Claude Code and Codex, Cloud speech, Tailscale, Updates and backups, Models and notices, Admin pages: features of milestone 3, Voice enrolment: what is recorded, Voice enrolment screens, Launcher: applications, Report a bug from the apps, Reset and sign out on the clients, Push-to-talk message, Accents of the household and a device, Quiet states in the apps, Sounds and vibration.

Done when: With a test server started on an empty database: text copied on the desktop is found in the launcher and sent to a second device; an email to the test mail server arrives as a notification; a wallpaper assigned to the household tablet shows; the idle tablet shows the next alarm on its glance bars; "open the settings" said to the desktop opens its settings; a card an assistant composes draws in Chat and sends what a person enters back; and no fake, mock or fixture is constructed by a shipped program outside tests, stories and the demo, checked against every row of [the fake inventory](#the-fake-inventory).

Design: [implementation-plan](implementation-plan.md), [first release](design/technical/README.md#first-release).

## The fake inventory

Every fake, mock, fixture or stand-in that a running program or a shipped screen used on 9 December 2026, outside tests, stories and demos, and the package that replaces it with the real part. The joined packages and Signed packages check this list. A thread that adds a stand-in adds a row here. The package that replaces a stand-in marks its row as done, in its own pull request; the joined packages still check every row.

| Stand-in | Where | Replaced by |
|---|---|---|
| `FakeLists` in every server | `apps/server/src/bootstrap/state.rs` | Timer and list messages (done) |
| Timers service not hooked up | `apps/server/src/timers/mod.rs` | Timer and list messages (done) |
| Notifications service not hooked up | `apps/server/src/notifications/mod.rs` | Notifications wired in the server (done) |
| Approvals service not hooked up, with unused re-exported fakes | `apps/server/src/approvals/mod.rs`, `approvals/fakes.rs` | Notifications wired in the server (done) |
| Feedback service not hooked up | `apps/server/src/feedback/mod.rs` | Notifications wired in the server (done) |
| No speech engine (text to speech, speech to text) built in the running server | `apps/server/src/bootstrap/state.rs` | Speech engines in the server (done) |
| Summoner not built in the running server | `apps/server/src/summoning` | Voice parts wired with their stores (done) |
| Fixed model instructions (decision 1017) | `apps/server/src/conversation/turn.rs` | Harness instructions (done) |
| Voice session, reply tags and enrolment not built in the running server; no audio frames on the connection | `apps/server/src/bootstrap/state.rs`, `apps/server/src/connection/session.rs` | Voice wired in the server (done) |
| No microphone or speaker in the desktop app (`device-sound` of `crates/voice` unused) | `apps/client/src-tauri` | Desktop voice (done) |
| No stored listening setting, push-to-talk key or lock check in the desktop app (decision 1469) | `apps/client/src-tauri` | Desktop listening setting (done) |
| No microphone or speaker on the phone and the tablet | `apps/client/src-tauri/gen/android` | Android voice service (done) |
| A notification that arrives spoken is shown on the phone and not spoken (decision 1519) | `apps/client/src-tauri/gen/android` (`VoiceNotifications`), `apps/server/src/notifications` | GitHub issue 513 (done: the server speaks it over the voice path) |
| Household devices waiting for approval held only in memory | `apps/server/src/bootstrap/state.rs` (`WaitingDevices`) | Sign-in codes kept (done) |
| Sign-in codes held only in memory | `apps/server/src/pairing/codes.rs` | Sign-in codes kept (done) |
| Fake core and reference conversation behind `HEEM_CLIENT_FAKE` and `HEEM_CLIENT_WALK` | `apps/client/src-tauri/src/fake_core.rs`, `main.rs`; `crates/core/src/fakes/reference.rs` | Shared screens in the desktop app (done: compiled only in debug builds, `cargo check --release` in CI) |
| Browser run: fake core, fake feed, samples, recorded reference conversation | `apps/client/src/bridge.ts`, `fakeCore.ts`, `App.tsx`; `packages/app-frame/src/notifications/feed.fake.ts`; `packages/bridge/src/types/reference-conversation.ts` | Shared screens in the desktop app (done: development builds only, `scripts/check-release-fakes.sh` in CI) |
| Fake settings store | `packages/app-frame/src/settings/store.ts` | Shared screens in the desktop app (done: the app uses `bridgeSettingsStore`; the fake stays for tests) |
| Fixed server list in place of mDNS | `apps/client/src/tauriPlatform/serverSearch.ts` | Desktop set-up on the real server (done: mDNS in the app; the fixed list stays in development builds only) |
| Local room list | `packages/app-frame/src/setup/rooms.ts` | Desktop set-up on the real server, with Rooms list message (done: the server's `rooms.list`; the fixed list stays in the development fake cores only) |
| Drawn photo stand-in for every person | `packages/ui/src/core/avatar/Avatar.tsx` | Admin backend (photos) and Shared screens in the desktop app (done) |
| Glass trial app with generated rows | `apps/glass-trial` | Removed (done: GitHub issue 30) |

M3 checked every row on 25 December 2026. It also found and replaced one stand-in that was not in the table (`NoAdminNotices` in `apps/server/src/enrolment/report.rs`, issue 386), and took the fakes of three admin pages out of the release build.

## Stage 6: Release

3 threads, one after another, and your run on real hardware. Ends when: builds are published and the release pull request is ready for you.

### Signed packages

A building thread.

- The server for x86-64 and ARM64 with a systemd unit, and its container image.
- The desktop app as an AppImage and a `.deb`; the Android app as an APK.
- No release key and no signatures in the first release (decision 2163).
- The final candidate is built only when every row of the first release table works. Your run on real hardware is recorded against that commit.

Owns: The release job in `.github/workflows`, `packaging/`.

Needs: Every building package of milestones 1 to 3.

Done when: Each package installs from GitHub's releases page, the container image from GitHub's registry, and the final candidate's commit is named; and no fake, mock or fixture is constructed by a shipped program outside tests, stories and the demo, checked against every row of [the fake inventory](#the-fake-inventory) in the final candidate.

Design: [implementation-plan](implementation-plan.md), [first release](design/technical/README.md#first-release), [repository](design/technical/repository.md#packaging).

### Install guide

A building thread.

- A short guide: install the server, create the first admin, pair the first device.
- The part about the web app is written already, in [install-web-app.md](install-web-app.md). The guide takes it from there.

Owns: `docs/install.md`.

Needs: Signed packages.

Done when: Someone new follows it to a working household.

Design: [implementation-plan](implementation-plan.md).

### Run on real hardware

Needs the owner.

- One run of the whole product on a small ARM computer, your Linux desktop, an Android phone and a tablet, with the final candidate.

Needs: Signed packages, the owner's hardware.

Done when: You have used it for a day, nothing blocks, and you have confirmed it.

Design: [implementation-plan](implementation-plan.md).

### Release pull request

A building thread.

- The release pull request from `develop` into `main`, with the release notes.
- The thread opens it and stops. You merge it and tag the release.

Owns: `CHANGELOG.md`.

Needs: Install guide, the owner's confirmation of Run on real hardware.

Done when: The release pull request is open and ready for you to merge and tag.

Design: [implementation-plan](implementation-plan.md).
