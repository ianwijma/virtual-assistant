# Proposal: the implementation plan for the first release

How we get from documents to a first release, with as many threads
working at the same time as the work allows. The design is in
[design/](design/README.md); this document only says in which order it is
built and by whom.

Status: proposal. The owner has not agreed to it yet. The points that
need the owner are under [Open questions](#open-questions).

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
- **Speed before polish.** Few tests, two review rounds at most, and
  what is still open after that becomes a GitHub issue. This is the
  rule in [the repository layout](design/technical/repository.md#review-and-testing).

## The stages

| Stage | What | Threads at once | Ends when |
|---|---|---|---|
| 0 | The owner's decisions | 1 (this one) | The questions below are answered |
| 1 | The set-up | 1 | An empty workspace builds and CI is green |
| 2 | The contracts, the first build task, the research | 3 building, 1 on the owner's machine, 3 to 4 research | Shared types and interfaces are merged, each with a fake |
| 3 | Milestone 1: the walking skeleton | 8 | A paired desktop sends typed text, an assistant calls a tool and the reply shows |
| 4 | Milestone 2: voice, and the first features | 10 to 12 | A person talks to the assistant and the figure answers; notifications, timers and lists work |
| 5 | Milestone 3: the rest of the first release | 10 to 12 | Every piece in [the first release table](design/technical/README.md#first-release) works |
| 6 | The release | 2 to 3 | Builds are published and `develop` is merged into `main` |

The stages overlap. A thread of stage 4 starts as soon as what it needs
is merged, not when stage 3 is declared done.

```text
0 decisions ─┐
1 set-up ────┴─► 2 contracts ──► 3 skeleton ──► 4 voice + features ──► 5 the rest ──► 6 release
                 2 first build task (owner's machine) ──► glass choice ──► launcher (4)
                 2 research ─────────────────────────────► feeds 3, 4 and 5
                 design threads (screens, cards) ────────► feed 4 and 5
```

## Stage 0: the owner's decisions

These are needed before code starts. They are listed under
[Open questions](#open-questions), most with a suggested answer:

- that code may start now;
- the layout and names of the repository;
- the tools the design does not name yet;
- how each program is packaged and published;
- how the first build task reaches the owner's machine;
- how many threads build at once.

One decision sits in another thread and holds part of stage 3:
[pull request 9](https://github.com/ianwijma/virtual-assistant/pull/9),
the agent runtime. Until it is merged, the AI thread builds only behind
the `AiProvider` interface.

## Stage 1: the set-up

One thread, one pull request. Nothing else builds until it is merged,
so it is kept small.

- **The two workspaces.** A Cargo workspace and a pnpm workspace, with
  every crate, package and app of [the layout](#the-layout) created
  empty. Creating them all at once means later threads add code inside
  their own folder and rarely touch a shared file.
- **Shared versions in one place.** Every dependency and its version is
  declared once, at the root of each workspace. A thread that needs a
  new dependency adds one line there.
- **Tools.** Formatting and lint for Rust and TypeScript, the pinned
  Rust version, and one command that runs every check.
- **CI.** On every pull request: formatting, lint, the tests, the
  TypeScript type check, the core built for the browser, and the
  licence check of every dependency. CI does the full builds, so
  threads do not have to.
- **The development machine.** A script that installs what a thread
  needs: the Rust tools, Node and pnpm, the Tauri libraries, and later
  the Android tools and emulator. A shared build cache, so that many
  worktrees do not each compile everything.
- **Rules for agents.** `AGENTS.md` gets a section for implementation:
  how to run the checks, which folders a thread owns, how a contract is
  changed, and that a subagent runs only the tests of the part it
  touched.

## Stage 2: the contracts

Three building threads at once. Each writes interfaces, not features,
and gives every interface a fake that other threads can build against.

| Thread | Delivers |
|---|---|
| C1 Protocol and core interfaces | The message envelope, hello and welcome, the capability record, and the first messages. The interfaces a platform fills in: storage, network, clock, sound. The interfaces between parts: the event log, the permission check, the tool, the AI provider, speech to text, text to speech, the wake word, the speaker match, the audio frame and the figure's pose. In-memory fakes for each. TypeScript types generated from Rust |
| C2 The bridge | The one message interface of the UI, in Rust, built natively and for the browser. The TypeScript package with three adapters: Tauri, the browser worker and a mock with fixture data. One message goes the whole way round |
| C3 Tokens, assets and the UI base | The token source and its generator, the contrast check in CI, the bundled fonts, icons and sounds, the empty component library with the approved CSS wired in, and a gallery page that shows every component |

Running beside them:

- **The first build task,** on the owner's machine: the launcher with
  the glass in two forms, the figure and a long list. See
  [desktop](design/technical/clients/desktop.md#the-first-build-task).
  It ends with the owner's choice of glass. Only the glass layer and
  the launcher wait for it.
- **Research threads,** each started by the owner:
  - the agent runtime (pull request 9, already open);
  - which model finds the wake word and which matches a speaker, with
    their licences;
  - whether `a2ui-express` covers what we need;
  - lining a tag up with the speech.
- **Design threads:** the screens (level 3 of the component library)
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

## Stage 3: milestone 1, the walking skeleton

The thinnest path that is a product: a desktop pairs with the server, a
person types to an assistant, the assistant calls a tool, and the reply
shows. Eight threads, each owning its own folders.

| Thread | Builds | Needs |
|---|---|---|
| S1 Storage and sync | SQLite, the event log, catching up from a position, the refusal of a stale change | C1 |
| S2 Server, identity and pairing | The server program, the connection, people and roles, the permission check, the vault as a plain file, pairing with a code and mDNS | C1 |
| S3 AI and tools | One AI provider, the tool gateway, the assistant record, the typed conversation, and one tool: add an item to a list | C1; pull request 9 for more than one provider |
| S4 Desktop shell | The Tauri 2 project on Linux, the set-up and pairing screens, a chat screen | C2, C3 |
| S5 Core components | The 25 core components in React, from the approved pages | C3 |
| S6 Admin panel | The panel's frame with the core built for the browser, and the first-run set-up | C2, C3 |
| S7 Figure | The `figure` crate: reading a package, the animation layers, built for the browser too. The view in TypeScript with three.js, first on a fake pose | C1 |
| S8 Speech parts | Sound in and out on a device, finding speech, local speech to text, local text to speech. Each behind its interface, tested with recorded sound | C1 |

S7 and S8 are not on the skeleton's path. They start here because
nothing holds them, and stage 4 needs them.

The lead thread joins the parts, runs the path from end to end, and
keeps [the status](#keeping-track) current.

## Stage 4: milestone 2, voice and the first features

A person talks and the figure answers. Threads start as their needs are
merged.

- **Voice:** sound through the server, the conversation loop with
  interruption, summoning, the wake word, the speaker match, echo
  cancelling, reply tags, the character's state, the figure driven by
  the server.
- **Server:** settings and the audit log, notifications, routing,
  approvals, timers, lists, feedback, and the first five modules.
- **UI:** the composed components (in three or four threads, by group),
  the launcher, the notification cards, the settings view, the shared
  screens.
- **Android:** the app shell from the same Tauri project, the Kotlin
  voice service, notifications.
- **Admin panel:** its pages, a few per thread.

## Stage 5: milestone 3, the rest of the first release

- **Features:** clipboard, new-email notifications, wallpapers, glance
  bars, device control.
- **Clients:** the household tablet with kiosk mode and the idle
  screen; the Linux glue (tray, global shortcut on Wayland, the GNOME
  extension, the blur crate, window control).
- **Screens an assistant sends:** A2UI checking and compiling, the
  catalogue, the cards.
- **Providers:** Claude Code and Codex, the cloud speech services.
- **Running it:** Tailscale, updates and backups, the ARM build.

## Stage 6: the release

- The packages of each program, signed.
- A short guide to install the server and pair the first device.
- One run of the whole product on real hardware: a small ARM computer,
  the owner's Linux desktop, an Android phone and a tablet.
- `develop` is merged into `main`.

## The layout

The tree in [the repository layout](design/technical/repository.md#layout),
with the folder names made final and four additions:

```text
crates/
  protocol/  core/  modules/  voice/  ai/  tailnet/
  figure/        # loads, poses and moves the character
  bridge/  bridge-wasm/
packages/
  ui/  screens/  bridge/  tokens/
  figure-view/   # draws the figure with three.js
apps/
  server/  client/  web-admin/
  gallery/       # shows every component; for development only
tokens/          # the token source, apart from the code
assets/          # fonts, icons, sounds and the logo
figures/         # the figure build scripts, as now
tools/           # the token generator and other build steps
docs/
```

`apps/web-voice/` is created after the first release.

## Rules for working at the same time

- **A thread owns folders.** Its brief names them. It does not edit
  another thread's folders; it asks for a contract change instead.
- **Small pull requests, merged often.** A thread that runs for days
  merges its work in parts. Long-lived branches are what make parallel
  work collide.
- **Build against the fake.** A thread does not wait for another
  thread's real part. It uses the fake from stage 2, and the lead
  swaps the real part in.
- **The machine is shared.** A thread checks and tests only the part it
  touched. Full builds run in CI. The lead runs a full build locally
  only when CI cannot.
- **One lead.** The lead thread writes each brief from this plan and
  the design files, merges, runs the path from end to end, and puts
  questions to the owner. Every other thread reports its questions to
  the lead.
- **Design questions do not stop code.** Where a screen or card has no
  approved design, the thread builds the logic and leaves the look to
  the design thread.

## Keeping track

The lead keeps one table at the end of this document while the work
runs: each thread, its pull requests, and whether it is waiting,
building or merged. It is the only place the state of the build is
written down.

## What the owner provides

None of this holds stages 1 to 3, except the first item.

- The Linux machine for the first build task.
- An Android phone and a tablet, for stage 4 onwards. The emulator on
  the development machine covers most of the work before that.
- A small ARM computer for the release run.
- Accounts: an AI provider for stage 3 (OpenRouter, or a machine that
  runs Ollama); Deepgram, ElevenLabs and Cartesia for stage 5; a mail
  account with an app password; a GitHub token for feedback; a
  Tailscale account.
- A key to sign releases, made in stage 6.

## Left out of the first release

As the design already says: the voice page, macOS, Windows and iOS,
sealed data and the password manager, a children's role, smart-home
control, long-term memory, other languages, and speech on devices.

## Verified and assumed

Verified, by reading the design files and every thread that raised a
pull request (1 to 13) on 1 December 2026:

- No design file gives message shapes or database tables. Each part
  designs its own while it is built.
- The component pages are HTML examples. Their CSS is class-based, uses
  only tokens, and can be imported by React components as it is.
- Nothing in Rust or TypeScript exists yet. `figures/` holds the Blender
  build scripts; the built figure files are not in git.
- The Rust tools, the Android tools and the emulator are not installed
  on the development machine.

Assumed:

- The development machine (16 processors, 46 GB) carries eight building
  threads when full builds run in CI.
- A mock bridge is enough to build screens against. The design does not
  say so, but it follows from the UI being a presentation layer.
- The Android emulator is enough for stage 4 until a real device is
  needed for sound.

## Open questions

Each is also in [the open questions list](open-questions.md).

- Agree to this proposal: the stages, the three milestones, and the
  rules for working at the same time.
- How does the first build task reach the owner's Linux machine? The
  threads run on the development machine. Either the owner's machine is
  linked so that a thread runs on it, or a thread builds the program
  and the owner downloads and starts it.
- Reading: planning is finished far enough for code to start. The rule
  "no code before planning is finished" in the repository layout ends
  when this plan is agreed.
- Does the first build task still come before everything else?
  Suggested answer: no. It runs beside stages 1 and 2, since only the
  glass layer and the launcher wait for its outcome.
- The layout of the repository, with the names of its folders.
  Suggested answer: [the layout](#the-layout) above.
- Which tools does the project use where the design names none?
  Suggested answer: Vite and React 19; Vitest for the few TypeScript
  tests; Biome for TypeScript formatting and lint; rustfmt and Clippy
  for Rust; `cargo-deny` for the licence check; GitHub Actions for CI;
  our own gallery page in place of Storybook.
- May the React components import the approved CSS of the component
  pages as it is? Suggested answer: yes. The CSS files move into the
  component library and the example pages point at them there, so the
  look is the approved one and exists once.
- How is each program packaged and published for the first release?
  Suggested answer: all from GitHub releases. The server as one program
  for x86-64 and ARM64 with a systemd unit, and as a container image.
  The desktop app as an AppImage and a `.deb`. The Android app as a
  signed APK. No app store for the first release.
- How many threads build at once on the development machine? Suggested
  answer: eight at most, with full builds in CI, and fewer if the
  machine slows down.
- What does the walking skeleton use for AI before pull request 9 is
  decided? Suggested answer: one provider, OpenRouter or Ollama, called
  with `genai` behind the `AiProvider` interface. It is kept or
  replaced when the agent runtime is decided.
