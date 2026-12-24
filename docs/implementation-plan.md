# The implementation plan for the first release

How we get from documents to a first release, with as many threads
working at the same time as the work allows. The design is in
[design/](design/README.md); this document only says in which order it is
built and by whom.

Status: agreed by the owner on 1 December 2026.

## The idea in short

- **One short stretch of shared work, then wide.** A single thread sets
  the repository up. A few threads then write the contracts: the types
  and interfaces that the parts share. After that every part is built
  against those contracts, in its own thread, at the same time.
- **A working product early, then breadth.** The first goal is the
  thinnest path that works from end to end. Everything else is added
  around it. A part that is late does not hold the others up.
- **Research does not hold the set-up.** The research that is left runs
  beside stages 1 and 2.
- **Speed before polish.** Few tests, two or three review rounds by
  Sol on each pull request before the owner sees it, and what is
  still open after that becomes a GitHub issue. This is the
  rule in [the repository layout](design/technical/repository.md#review-and-testing).
  The owner merges a pull request, or a thread does when the owner says
  so.

## The stages

| Stage | What | Threads that can run at once | Ends when |
|---|---|---|---|
| 0 | The owner's decisions | 1 (this one) | Done on 1 December 2026 |
| 1 | The set-up | 1 | An empty workspace builds and CI is green |
| 2 | The contracts, the first build task, the research, the designs | 3 contract threads, two at once at first; the first build task beside the set-up; 4 research; 4 design | Shared types and interfaces are merged, each with a fake |
| 3 | Milestone 1: the walking skeleton | 8, then 1 that joins them | On a new server the first admin is set up, a paired desktop sends typed text, an assistant calls a tool and the reply shows |
| 4 | Milestone 2: voice, and the first features | 64 in all, counting the 2 that join them, up to about 15 at once; 1 check by the owner | A person talks to the assistant and the figure answers; notifications, timers and lists work, on the screens and in the admin panel against the real server |
| 5 | Milestone 3: the rest of the first release | 25, with 1 research thread, counting the 1 that joins them | Every piece in [the first release table](design/technical/README.md#first-release) works, joined on the real server |
| 6 | The release | 3, one after another, and the owner's run | Builds are published, and the release pull request from `develop` into `main` is ready; the owner merges it |

What each part of a stage builds, what it needs and when it is done is
in [the work packages](implementation-packages.md). When each thread can
start, and the one-line goal it is started with, is in
[the kick-off](implementation-kickoff.md).

The stages overlap. A thread of stage 4 starts as soon as what it needs
is merged, not when stage 3 is declared done.

```text
0 decisions ─┐
1 set-up ────┴─► 2 contracts ──► 3 skeleton ──► 4 voice + features ──► 5 the rest ──► 6 release
2 first build task, beside the set-up ──► glass choice ──► launcher (4)
2 research ─────────────────────────────► feeds 3, 4 and 5
2 design threads (screens, cards) ──────► feed 4 and 5
```

## Stage 0: the owner's decisions

The owner made these decisions before code starts, on 1 December 2026:

- that code may start;
- the plan itself.

The agent runtime is decided (decisions 966 to 974, see
[the harness](design/technical/harness/README.md)). Our own clients sit behind
the `AiProvider` interface for OpenRouter and Ollama (decision 1189): the
first working path uses OpenRouter, and stage 4 adds Ollama. Claude Code
and Codex get an interface of their own (decision 973).

## Stage 1: the set-up

One thread, one pull request. Nothing else builds until it is merged,
so it is kept small.

- **The two workspaces.** A Cargo workspace and a Bun workspace, with
  every crate, package and app of [the layout](#the-layout) created
  empty. Creating them all at once means later threads add code inside
  their own folder and rarely touch a shared file.
- **Shared versions in one place.** Every dependency and its version is
  declared once, at the root of each workspace. A thread that needs a
  new dependency adds one line there.
- **Tools.** Formatting and lint for Rust and TypeScript, the pinned
  Rust version, and one command that runs every check.
- **Release candidates.** A CI job that builds the programs and
  publishes them as a release candidate on GitHub's releases page. The
  owner downloads builds for their own machine from there. The server
  is built for ARM64 from the start, and the Android shell adds an
  installable APK as soon as it exists.
- **CI.** On every pull request: formatting, lint, the tests, the
  TypeScript type check, and the core built for the browser. CI does the full builds, so
  threads do not have to.
- **The development machine.** The tools are installed already, with a
  build cache shared between worktrees; see
  [the development machine](development-machine.md). The set-up adds a
  script that installs the same on a fresh machine.
- **Rules for agents.** `AGENTS.md` gets a section for implementation:
  how to run the checks, which folders a thread owns, how a contract is
  changed, and that a subagent runs only the tests of the part it
  touched.

## Stage 2: the contracts

Three contract threads, two at once at first. C1 lands the message
envelope first, in a small pull request of its own, and C2 starts then.
Each writes interfaces, not features, and gives every interface a fake
that other threads can build against.

| Thread | Delivers |
|---|---|
| C1 Protocol and core interfaces | The message envelope, first. Hello and welcome, the capability record, and the first messages. The interfaces a platform fills in: storage, network, clock, sound. The interfaces between parts: the event log, the permission check, the tool, the list, the AI provider, speech to text, text to speech, the wake word, the speaker match, the audio frame and the figure's pose. In-memory fakes for each. One runnable example, the reference conversation: pairing, reconnecting, a write from the outbox and its acknowledgement, a typed request, a tool result and a streamed reply, which the Rust fakes and the TypeScript mock replay. TypeScript types generated from Rust |
| C2 The bridge | The one message interface of the UI, in Rust, built natively and for the browser. The TypeScript package with three adapters: Tauri, the browser worker and a mock with fixture data. One message goes the whole way round |
| C3 Tokens, assets and the UI base | The token source and its generator, the contrast check in CI, the bundled fonts, icons and sounds, the Tailwind theme made from the tokens, the empty component library, and Storybook with a first story |

Running beside them:

- **The first build task,** on the owner's machine: the launcher with
  the glass in two forms, the figure and a long list, in a folder of its
  own. See
  [desktop](design/technical/clients/desktop.md#the-first-build-task).
  It starts when the plan is agreed, beside the set-up. Only publishing
  its release candidate needs the set-up's CI. CI builds it and
  publishes it on GitHub's releases page, where the owner downloads it.
  It ends with the owner's choice of glass. Only the glass layer and the
  launcher wait for it.
- **Research threads,** each started by the owner:
  - the agent runtime (pull request 9, already open);
  - which model matches a speaker, with its licence. The wake word is
    found in a transcript in the first release; which small model finds
    it later is a question for after the release;
  - whether `a2ui-express` covers what we need. Done: the crate is used
    as it is, pinned (decision 903);
  - lining a tag up with the speech. Done: the voice's own timings,
    built in the first release for every voice (decisions 912 to 914).
- **Design threads,** in four small groups, so that each screen thread
  waits only for its own designs: the overview and timeline screens;
  the assistant, call and chat screens; the lists and timers screens;
  and the four cards that have no design. They are needed in stages 4
  and 5.

### How a contract changes later

The message set is not designed yet, so it grows while we build.

- The protocol crate has one file per area. A feature thread adds its
  messages in its own file.
- A change to a shared interface goes in a small pull request of its
  own, which is merged before the work that needs it.
- Unknown fields are ignored, so a new field does not break an older
  part.
- A front end waits for its backend: see "Backend first" under
  [rules for working at the same time](#rules-for-working-at-the-same-time).

## Stage 3: milestone 1, the walking skeleton

The thinnest path that is a product: a new server starts from an empty
database, the first admin is set up, a desktop pairs with the server, a
person types to an assistant, the assistant calls a tool, and the reply
shows. Eight threads, each owning its own folders.

| Thread | Builds | Needs |
|---|---|---|
| S1 Storage and sync | SQLite, the event log, catching up from a position, the refusal of a stale change, and the filtered logs: a household device follows the household log only | C1 |
| S2 Server, identity and pairing | The server program, the connection, starting from an empty database, serving the admin panel, the server's certificate and how a browser trusts it, the outgoing mail account and sign-in codes, creating the first admin, people and roles, the permission check, the vault as a plain file, pairing with a code and mDNS, and a household device's announcement or invite, approval and revocable credential | C1 |
| S3 AI and tools | One AI provider, OpenRouter, the tool gateway, the assistant record, the typed conversation, and one tool: add an item to a list, on the list interface of C1 with its fake | C1 |
| S4 Desktop shell | The Tauri 2 project on Linux, the set-up and pairing screens, a chat screen | C2, C3 |
| S5 Core components | The 25 core components in React, from the approved pages | C3 |
| S6 Admin panel | The panel's frame with the core built for the browser, the first-run set-up flow and the default assistant | C2, C3 |
| S7 Figure | The `figure` crate: reading a package, the animation layers, built for the browser too. The view in TypeScript with three.js, first on a fake pose | C1 |
| S8 Speech parts | Sound in and out on a device, finding speech, local speech to text, local text to speech. Each behind its interface, tested with recorded sound | C1 |

S7 and S8 are not on the skeleton's path. They start here because
nothing holds them, and stage 4 needs them.

One thread, M1, joins S1 to S4 and S6 and runs the path from an empty
database to the first real request from a desktop.

## Stage 4: milestone 2, voice and the first features

A person talks and the figure answers. Threads start as their needs are
merged.

- **Voice:** sound through the server, the conversation loop with
  interruption, summoning, the wake word (found in a transcript, so it
  waits for no research), the speaker match, echo cancelling, reply
  tags, the character's state, the figure driven by the server.
- **Server:** settings and the audit log, notifications and routing
  with the Notifications module, approvals, timers, lists, feedback;
  the notifications service wired in the running server; the call's
  start, mute and end messages; the logs' messages for the admin panel;
  figure files sent to devices; the speaker messages for a household
  device; layouts the server sends; the voice session, reply tags and
  enrolment wired in the running server with audio frames on the
  connection; the model's real instructions;
  the timer and list messages with their sync to clients; the admin
  backend, which gives the admin pages their messages and handlers.
- **UI:** the composed components (three threads, by group), the
  launcher, the notification cards and settings view, the A2UI renderer
  with the bundled list and timer layouts, and the shared screens in
  three threads: overview and timeline; assistant, call and chat; lists
  and timers. Wiring threads mount the shared screens in the desktop
  app on real notifications, conversation and settings, and on the
  phone, and put the desktop set-up on real mDNS and rooms. A device
  thread gives the desktop app its microphone, speaker and echo
  cancelling.
- **Providers:** Ollama, beside the OpenRouter of stage 3, and our own
  OpenRouter client in place of `genai` (decision 1190).
- **Android:** the app shell from the same Tauri project, with an APK
  from CI; the Kotlin voice service, notifications.
- **Admin panel:** its pages in six threads: people and devices;
  assistants, AI and speech; logs; features; a member's own things;
  the vault.
  One wiring thread makes the real server the panel's default; each
  page thread wires its own pages to it. The pages wait for the admin
  backend.
- **Follow-ups on what is merged, so that it stores what it must:**
  voices kept, assistant voice and character, request timelines kept,
  the device storage ports, the device store, the device store wired in
  the client, sign-in codes kept, the voice parts wired with their
  stores, and the settings tables, with a column for every designed
  setting. All nine land before the release. Voices kept, Assistant
  voice and character, and Voice parts wired with their stores come
  before M2. Request timelines kept comes before Admin pages: logs.
  Device storage ports, a small contract pull request, comes before
  Device store. Device store comes before Lists, Shared screens: lists
  and timers, the A2UI renderer, Launcher and Clipboard. Device store wired in the client comes after
  Device storage ports and Device store, and before Launcher, the A2UI
  renderer and Shared screens: lists and timers. Timer commands from a
  client comes after Timers follow-up and before Shared screens: lists
  and timers. Settings tables can come at any
  time: it needs only Settings and audit log. Sign-in codes kept comes before Admin pages: people and
  devices. See
  [stored means a database table](implementation-kickoff.md#rules-for-a-building-thread).
- **M2, the joined voice path:** one thread runs the real voice, figure
  and feature parts together.
- **M2, the joined screens:** one thread runs the desktop's shared
  screens and the admin pages together on the real server.
- **Early hardware check, by the owner:** one local voice turn on a
  small ARM computer when one is available, and one wake with the
  screen off and one interruption on a real phone. The time to the
  first sound is noted against
  [the speed target](design/technical/voice/README.md#speed-targets).
- **Design: voice enrolment screens:** the screens where a person enrols
  and deletes their voice, drawn and approved before stage 5 builds
  them. See [the work package](implementation-packages.md#design-voice-enrolment-screens).

Each thread checks its own work at its own interface, with fakes or a
test client; a front end is checked against the real server or core.
M1, the two M2 threads, M3 and the release check the parts together.
M2 The joined screens, M3 and the release also check that
no shipped program constructs a fake, against
[the fake inventory](implementation-packages.md#the-fake-inventory).

## Stage 5: milestone 3, the rest of the first release

- **Features:** clipboard, new-email notifications with the approved
  reply, wallpapers, glance bars, device control with window control.
- **Clients:** the household tablet with kiosk mode and the idle
  screen; the Linux glue (tray, global shortcut on Wayland, the GNOME
  extension, the blur crate, notifications from Linux applications).
- **Cards an assistant composes:** A2UI checking and compiling, the rest
  of the catalogue, input sent back.
- **Admin panel:** the features pages whose backend is built in this
  stage: wallpapers, backups, email and clipboard.
- **Media:** the research is done (12 December 2026; see
  [media sources](design/technical/media-sources.md)). The backend thread
  "Media sources" builds OpenSubsonic, Jellyfin and YouTube search (video
  only) for the cards' media player.
- **Providers:** Claude Code and Codex, the cloud speech services.
- **Running it:** Tailscale, updates and backups.
- **Models and notices:** the local speech model and voice, downloaded
  during the server's first set-up, their attribution, and the
  generated Licences screen.
- **Gaps found in the plan audit (December 2026):**
  [Voice enrolment: what is recorded](implementation-packages.md#voice-enrolment-what-is-recorded),
  [Voice enrolment screens](implementation-packages.md#voice-enrolment-screens),
  [Launcher: applications](implementation-packages.md#launcher-applications),
  [Report a bug from the apps](implementation-packages.md#report-a-bug-from-the-apps),
  [Reset and sign out on the clients](implementation-packages.md#reset-and-sign-out-on-the-clients),
  [Push-to-talk message](implementation-packages.md#push-to-talk-message),
  [Accents of the household and a device](implementation-packages.md#accents-of-the-household-and-a-device),
  [Quiet states in the apps](implementation-packages.md#quiet-states-in-the-apps)
  and [Sounds and vibration](implementation-packages.md#sounds-and-vibration).
- **M3, the joined release path:** one thread runs the parts of this
  stage together on the real server, as M1 does for stage 3.

## Stage 6: the release

It starts when every building package of milestones 1 to 3 is merged.
Release candidates from CI stay possible at any time before that.

- The packages of each program, signed with the release key. The final
  candidate is built only when every row of
  [the first release table](design/technical/README.md#first-release)
  works.
- A short guide to install the server and pair the first device.
- One run of the whole product on real hardware, with the final
  candidate: a small ARM computer, the owner's Linux desktop, an
  Android phone and a tablet. The owner records it against that commit.
- A thread opens the release pull request from `develop` into `main`
  and stops. The owner merges it and tags the release.

## The layout

The layout is decided and is in
[the repository layout](design/technical/repository.md#layout), with
the tools.

## Rules for working at the same time

The owner starts and manages the threads himself, and decides how many
run at once and how tests are limited on the machine. This plan gives
the order and what can run at the same time. Each thread is started
with a one-line goal from [the kick-off](implementation-kickoff.md),
which points at its entry in
[the work packages](implementation-packages.md). The owner starts every
thread, to pace how much usage the project takes; no agent starts one
unasked.

- **A thread owns folders.** The `Owns` line of its package names them.
  It may change another package's folders when its own work really
  needs it, in a small change named in the pull request, without asking
  the owner first.
- **Small pull requests, often.** A thread that runs for days opens
  small pull requests often, so its work lands in parts. The owner
  merges them. Long-lived branches are what make parallel work collide.
- **Backend first.** A thread that builds a screen, a page or another
  front end starts only when the backend part it needs is merged, and
  its "Done when" is checked against the real server or core, not the
  mock. Between backend parts, a thread builds against the fake from
  stage 2 and does not wait; the real part is swapped in when it is
  merged. How it is applied (decision 1209):
  - Each admin page package wires its own pages to the real server.
    "Admin panel on the real server" only makes the real server the
    panel's default, so it waits for no Admin backend.
  - The three front-end packages already merged on the mock
    (notification cards and settings view; shared screens: overview and
    timeline; assistant, call and chat) are not reopened. "Shared
    screens in the desktop app" puts them on real data and checks them.
  - "The four cards" is A2UI renderer and bundled layouts, whose catalog
    components are the four cards. It waits for Timer and list messages.
  - The launcher keeps the order of its actions on the device, but it
    also shows running timers, the notification centre and the lists and
    timers, so it waits for their backend and is checked against a test
    server. Clipboard builds its own server part.
  - The sync of timers moves into Timer and list messages, and Timers
    follow-up comes before the screens that show snooze and the running
    timer.
  - Admin backend also carries the feedback reports' messages (list,
    preview, send).
- **Development fakes stay out of releases.** The desktop app's fakes
  (the browser run, and the fake core behind `HEEM_CLIENT_FAKE` and
  `HEEM_CLIENT_WALK`) and the admin panel's mock transport stay for
  development builds and tests only. A release build constructs none of
  them (decision 1210).
- **Gaps found in review become packages.** The backend parts no package
  built, found by the review of pull request 178, were added under the
  "fix all" answer (decisions 1204 and 1211): the people and devices
  messages to Admin backend, the new Admin logs backend and Call
  messages, the admin messages of Wallpapers, Updates and backups,
  New-email notifications and Clipboard, the bars message of Glance
  bars, the fake inventory, and six new packages (Figure files to
  devices, Layout messages, Speaker messages, Desktop set-up on the real
  server, Shared screens on the phone, Admin pages: vault).
- **The machine is shared.** A thread checks and tests only the part it
  touched. Full builds run in CI.
- **Design questions do not stop code.** Where a screen or card has no
  approved design, the thread builds the logic and leaves the look to
  the design thread.

## Keeping track

One table at the end of this document is kept while the work runs: each thread, its pull requests, and whether it is waiting,
building or merged. It is the only place the state of the build is
written down.

## What the owner provides

None of this holds stages 1 to 3, except the first item.

- The Linux machine for the first build task.
- An Android phone and a tablet, for stage 4 onwards. The phone is used
  for the early hardware check. The emulator on the development machine
  covers most of the work before that.
- A small ARM computer, for the early hardware check when one is
  available, and for the release run.
- Accounts. These are done: the keys for OpenRouter, Deepgram,
  ElevenLabs, Cartesia, a Gmail account, the feedback repository and
  Tailscale are set and tested on
  [the development machine](development-machine.md).
- A key to sign releases, made in stage 6.

## Left out of the first release

As the design already says: the voice page, macOS, Windows and iOS,
sealed data and the password manager, a children's role, smart-home
control, long-term memory, other languages, and speech on devices. Also
several accounts on one desktop, with the account switch and the
passcode (decision 1620).

## Verified and assumed

Verified, by reading the design files and every thread that raised a
pull request (1 to 13) on 1 December 2026:

- No design file gives message shapes or database tables. Each part
  designs its own while it is built.
- The component pages are HTML examples with hand-written CSS on the
  tokens. They are the picture each component is checked against.
- Nothing in Rust or TypeScript exists yet. `figures/` holds the Blender
  build scripts; the built figure files are not in git.
- Every tool for the first release is installed on the development
  machine, and every key is set and was tested with a real call.

Assumed:

- A mock bridge is enough to start a screen against. It is not enough
  to finish one: a front end is done only against the real server or
  core (backend first, decided on 9 December 2026).
- The Android emulator is enough for stage 4 until a real device is
  needed for sound.

## Open questions

- What must M3 show instead of "a wallpaper assigned to the desktop"
  (decisions 315 and 2076)?
  Suggested answer: a wallpaper assigned to the household tablet shows
  on it.
- Does M3 build the spoken notification (decision 1519, issue 513)?
  Suggested answer: no. It stays issue 513 with a thread of its own,
  before Signed packages, and M3 leaves the inventory row open.
- Does M3 take the glass trial out of the release workflow?
  Suggested answer: yes, only its job in the release workflow. Removing
  the trial itself stays issue 30.
