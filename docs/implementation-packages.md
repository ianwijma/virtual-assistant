# The work packages of the implementation plan

What each part of [the implementation plan](implementation-plan.md) is
expected to do: what it builds, what it needs first, and when it is
done. A thread is started with the one-line goal in
[the kick-off](implementation-kickoff.md), which points at its entry here.

Status: proposal, with the plan.

## Stage 0: Your decisions

1 thread. Ends when: the questions are answered.

### Code may start

Needs the owner.

- Confirm that planning is finished far enough to write code.

Needs: Nothing.

Done when: The reading stands or is corrected.

Design: [open-questions](open-questions.md).

### The plan

Needs the owner.

- Agree to the stages, the three milestones and the rules for working at the same time.

Needs: Nothing.

Done when: The plan is approved or changed.

Design: [implementation-plan](implementation-plan.md).

## Stage 1: Set-up

1 thread. Ends when: an empty workspace builds and CI is green.

### Both workspaces

A building thread.

- A Cargo workspace and a Bun workspace.
- Every crate, package and app of the layout, created empty.
- Every dependency and version declared once at the root.

Needs: Nothing.

Done when: `just check` passes on the empty workspace.

Design: [repository](design/technical/repository.md).

### Lint and formatting

A building thread.

- Biome for TypeScript; rustfmt and Clippy for Rust.
- The pinned Rust version.
- One command, `just check`, that runs every check.

Needs: Nothing.

Done when: The one command passes.

Design: [repository](design/technical/repository.md).

### CI

A building thread.

- On every pull request: formatting, lint, tests, the type check, the core built for the browser, and the licence check.
- A job that builds the programs and publishes a release candidate on GitHub.

Needs: Both workspaces.

Done when: A pull request shows green checks, and a release candidate can be downloaded.

Design: [repository](design/technical/repository.md), [licensing-and-hardware](design/technical/licensing-and-hardware.md).

### Machine tools

A building thread.

- The tools are already installed on the development machine; the list is in the development machine file.
- A script in the repository that installs the same tools on a fresh machine.
- The Rust version pinned in the repository, and the wasm-bindgen CLI installed at the version the workspace pins.
- The example environment file with the names of the keys.

Needs: Nothing.

Done when: A fresh worktree builds without manual steps.

Design: [repository](design/technical/repository.md), [development-machine](development-machine.md).

### Rules for agents

A building thread.

- A section in `AGENTS.md` for implementation: how to run the checks, which folders a thread owns, how a contract changes, which tests a subagent runs.

Needs: Nothing.

Done when: A new thread can start from `AGENTS.md` and its brief alone.

Design: [AGENTS](../AGENTS.md).

## Stage 2: Contracts

3 threads, with side work. Ends when: shared types and interfaces are merged, each with a fake.

### C1 Protocol and core interfaces

A building thread.

- The message envelope, hello and welcome, the capability record, the first messages.
- The interfaces a platform fills in: storage, network, clock, sound.
- The interfaces between parts: event log, permission check, tool, AI provider, speech to text, text to speech, wake word, speaker match, audio frame, figure pose.
- An in-memory fake for each.
- TypeScript types generated from Rust.

Needs: The set-up.

Done when: Another thread can build against every interface using only the fakes.

Design: [protocol](design/technical/server/protocol.md), [repository](design/technical/repository.md), [core-in-the-browser](reference/core-in-the-browser.md).

### C2 The bridge

A building thread.

- The one message interface of the UI in Rust, built natively and for the browser.
- The TypeScript package with three adapters: Tauri, the browser worker, and a mock with fixture data.

Needs: The set-up; the envelope from C1.

Done when: One message goes from a React page to the core and back, in Tauri and in the browser.

Design: [clients](design/technical/clients/README.md), [tauri](reference/tauri.md), [core-in-the-browser](reference/core-in-the-browser.md).

### C3 Tokens, assets and the UI base

A building thread.

- The token source and its generator.
- The contrast check in CI.
- The bundled fonts, icons and sounds.
- The Tailwind theme made from the tokens.
- The empty component library, with Motion for its animations.
- Storybook, in which every component is developed on its own.

Needs: The set-up.

Done when: Storybook shows one component in light and dark, in both densities, from generated tokens.

Design: [design-tokens](design/technical/design-tokens.md), [tokens](design/visual/tokens.md), [components](design/visual/components/README.md).

### First build task

Needs the owner.

- The launcher with the glass in two forms, the figure and a long list, in Tauri 2.
- A test page for glass over the figure.
- Built by CI and published as a release candidate; you download and run it.

Needs: The set-up.

Done when: You have seen both forms of the glass on your machine and chosen one.

Design: [desktop](design/technical/clients/desktop.md), [glass](design/visual/glass.md), [figure](design/technical/figure/README.md).

### Research: agent runtime

Runs beside the building threads.

- Pull request 9: how a model calls tools, and which providers are in on day one.

Needs: Your answers in that thread.

Done when: Pull request 9 is merged.

Design: [ai-providers](design/technical/server/ai-providers.md).

### Research: wake and speaker models

Runs beside the building threads.

- Which small model finds the wake word in a stream.
- Which model matches a speaker.
- Their licences.

Needs: Nothing.

Done when: Both models are named in the design.

Design: [wake-word](design/technical/voice/wake-word.md), [speaker-identification](design/technical/voice/speaker-identification.md).

### Research: a2ui-express

Runs beside the building threads.

- Whether the community crate covers our catalogue, the checking and compiling while the model writes.

Needs: Nothing.

Done when: Use it, fork it or write our own is decided.

Design: [a2ui](design/technical/a2ui.md).

### Research: tag timing

Runs beside the building threads.

- How a reply tag is lined up with its moment in the speech.
- Measured on the local voice and on ElevenLabs and Cartesia, with the keys on the development machine.
- You want this early; building it may be postponed if it proves too hard.

Needs: Nothing.

Done when: A way is chosen; until then the estimate stands.

Design: [reply-tags](design/technical/voice/reply-tags.md), [development-machine](development-machine.md).

### Design: screens and cards

Runs beside the building threads.

- The screens, level 3 of the component library.
- The four cards with no design: email, note, feedback preview, media player.
- The open visual questions.

Needs: You, in a design thread.

Done when: Each screen and card is approved from a preview.

Design: [components](design/visual/components.md), [components](design/visual/components/README.md).

## Stage 3: Milestone 1: the walking skeleton

8 threads. Ends when: a paired desktop sends typed text, an assistant calls a tool, and the reply shows.

### S1 Storage and sync

A building thread.

- SQLite with migrations.
- The event log per person and for the household.
- Catching up from a position.
- Refusing a change based on an old version.

Needs: C1.

Done when: Two devices of one person see each other's changes after reconnecting.

Design: [data-and-sync](design/technical/server/data-and-sync.md).

### S2 Server, identity and pairing

A building thread.

- The server program and the connection.
- People, the admin and member roles, and the permission check.
- The vault as a plain file.
- Pairing a personal device with a code, found over mDNS.

Needs: C1.

Done when: A new device finds the server, pairs with a code and reconnects with its key.

Design: [server](design/technical/server/README.md), [identity-and-sharing](design/technical/server/identity-and-sharing.md), [pairing](design/technical/server/pairing.md), [vault](design/technical/server/vault.md).

### S3 AI and tools

A building thread.

- One AI provider, OpenRouter or Ollama.
- The tool gateway that checks person, module and risk.
- The assistant record.
- The typed conversation.
- One tool: add an item to a list.

Needs: C1.

Done when: A typed request makes the assistant call the tool, and the reply streams back.

Design: [ai-providers](design/technical/server/ai-providers.md), [modules](design/technical/modules/README.md), [assistants](design/technical/voice/assistants.md).

### S4 Desktop shell

A building thread.

- The Tauri 2 project on Linux with the core inside.
- The set-up and pairing screens.
- A chat screen.

Needs: C2, C3.

Done when: The app starts, pairs with a server and shows a typed conversation.

Design: [desktop](design/technical/clients/desktop.md), [clients](design/technical/clients/README.md).

### S5 Core components

A building thread.

- The 25 core components in React with Tailwind, built to match the approved pages.
- Each with its stories in Storybook, in every state.

Needs: C3.

Done when: The stories match the approved pages.

Design: [components](design/visual/components.md), [components](design/visual/components/README.md).

### S6 Admin panel

A building thread.

- The panel's frame with the core built for the browser.
- The first-run set-up: the first admin and the household.

Needs: C2, C3.

Done when: A browser opens the panel, creates the first admin and shows the people page.

Design: [web-admin](design/technical/clients/web-admin.md), [admin-panel](design/visual/admin-panel.md).

### S7 Figure

A building thread.

- The `figure` crate: reading a package, the animation layers, built for the browser too.
- The view in TypeScript with three.js, first on a fake pose.
- The built figure files, packaged.

Needs: C1.

Done when: A figure stands on a page, idles, blinks and moves its mouth to a sound file.

Design: [figure](design/technical/figure/README.md), [figure-data](design/technical/figure/figure-data.md), [animation](design/technical/figure/animation.md), [rendering](design/technical/figure/rendering.md).

### S8 Speech parts

A building thread.

- Sound in and out on a device, with the playback position.
- Finding speech.
- Local speech to text.
- Local text to speech.

Needs: C1.

Done when: A recorded sentence becomes text, and a sentence of text becomes sound, each behind its interface.

Design: [voice](design/technical/voice/README.md), [speech-to-text](design/technical/voice/speech-to-text.md), [text-to-speech](design/technical/voice/text-to-speech.md).

### M1 The joined path

A building thread.

- The real parts of S1 to S4 swapped in for the fakes.
- One test that runs the whole path.
- What does not fit is fixed, or filed as a GitHub issue.

Needs: S1, S2, S3, S4.

Done when: A paired desktop sends typed text, an assistant calls a tool, and the reply shows.

Design: [implementation-plan](implementation-plan.md).

## Stage 4: Milestone 2: voice and the first features

10 to 12 threads. Ends when: a person talks and the figure answers; notifications, timers and lists work.

### Voice loop

A building thread.

- Sound through the server on the device's connection.
- The conversation loop: speech in, the assistant, speech out.
- Interruption, keeping only what was heard.
- The request timeline.

Needs: S3, S8.

Done when: A person holds the talk key, speaks, and hears the answer.

Design: [voice](design/technical/voice/README.md), [assistants](design/technical/voice/assistants.md).

### Summoning

A building thread.

- The states of a device and every change logged.
- Picking which device answers.
- The follow-up window.

Needs: Voice loop.

Done when: Two devices hear one request and one answers.

Design: [summoning](design/technical/voice/summoning.md).

### Wake word

A building thread.

- The wake word found in the stream.
- Sensitivity per device and a log of false wakes.

Needs: S8; the research.

Done when: Saying the wake word starts a request.

Design: [wake-word](design/technical/voice/wake-word.md).

### Speaker match

A building thread.

- Enrolling a voice from five recordings.
- A strict match, or carrying on as a guest.
- Reporting a wrong match.

Needs: Wake word; the research.

Done when: The assistant knows which person spoke, or treats them as a guest.

Design: [speaker-identification](design/technical/voice/speaker-identification.md).

### Echo cancelling

A building thread.

- The device ignores its own voice and still hears "stop".

Needs: S8.

Done when: "Stop" works while the assistant speaks.

Design: [voice](design/technical/voice/README.md).

### Reply tags and character state

A building thread.

- Reading tags out of the reply and stripping them before speech.
- The character's state and tag events sent to the device.
- The tag section of the prompt, built from the manifest.

Needs: Voice loop, S7.

Done when: A tag in a reply reaches the device at its moment.

Design: [reply-tags](design/technical/voice/reply-tags.md), [character](design/technical/voice/character.md), [character-control](design/technical/voice/character-control.md).

### Figure driven by the server

A building thread.

- The figure follows the state, the tag events and the speech.
- Expressions, gestures and where it looks.

Needs: S7, reply tags.

Done when: The figure listens, thinks and speaks with the assistant.

Design: [figure](design/technical/figure/README.md), [character-control](design/technical/voice/character-control.md).

### Settings and audit log

A building thread.

- The three scopes and which wins.
- Saving a batch and refusing stale fields.
- Every change logged, with undo.

Needs: S1, S2.

Done when: A setting changed in the admin panel reaches a device and can be undone.

Design: [settings](design/technical/server/settings.md).

### Notifications and routing

A building thread.

- The item with its sections, seen and snooze.
- Rules for where and how an item arrives.
- Quiet hours.

Needs: S1, S2.

Done when: A notification reaches the right device and can be answered or snoozed.

Design: [notifications-and-routing](design/technical/server/notifications-and-routing.md).

### Approvals

A building thread.

- The three kinds of approval and questions.
- Expiry and reminders.

Needs: Notifications, S3.

Done when: A tool that needs approval waits until the person answers.

Design: [approvals](design/technical/server/approvals.md).

### Timers and reminders

A building thread.

- Timers, alarms and reminders, with repeats.
- Ringing, and the fallback when a device is away.
- Its module.

Needs: Notifications.

Done when: "Set a timer for five minutes" rings on the device.

Design: [timers](design/technical/server/timers.md), [modules](design/technical/modules/README.md).

### Lists

A building thread.

- Checklists and notes, shared or private.
- Working while the server is out of reach.
- Its module.

Needs: S1.

Done when: An item added by voice shows on another device.

Design: [lists](design/technical/server/lists.md), [modules](design/technical/modules/README.md).

### Feedback

A building thread.

- Reports with logs attached.
- Preview and sending to GitHub by an admin.
- Issues go to `ianwijma/virtual-assistant-feedback`; tests use the token on the development machine.
- Its module.

Needs: Notifications.

Done when: A spoken complaint becomes a report an admin can send.

Design: [feedback](design/technical/server/feedback.md).

### Composed components: frames and settings

A building thread.

- 12 composed components in React with Tailwind, each with its stories: card, sheet, leave sheet, save bar, top bar, tab bar, all-areas sheet, side bar, list column, page head, settings group, danger section.

Needs: S5.

Done when: The stories match the approved pages.

Design: [components](design/visual/components.md), [components](design/visual/components/README.md).

### Composed components: notifications and conversation

A building thread.

- 10 composed components in React with Tailwind, each with its stories: notification card, notification list, quiet states, call header, call controls, folded call, conversation, chat bar, stage column, idle shelf.

Needs: S5.

Done when: The stories match the approved pages.

Design: [components](design/visual/components.md), [components](design/visual/components/README.md).

### Composed components: tools

A building thread.

- 15 composed components in React with Tailwind, each with its stories: set-up pane, accent picker, colour wheel, device preview, request timeline, audit log, image gallery, character card, launcher head, launcher results, launcher foot, action panel, clipboard item, person picker, timeline.

Needs: S5.

Done when: The stories match the approved pages.

Design: [components](design/visual/components.md), [components](design/visual/components/README.md).

### Launcher

A building thread.

- Search, chips, the list of actions and the action panel.
- Keys for every action.
- The chosen form of the glass.

Needs: S4, composed components, your glass choice.

Done when: The launcher opens on its key and runs an action.

Design: [desktop](design/technical/clients/desktop.md), [desktop](design/visual/desktop.md), [glass](design/visual/glass.md).

### Notification cards and settings view

A building thread.

- The cards at the top right and the notification list.
- The desktop's settings view with the save bar.

Needs: S4, composed components, notifications, settings.

Done when: A notification shows as a card, and a setting can be changed on the desktop.

Design: [desktop](design/technical/clients/desktop.md), [desktop](design/visual/desktop.md).

### Shared screens

A building thread.

- Overview, assistant, chat, the call and stage, lists and timers.
- The layout by width, for phone, tablet and desktop.

Needs: Composed components; the screen designs.

Done when: Each screen works against the mock and then the server.

Design: [mobile](design/technical/clients/mobile.md), [phone](design/visual/phone.md), [tablet](design/visual/tablet.md).

### Android shell

A building thread.

- The Android build of the same Tauri project.
- Set-up and pairing on a phone.
- The Android tools and the emulator are already on the development machine.

Needs: S4.

Done when: The app installs on the emulator, pairs and shows a conversation.

Design: [mobile](design/technical/clients/mobile.md), [tauri](reference/tauri.md).

### Android voice service

A building thread.

- The Kotlin service that keeps the microphone and the connection alive.
- Bindings to the core with UniFFI, or by hand over JNI.
- Notifications on Android.

Needs: Android shell, voice loop.

Done when: The phone answers the wake word with the screen off.

Design: [mobile](design/technical/clients/mobile.md).

### Admin pages

A building thread.

- People, devices, assistants, speech, AI providers.
- The request timeline and the audit log.
- A few pages per thread.

Needs: S6, composed components.

Done when: An admin can add a person, a device and an assistant from the panel.

Design: [web-admin](design/technical/clients/web-admin.md), [admin-panel](design/visual/admin-panel.md).

## Stage 5: Milestone 3: the rest of the first release

10 to 12 threads. Ends when: every piece in the first release table works.

### Clipboard

A building thread.

- History kept on the device and the server.
- Search, pins and sending to another device.
- Cleaning copied HTML.

Needs: S1, approvals, launcher.

Done when: Something copied on the desktop can be found and pasted on another device.

Design: [clipboard](design/technical/server/clipboard.md).

### New-email notifications

A building thread.

- Watching a mailbox over IMAP with an app password.
- Three levels of notification and copying a code.
- A reply sent only after it is read back.

Needs: Notifications, S3.

Done when: A new email arrives as a notification.

Design: [email](design/technical/server/email.md).

### Wallpapers

A building thread.

- Galleries, upload and scaled copies.
- Assigning a wallpaper to a device or person.

Needs: Settings.

Done when: A picture uploaded in the admin panel shows behind a device's screens.

Design: [wallpapers](design/technical/server/wallpapers.md).

### Glance bars

A building thread.

- The server picks at most three bars for an idle tablet.

Needs: Timers, notifications, lists.

Done when: The idle tablet shows the next alarm.

Design: [glance-bars](design/technical/server/glance-bars.md).

### Device control

A building thread.

- The module with which an assistant acts on a device.
- Window control on the Linux desktop.

Needs: S3, Linux glue.

Done when: "Open the settings" does so on the desktop spoken to.

Design: [modules](design/technical/modules/README.md), [desktop](design/technical/clients/desktop.md).

### Household tablet

A building thread.

- Kiosk mode.
- The idle screen with the clock, the shelf and the figure.
- Dark by light or by hours, and the comfort settings.

Needs: Android shell, shared screens, figure.

Done when: A tablet on the wall idles, wakes on its word and answers.

Design: [household-tablet](design/technical/clients/household-tablet.md), [tablet](design/visual/tablet.md).

### Linux glue

A building thread.

- The tray and the global shortcut on X11 and Wayland.
- The GNOME extension.
- The crate that blurs the desktop behind a window.

Needs: S4.

Done when: The launcher opens on its key under GNOME, KDE and one more desktop.

Design: [desktop](design/technical/clients/desktop.md).

### Screens an assistant sends

A building thread.

- Checking and compiling A2UI.
- The catalogue and the cards.
- Sending what a person enters back to the assistant.

Needs: S3; the research; the card designs.

Done when: An assistant answers with a card that a device draws.

Design: [a2ui](design/technical/a2ui.md).

### Claude Code and Codex

A building thread.

- The two vendor tools as providers.
- Installing and signing in from the admin panel.

Needs: Pull request 9.

Done when: An assistant runs on a Claude or ChatGPT subscription.

Design: [ai-providers](design/technical/server/ai-providers.md).

### Cloud speech

A building thread.

- Deepgram for speech to text.
- ElevenLabs and Cartesia for the voice.
- Cartesia has retired `sonic-2`; use `sonic-3` or `sonic-latest`.

Needs: S8.

Done when: An admin can switch an assistant to a cloud voice.

Design: [speech-to-text](design/technical/voice/speech-to-text.md), [text-to-speech](design/technical/voice/text-to-speech.md), [development-machine](development-machine.md).

### Tailscale

A building thread.

- Reaching the server away from home.

Needs: S2.

Done when: A phone on mobile data reaches the server.

Design: [networking](design/technical/server/networking.md).

### Updates and backups

A building thread.

- Checking for a release and verifying its signature.
- A copy of the database before an update.
- Rolling back when the new version fails to start.

Needs: S1, notifications.

Done when: The server updates itself after an admin accepts.

Design: [server](design/technical/server/README.md).

## Stage 6: Release

2 to 3 threads. Ends when: builds are published and `develop` is merged into `main`.

### Signed packages

A building thread.

- The server for x86-64 and ARM64 with a systemd unit, and its container image.
- The desktop app as an AppImage and a `.deb`; the Android app as an APK.
- A key to sign them.

Needs: Milestone 3.

Done when: Each package installs from GitHub's releases page.

Design: [implementation-plan](implementation-plan.md).

### Install guide

A building thread.

- A short guide: install the server, create the first admin, pair the first device.

Needs: Signed packages.

Done when: Someone new follows it to a working household.

Design: [implementation-plan](implementation-plan.md).

### Run on real hardware

Needs the owner.

- One run of the whole product on a small ARM computer, your Linux desktop, an Android phone and a tablet.

Needs: Signed packages; your hardware.

Done when: You have used it for a day and nothing blocks.

Design: [implementation-plan](implementation-plan.md).

### Merge into main

A building thread.

- `develop` is merged into `main` and tagged.

Needs: The run on real hardware.

Done when: The first release is on GitHub.

Design: [implementation-plan](implementation-plan.md).

