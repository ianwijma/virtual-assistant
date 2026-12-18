# Kick-off: when each thread can start, and its goal

How the owner starts the threads of
[the implementation plan](implementation-plan.md). Each thread gets a
goal of one line. The goal points at the thread's entry in
[the work packages](implementation-packages.md) and at the rules below,
so the line stays short and the thread can work until the goal is
reached.

Status: agreed by the owner on 1 December 2026, with the plan.

## How to use it

- Start a thread when everything under its "Start when" holds. It is the
  same list as the "Needs" of its package.
- Paste the goal as it is. Nothing else is needed.
- Every goal names `$project-lead`. It loads the owner's project lead
  skill, so the thread acts as lead and hands the work to subagents.
- A goal covers its own package and nothing else. The thread stops when
  that package is done.
- The owner starts every thread himself, to pace how much runs at once.
- Threads in one wave can all run at the same time.
- A later wave does not wait for the whole wave before it. Each thread
  waits only for what it names.
- Backend first (9 December 2026) made several front-end threads wait
  for a backend part, so some now start later than their wave. The
  "Start when" line holds, not the wave.

## Rules for a building thread

A goal that says "by the rules" means these.

1. **Read first.** `AGENTS.md`, your entry in the work packages, the
   design files it names, and
   [the development machine](development-machine.md).
2. **Branch from `develop`.** Fetch first. Work in the folders the
   `Owns` line of your package names.
3. **Another package's folders may be changed when your work really
   needs it.** Keep the change small, name it in the pull request, and do
   not ask the owner first. A change to a shared
   interface goes in a small pull request of its own, merged before the
   work that needs it. See
   [how a contract changes](implementation-plan.md#how-a-contract-changes-later).
4. **Shared roots have one owner.** The entry points of an app or a
   crate (`main.rs`, `lib.rs`, the router, the app's root component) are
   wired by the package that owns that root, and the server's database
   migrations by the package that owns `apps/server/migrations`. Add
   your own module or migration folder, and ask for the wiring through a
   small pull request of its own. A new dependency is the exception:
   add its line at the root in your own pull request, in alphabetical
   order. Only a change to an existing version goes in a small pull
   request of its own.
5. **Stored means a database table.** State the server or a client keeps
   is stored in its database, in tables the package names, one or
   several per package, so that a restart loses nothing. The event table
   only records that something happened. It is not where things are
   stored. Only state that is sent and forgotten, where losing it on a
   restart does no harm (a connection, a buffer, a cache that can be
   rebuilt), may live in memory, and the package says so: "kept in
   memory, forgotten on restart". An example: a
   notification held back by quiet hours must still be delivered when
   the quiet hours end, also when the server restarted in between.
   Secrets go in the vault, and large files (pictures, models) in the
   data folder, with their record in a table. Voice recordings are the
   exception: they are blobs in tables. A package that keeps
   state adds its own migration folder. The building thread chooses the
   table names, in the plan or during the build. The owner reviews them
   in the pull request and does not decide them up front.

   **Tables are modular, like the code.** A table is shaped so a later
   feature can add to it without rebuilding it. Where there may be more
   than one of something later (the answers to a notification, the
   phrases of an assistant), it gets a table of its own with a row each,
   not a single column. A module keeps its own tables. Another module
   refers to them by key and adds its own table, not columns in someone
   else's.
6. **Backend first.** A thread that builds a screen, a page or another
   front end starts only when the backend part it needs is merged, and
   checks its "Done when" against the real server or core, not the mock.
   Between backend parts, build against the fakes and do not wait for
   another thread's real part.
7. **Test little.** Write the tests the change needs to be trusted. Run
   only the checks of the part you touched; CI runs the rest.
8. **Design gaps do not stop you.** Where a decision is missing, register
   it as an open question with a suggested answer, build the logic, and
   carry on. Ask the owner through the question input only when you
   cannot go further without the answer.
9. **Work in parts.** Open small pull requests into `develop`, often.
   Each one is reviewed by Sol, or by Claude Sonnet or Opus when
   Sol cannot run, and fixed, in two or three rounds,
   before the owner sees it; fewer when a round finds nothing major.
   The rest follows "Commits and pull requests" in `AGENTS.md`:
   planning questions go to the open questions list, code findings to
   GitHub issues, and a finding that blocks waits for the owner.
10. **Do not merge.** The owner reviews the output, answers the open
   questions and merges. A thread merges its own pull request only when
   the owner says so. Put those questions to the owner through the
   question input.
11. **Show what a person sees.** Show every visual change as an image,
    before and after side by side, in the thread and in the pull
    request. Use a film only where it is really needed, such as for
    movement.
12. **Update the build plan page.** Bring your part up to date on
    [the Heem Build Plan](#the-build-plan-page) when your pull request
    is ready, and again when it is merged.
13. **You are done** when the "Done when" of your package holds on your
    branch, CI passes, the build plan page is up to date and the pull
    request is ready for the owner. Say what you verified and what you
    did not.

## Rules for a research thread

1. Read `AGENTS.md`, your entry in the work packages and its design
   files. Keys for the paid services are on
   [the development machine](development-machine.md); spend little.
2. Measure where you can, and read where you cannot.
3. Report as `AGENTS.md` asks: mostly visual, little text, ending with a
   recommendation.
4. Put the choice to the owner through the question input. Record the
   answer in the design file and in `docs/decisions.md`, and remove the
   question.
5. Open a pull request into `develop` and have it reviewed. The owner
   merges it.
6. Update [the build plan page](#the-build-plan-page), as a building
   thread does.

## Rules for a design thread

Follow "Previews" and "Design work" in `AGENTS.md`: narrow to wide,
several designs of one thing first, a preview before every question,
four items at a time. Update
[the build plan page](#the-build-plan-page), as a building thread does.

## The build plan page

The Heem Build Plan is a page that shows every part of the plan and
what can start next:
<https://artifact.wijma.cloud/page/fo0i8qsc>. Every thread keeps
its own part on it up to date, so the owner sees the state of the build
in one place.

- The page is on the owner's own Personal Artifacts server, with the id
  `fo0i8qsc`. Any thread on the development machine can read and change
  it with the `pa` tool, on any provider.
- This is the only build plan page. The old page on claude.ai is
  retired and out of date. Do not read it, update it or copy from it,
  also when a prompt or an older note still links to it.
- The page has no source in the repository. The published page is the
  source: fetch it with `pa pull fo0i8qsc --out <folder> --json`, change
  the `index.html` in that folder with the file tools, and publish it
  again with `pa publish <folder>/index.html --id fo0i8qsc --json`.
- Read the page first and build on the version that is there. Another
  thread may have changed it since you last looked.
- Change only your own part: its state, and the link to your pull
  request. When your package changed what the part builds, owns or
  needs, bring that in step with
  [the work packages](implementation-packages.md) too.
- Update it when your pull request is ready for the owner, and again
  when it is merged. A part with `"merged": true` in the page's data
  shows as merged, and what waits for it shows as able to start.
- Do not redraw or rewrite the page.
- Publish to the same address, always with `--id fo0i8qsc`. Without
  the id a second page is made. Do not make a second page.

## Wave 0: can start now

9 threads, one of them already running. These do not wait for the plan
to be agreed.

### Research: agent runtime

Start when: now. Part of stage 2.

No new thread. It continues in its own thread, pull request 9, and waits
for the owner's answers there.

### Research: speaker model

Start when: now. Part of stage 2.

```text
Using $project-lead, finish only "Research: speaker model" in docs/implementation-packages.md by the research rules in docs/implementation-kickoff.md, until the owner has chosen from your finding and it is recorded in the design, in a pull request ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Research: a2ui-express

Start when: now. Part of stage 2.

```text
Using $project-lead, finish only "Research: a2ui-express" in docs/implementation-packages.md by the research rules in docs/implementation-kickoff.md, until the owner has chosen from your finding and it is recorded in the design, in a pull request ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Research: tag timing

Start when: now. Part of stage 2.

```text
Using $project-lead, finish only "Research: tag timing" in docs/implementation-packages.md by the research rules in docs/implementation-kickoff.md, until the owner has chosen from your finding and it is recorded in the design, in a pull request ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Research: media sources

Start when: done. Part of stage 5.

No thread. The owner chose from the finding, and it is recorded in
[media sources](design/technical/media-sources.md).

### Design: overview and timeline screens

Start when: now. Part of stage 2.

```text
Using $project-lead, finish only "Design: overview and timeline screens" in docs/implementation-packages.md by the design rules in docs/implementation-kickoff.md, until the owner has approved every screen from a preview and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Design: assistant, call and chat screens

Start when: now. Part of stage 2.

```text
Using $project-lead, finish only "Design: assistant, call and chat screens" in docs/implementation-packages.md by the design rules in docs/implementation-kickoff.md, until the owner has approved every screen from a preview and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Design: lists and timers screens

Start when: now. Part of stage 2.

```text
Using $project-lead, finish only "Design: lists and timers screens" in docs/implementation-packages.md by the design rules in docs/implementation-kickoff.md, until the owner has approved every screen from a preview and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Design: the four cards

Start when: now. Part of stage 2.

```text
Using $project-lead, finish only "Design: the four cards" in docs/implementation-packages.md by the design rules in docs/implementation-kickoff.md, until the owner has approved every card from a preview and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

## Before wave 1: the owner's two decisions

No thread. Both were made on 1 December 2026, so wave 1 waits only for
pull request 14 to be merged.

### Code may start

Start when: done. Part of stage 0.

No thread. The owner decided this.

### The plan

Start when: done. Part of stage 0.

No thread. The owner agreed to it.

## Wave 1

2 threads.

### Set-up

Start when: the plan is agreed and pull request 14 is merged. Part of
stage 1.

```text
Using $project-lead, finish only every work package of "Stage 1: Set-up" in docs/implementation-packages.md in one pull request, by the rules in docs/implementation-kickoff.md, until `just check` and CI pass and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### First build task

Start when: the plan is agreed. Publishing needs the set-up merged. Part
of stage 2.

```text
Using $project-lead, finish only the work package "First build task" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until a release candidate with both forms of the glass is on GitHub, the owner's choice is recorded in the design, and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

## Wave 2

2 threads.

### C1 Protocol and core interfaces

Start when: these are merged: Set-up. Part of stage 2.

```text
Using $project-lead, finish only the work package "C1 Protocol and core interfaces" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### C3 Tokens, assets and the UI base

Start when: these are merged: Set-up. Part of stage 2.

```text
Using $project-lead, finish only the work package "C3 Tokens, assets and the UI base" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

## Wave 3

7 threads.

### C2 The bridge

Start when: these are merged: Set-up, the envelope pull request of C1
Protocol and core interfaces. Part of stage 2.

```text
Using $project-lead, finish only the work package "C2 The bridge" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### S1 Storage and sync

Start when: these are merged: C1 Protocol and core interfaces. Part of
stage 3.

```text
Using $project-lead, finish only the work package "S1 Storage and sync" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### S2 Server, identity and pairing

Start when: these are merged: C1 Protocol and core interfaces. Part of
stage 3.

```text
Using $project-lead, finish only the work package "S2 Server, identity and pairing" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### S3 AI and tools

Start when: these are merged: C1 Protocol and core interfaces. Part of
stage 3.

```text
Using $project-lead, finish only the work package "S3 AI and tools" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### S5 Core components

Start when: these are merged: C3 Tokens, assets and the UI base. Part of
stage 3.

```text
Using $project-lead, finish only the work package "S5 Core components" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### S7 Figure

Start when: these are merged: C1 Protocol and core interfaces. Part of
stage 3.

```text
Using $project-lead, finish only the work package "S7 Figure" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### S8 Speech parts

Start when: these are merged: C1 Protocol and core interfaces. Part of
stage 3.

```text
Using $project-lead, finish only the work package "S8 Speech parts" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

## Wave 4

17 threads, and Settings tables, which runs in the Device store thread.

### S4 Desktop shell

Start when: these are merged: C2 The bridge, C3 Tokens, assets and the UI
base. Part of stage 3.

```text
Using $project-lead, finish only the work package "S4 Desktop shell" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### S6 Admin panel

Start when: these are merged: C2 The bridge, C3 Tokens, assets and the UI
base. Part of stage 3.

```text
Using $project-lead, finish only the work package "S6 Admin panel" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Voice loop

Start when: these are merged: S3 AI and tools, S8 Speech parts. Part of
stage 4.

```text
Using $project-lead, finish only the work package "Voice loop" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Wake word

Start when: these are merged: S8 Speech parts. Part of stage 4.

```text
Using $project-lead, finish only the work package "Wake word" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Speaker match

Start when: these are merged: S8 Speech parts, Research: speaker model.
Part of stage 4.

```text
Using $project-lead, finish only the work package "Speaker match" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Echo cancelling

Start when: these are merged: S8 Speech parts. Part of stage 4.

```text
Using $project-lead, finish only the work package "Echo cancelling" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Settings and audit log

Start when: these are merged: S1 Storage and sync, S2 Server, identity and
pairing. Part of stage 4.

```text
Using $project-lead, finish only the work package "Settings and audit log" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Settings tables

Start when: these are merged: Settings and audit log. Run from the
Device store thread, in a pull request of its own. Part of stage 4.

```text
Using $project-lead, finish only the work package "Settings tables" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Notifications and routing

Start when: these are merged: S1 Storage and sync, S2 Server, identity and
pairing. Part of stage 4.

```text
Using $project-lead, finish only the work package "Notifications and routing" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Composed components: frames and settings

Start when: these are merged: S5 Core components. Part of stage 4.

```text
Using $project-lead, finish only the work package "Composed components: frames and settings" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Composed components: notifications and conversation

Start when: these are merged: S5 Core components. Part of stage 4.

```text
Using $project-lead, finish only the work package "Composed components: notifications and conversation" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Composed components: tools

Start when: these are merged: S5 Core components. Part of stage 4.

```text
Using $project-lead, finish only the work package "Composed components: tools" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Ollama provider

Start when: these are merged: S3 AI and tools. Part of stage 4.

```text
Using $project-lead, finish only the work package "Ollama provider" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Claude Code and Codex

Start when: these are merged: S3 AI and tools, Research: agent runtime,
Admin backend, Admin panel on the real server. Part of stage 5.

```text
Using $project-lead, finish only the work package "Claude Code and Codex" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

The owner allows this thread to merge every pull request of this package
itself, once CI passes and the review rounds find nothing major.

### Cloud speech

Start when: these are merged: S8 Speech parts. Its two referral link pull
requests also wait for: Admin pages: assistants, AI and speech. Part of
stage 5.

```text
Using $project-lead, finish only the work package "Cloud speech" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Tailscale

Start when: these are merged: S2 Server, identity and pairing. Part of
stage 5.

```text
Using $project-lead, finish only the work package "Tailscale" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Models and notices

Start when: these are merged: Set-up, C3 Tokens, assets and the UI base,
S8 Speech parts. Part of stage 5.

```text
Using $project-lead, finish only the work package "Models and notices" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Sign-in codes kept

Start when: these are merged: S2 Server, identity and pairing. Part of
stage 4.

```text
Using $project-lead, finish only the work package "Sign-in codes kept" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

## Wave 5

26 threads. Some start later than this wave; their "Start when" line
holds.

### OpenRouter without genai

Start when: these are merged: Ollama provider. Part of stage 4.

```text
Using $project-lead, finish only the work package "OpenRouter without genai" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Voices kept

Start when: these are merged: Speaker match. Part of stage 4.

```text
Using $project-lead, finish only the work package "Voices kept" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Assistant voice and character

Start when: these are merged: S3 AI and tools, Wake word. Part of stage 4.

```text
Using $project-lead, finish only the work package "Assistant voice and character" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Request timelines kept

Start when: these are merged: Voice loop. Part of stage 4.

```text
Using $project-lead, finish only the work package "Request timelines kept" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Device storage ports

Start when: these are merged: C1 Protocol and core interfaces, S1
Storage and sync. Part of stage 4.

```text
Using $project-lead, finish only the work package "Device storage ports" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Device store

Start when: these are merged: S1 Storage and sync, S4 Desktop shell,
Device storage ports. Part of stage 4.

```text
Using $project-lead, finish only the work package "Device store" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Device store wired in the client

Start when: these are merged: Device store, S4 Desktop shell. Part of
stage 4.

```text
Using $project-lead, finish only the work package "Device store wired in the client" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### M1 The joined path

Start when: these are merged: S1 Storage and sync, S2 Server, identity and
pairing, S3 AI and tools, S4 Desktop shell, S6 Admin panel. Part of
stage 3.

```text
Using $project-lead, finish only the work package "M1 The joined path" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Summoning

Start when: these are merged: Voice loop. Part of stage 4.

```text
Using $project-lead, finish only the work package "Summoning" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Reply tags and character state

Start when: these are merged: Voice loop, S7 Figure. Part of stage 4.

```text
Using $project-lead, finish only the work package "Reply tags and character state" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Approvals

Start when: these are merged: Notifications and routing, S3 AI and tools.
Part of stage 4.

```text
Using $project-lead, finish only the work package "Approvals" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Timers and reminders

Start when: these are merged: Notifications and routing. Part of stage 4.

```text
Using $project-lead, finish only the work package "Timers and reminders" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Feedback

Start when: these are merged: Notifications and routing. Part of stage 4.

```text
Using $project-lead, finish only the work package "Feedback" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Notification cards and settings view

Start when: these are merged: S4 Desktop shell, Composed components:
frames and settings, Composed components: notifications and
conversation, Notifications and routing, Settings and audit log. Part
of stage 4. Merged on the mock; Shared screens in the desktop app puts
it on the real server.

```text
Using $project-lead, finish only the work package "Notification cards and settings view" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Shared screens: overview and timeline

Start when: these are merged: Composed components: frames and settings,
Composed components: notifications and conversation, Composed
components: tools, Design: overview and timeline screens, Notifications
and routing. Part of stage 4. Merged on the mock; Shared screens in the
desktop app puts it on the real server.

```text
Using $project-lead, finish only the work package "Shared screens: overview and timeline" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Shared screens: assistant, call and chat

Start when: these are merged: Composed components: frames and settings,
Composed components: notifications and conversation, S7 Figure, Design:
assistant, call and chat screens, M1 The joined path, Voice loop. Part
of stage 4. Merged on the mock; Shared screens in the desktop app puts
it on the real server.

```text
Using $project-lead, finish only the work package "Shared screens: assistant, call and chat" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Android shell

Start when: these are merged: S4 Desktop shell, M1 The joined path.
Part of stage 4.

```text
Using $project-lead, finish only the work package "Android shell" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Admin pages: people and devices

Start when: these are merged: S6 Admin panel, Composed components: frames
and settings, Composed components: tools, Sign-in codes kept, Admin
backend, Admin panel on the real server. Part of stage 4.

```text
Using $project-lead, finish only the work package "Admin pages: people and devices" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Admin pages: assistants, AI and speech

Start when: these are merged: S6 Admin panel, Composed components: frames
and settings, Composed components: tools, Admin backend, Admin panel on
the real server, Assistant voice and character. Part of stage 4. Its
pull requests 175 and 177 are held until Admin backend is merged.

```text
Using $project-lead, finish only the work package "Admin pages: assistants, AI and speech" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Admin pages: features

Start when: these are merged: S6 Admin panel, Composed components: frames
and settings, Composed components: tools, Admin backend, Admin panel on
the real server, Timer and list messages. Part of stage 4. Its pull
requests 167 and 168 are held until Admin backend is merged.

```text
Using $project-lead, finish only the work package "Admin pages: features" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Admin pages: a member's own things

Start when, part 1: these are merged: M1 The joined path, S6 Admin panel,
Composed components: frames and settings, Composed components: tools,
Admin backend, Admin panel on the real server. Part 2 starts when
"Admin pages: people and devices" and "Admin pages: assistants, AI and
speech" are merged too. Part of stage 4. Pull request 166 holds the
decisions and questions only.

```text
Using $project-lead, finish only the work package "Admin pages: a member's own things" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Wallpapers

Start when: these are merged: Settings and audit log, Admin backend. Part
of stage 5.

```text
Using $project-lead, finish only the work package "Wallpapers" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Device control

Start when: these are merged: S3 AI and tools, S4 Desktop shell, Voice
wired in the server, Desktop voice. Part of stage 5.

```text
Using $project-lead, finish only the work package "Device control" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Linux glue

Start when: these are merged: S4 Desktop shell. Part of stage 5.

```text
Using $project-lead, finish only the work package "Linux glue" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Updates and backups

Start when: these are merged: Set-up, S1 Storage and sync, Notifications
and routing, Admin backend. Part of stage 5.

```text
Using $project-lead, finish only the work package "Updates and backups" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Design: voice enrolment screens

Start when: these are merged: Speaker match. Part of stage 4.

```text
Using $project-lead, finish only "Design: voice enrolment screens" in docs/implementation-packages.md by the design rules in docs/implementation-kickoff.md, until the owner has approved every screen from a preview and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

## Wave 6

27 threads. Some start later than this wave; their "Start when" line
holds.

### Voice wired in the server

Start when: these are merged: Voice loop, Reply tags and character
state, Speaker match, Voice parts wired with their stores, S2 Server,
identity and pairing. Part of stage 4.

```text
Using $project-lead, finish only the work package "Voice wired in the server" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Desktop voice

Start when: these are merged: S4 Desktop shell, S8 Speech parts, Echo
cancelling, Voice wired in the server. Part of stage 4.

```text
Using $project-lead, finish only the work package "Desktop voice" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Desktop listening setting

Start when: these are merged: S4 Desktop shell, Desktop voice. Part of
stage 4.

```text
Using $project-lead, finish only the work package "Desktop listening setting" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Harness instructions

Start when: these are merged: S3 AI and tools, Assistant voice and
character. Part of stage 4.

```text
Using $project-lead, finish only the work package "Harness instructions" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Admin logs backend

Start when: these are merged: S2 Server, identity and pairing, Request
timelines kept, Settings and audit log, Voice parts wired with their
stores, Admin backend. Part of stage 4.

```text
Using $project-lead, finish only the work package "Admin logs backend" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Call messages

Start when: these are merged: Voice loop, Summoning, S2 Server, identity
and pairing, Voice wired in the server. Part of stage 4.

```text
Using $project-lead, finish only the work package "Call messages" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Notifications wired in the server

Start when: these are merged: Notifications and routing, Settings and
audit log, Approvals, Feedback. Part of stage 4.

```text
Using $project-lead, finish only the work package "Notifications wired in the server" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Device form at sign-in

Start when: these are merged: S2 Server, identity and pairing,
Notifications and routing, Notifications wired in the server. Part of
stage 4.

```text
Using $project-lead, finish only the work package "Device form at sign-in" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Figure files to devices

Start when: these are merged: S2 Server, identity and pairing, S7
Figure, Assistant voice and character, Device store. Part of stage 4.

```text
Using $project-lead, finish only the work package "Figure files to devices" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Layout messages

Start when: these are merged: S2 Server, identity and pairing, S1
Storage and sync. Part of stage 4.

```text
Using $project-lead, finish only the work package "Layout messages" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Speaker messages

Start when: these are merged: Speaker match, Voices kept, Voice parts
wired with their stores, Admin backend, Voice wired in the server. Part
of stage 4.

```text
Using $project-lead, finish only the work package "Speaker messages" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Desktop set-up on the real server

Start when: these are merged: S4 Desktop shell, S2 Server, identity and
pairing, Admin backend, Rooms list message. Part of stage 4.

```text
Using $project-lead, finish only the work package "Desktop set-up on the real server" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Rooms list message

Start when: these are merged: S2 Server, identity and pairing. Part of
stage 4.

```text
Using $project-lead, finish only the work package "Rooms list message" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Admin pages: vault

Start when: these are merged: S6 Admin panel, Composed components: frames
and settings, Composed components: tools, Admin backend, Admin panel on
the real server. Part of stage 4.

```text
Using $project-lead, finish only the work package "Admin pages: vault" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Timers follow-up

Start when: these are merged: Timers and reminders, Timer and list
messages, Notifications wired in the server. Part of stage 4.

```text
Using $project-lead, finish only the work package "Timers follow-up" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Admin backend

Start when: these are merged: M1 The joined path, S2 Server, identity and
pairing, S3 AI and tools, S8 Speech parts, Settings and audit log,
Assistant voice and character, Feedback, Sign-in codes kept. Part of
stage 4.

```text
Using $project-lead, finish only the work package "Admin backend" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Speech engines in the server

Start when: these are merged: S2 Server, identity and pairing, S8 Speech
parts, Settings and audit log, Admin backend. Part of stage 4.

```text
Using $project-lead, finish only the work package "Speech engines in the server" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Admin panel on the real server

Start when: these are merged: S6 Admin panel, M1 The joined path. Part of
stage 4.

```text
Using $project-lead, finish only the work package "Admin panel on the real server" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Shared screens in the desktop app

Start when: these are merged: Shared screens: overview and timeline,
Shared screens: assistant, call and chat, Notification cards and
settings view, M1 The joined path, Notifications and routing, Settings
and audit log, Device store, Notifications wired in the server, Call
messages, Timer and list messages, Reply tags and character state,
Figure driven by the server, Figure files to devices, Admin backend,
Voice wired in the server, Desktop voice. Part of stage 4.

```text
Using $project-lead, finish only the work package "Shared screens in the desktop app" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Voice parts wired with their stores

Start when: these are merged: Voices kept, Summoning, Wake word, Speaker
match. Part of stage 4.

```text
Using $project-lead, finish only the work package "Voice parts wired with their stores" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Figure driven by the server

Start when: these are merged: S7 Figure, Reply tags and character state.
Part of stage 4.

```text
Using $project-lead, finish only the work package "Figure driven by the server" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Android voice service

Start when: these are merged: Android shell, Voice loop, Wake word,
Summoning, Voice parts wired with their stores, Notifications wired in
the server, Voice wired in the server, Echo cancelling. Part of stage 4.

```text
Using $project-lead, finish only the work package "Android voice service" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### New-email notifications

Start when: these are merged: Notifications and routing, S3 AI and tools,
Approvals, Admin backend. Part of stage 5.

```text
Using $project-lead, finish only the work package "New-email notifications" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Lists

Start when: these are merged: S1 Storage and sync, Device store. Part of
stage 4.

```text
Using $project-lead, finish only the work package "Lists" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Launcher

Start when: these are merged: S4 Desktop shell, Composed components:
tools, Device store, Device store wired in the client, Timer and list
messages, Timers follow-up, Notifications wired in the server, Shared screens in the desktop app;
and the owner's glass choice from First build task is recorded. Part of
stage 4.

```text
Using $project-lead, finish only the work package "Launcher" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### A2UI renderer and bundled layouts

Start when: these are merged: S5 Core components, C2 The bridge, Device
store, Device store wired in the client, Design: the four cards, Design:
lists and timers screens, Timer and list messages, Layout messages,
Timers follow-up. Part of stage 4.

```text
Using $project-lead, finish only the work package "A2UI renderer and bundled layouts" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Admin pages: logs

Start when: these are merged: S6 Admin panel, Composed components: frames
and settings, Composed components: tools, Admin logs backend, Admin
panel on the real server. Part of stage 4.

```text
Using $project-lead, finish only the work package "Admin pages: logs" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

## Wave 7

9 threads. Some start later than this wave; their "Start when" line
holds.

### Media sources

Start when: these are merged: Research: media sources, Admin backend, S3
AI and tools. Part of stage 5.

```text
Using $project-lead, finish only the work package "Media sources" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Timer and list messages

Start when: these are merged: Timers and reminders, Lists, S1 Storage and
sync, S2 Server, identity and pairing. Part of stage 4.

```text
Using $project-lead, finish only the work package "Timer and list messages" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Timer commands from a client

Start when: these are merged: Timers and reminders, Timer and list
messages, Timers follow-up. Part of stage 4.

```text
Using $project-lead, finish only the work package "Timer commands from a client" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Clipboard

Start when: these are merged: S1 Storage and sync, Approvals, Launcher,
Device store, Admin backend; the Wayland and GNOME watching also waits
for Linux glue. Part of stage 5.

```text
Using $project-lead, finish only the work package "Clipboard" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Glance bars

Start when: these are merged: Timers and reminders, Notifications and
routing, Lists, Timer and list messages. Part of stage 5.

```text
Using $project-lead, finish only the work package "Glance bars" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### M2 The joined voice path

Start when: these are merged: M1 The joined path, Voice loop, Summoning,
Wake word, Speaker match, Echo cancelling, Figure driven by the server,
Notifications and routing, Timers and reminders, Lists, Voices kept,
Assistant voice and character, Voice parts wired with their stores,
Voice wired in the server, Desktop voice, Desktop listening setting.
Part of stage 4.

```text
Using $project-lead, finish only the work package "M2 The joined voice path" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Launcher: applications

Start when: these are merged: Launcher, Device store. Part of stage 5.

```text
Using $project-lead, finish only the work package "Launcher: applications" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Report a bug from the apps, part 1

Start when: these are merged: Feedback, Notifications wired in the
server. Part of stage 5. Part 2 is in wave 10.

```text
Using $project-lead, finish only part 1 of the work package "Report a bug from the apps" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until the "Done when" of part 1 holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Push-to-talk message

Start when: these are merged: Summoning, Voice wired in the server,
Desktop voice, Desktop listening setting. Part of stage 5.

```text
Using $project-lead, finish only the work package "Push-to-talk message" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

## Wave 8

4 threads, and a check by the owner.

### Admin pages: features of milestone 3

Start when: these are merged: Admin pages: features, Wallpapers, Updates
and backups, New-email notifications, Clipboard. Part of stage 5.

```text
Using $project-lead, finish only the work package "Admin pages: features of milestone 3" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Early hardware check

Start when: these are merged: M2 The joined voice path, Android voice
service. Part of stage 4.

No thread. The owner does this.

### Shared screens: lists and timers

Start when: these are merged: A2UI renderer and bundled layouts, Lists,
Timers and reminders, Timer and list messages, Timers follow-up, Timer
commands from a client, Shared
screens in the desktop app, S4 Desktop shell, Composed components: frames and settings,
Design: lists and timers screens, Device store, Device store wired in the
client. Part of stage 4.

```text
Using $project-lead, finish only the work package "Shared screens: lists and timers" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Household tablet

Start when: these are merged: Android shell, Android voice service,
Shared screens: overview and timeline, Shared screens: assistant, call
and chat, Shared screens in the desktop app, S7 Figure, Figure driven by
the server, Reply tags and character state, Figure files to devices,
Settings and audit log, Glance bars, Wallpapers, Voice parts wired with
their stores, Speaker messages. Part of stage 5.

```text
Using $project-lead, finish only the work package "Household tablet" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Cards an assistant composes

Start when: these are merged: S3 AI and tools, A2UI renderer and bundled
layouts, Shared screens in the desktop app, New-email notifications,
Feedback, Approvals, Research: a2ui-express, Design: the four cards,
Media sources; and
the owner
has answered the two [a2ui] questions under "Described screens" in the
open questions list. Part of stage 5.

```text
Using $project-lead, finish only the work package "Cards an assistant composes" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

## Wave 9

1 thread.

### Shared screens on the phone

Start when: these are merged: Android shell, Shared screens in the
desktop app, Shared screens: lists and timers, Admin backend, Figure
files to devices. Part of stage 4.

```text
Using $project-lead, finish only the work package "Shared screens on the phone" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

## Wave 10

7 threads, and part 2 of Report a bug from the apps in the thread of its
part 1.

### M2 The joined screens

Start when: these are merged: M1 The joined path, Shared screens in the
desktop app, Shared screens: lists and timers, A2UI renderer and bundled
layouts, Admin panel on the real server, Admin pages: people and
devices, Admin pages: assistants, AI and speech, Admin pages: logs,
Admin pages: features, Admin pages: a member's own things, Admin pages:
vault, Timer and list messages, Timers follow-up, Admin backend, Admin
logs backend, Notifications wired in the server, Call messages, Figure
files to devices, Layout messages, Desktop set-up on the real server,
Shared screens on the phone, Launcher, Harness instructions, Voice wired
in the server, Desktop voice. Part of stage 4.

```text
Using $project-lead, finish only the work package "M2 The joined screens" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Voice enrolment: what is recorded

Start when: Voice wired in the server is merged. Part of stage 5.

```text
Using $project-lead, finish only the work package "Voice enrolment: what is recorded" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Voice enrolment screens

Start when: these are merged: Design: voice enrolment screens, Voice
enrolment: what is recorded, Voice wired in the server, Desktop voice, Android voice service, Shared
screens in the desktop app, Shared screens on the phone. Part of stage 5.

```text
Using $project-lead, finish only the work package "Voice enrolment screens" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Report a bug from the apps, part 2

Start when: part 1 of Report a bug from the apps is merged, and these
are merged: Shared screens in the desktop app, Shared screens on the
phone, Admin pages: features. Part of stage 5. No new thread: the thread
of part 1 continues.

```text
Continue with part 2 of the work package "Report a bug from the apps" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Reset and sign out on the clients

Start when: these are merged: Shared screens in the desktop app, Shared
screens on the phone, Device store, Household tablet. Part of stage 5.

```text
Using $project-lead, finish only the work package "Reset and sign out on the clients" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Accents of the household and a device

Start when: these are merged: Admin pages: people and devices, Settings
tables, Admin panel on the real server, Shared screens in the desktop
app, Shared screens on the phone, Household tablet. Part of stage 5.

```text
Using $project-lead, finish only the work package "Accents of the household and a device" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Quiet states in the apps

Start when: these are merged: Shared screens in the desktop app, Shared
screens: lists and timers, Shared screens on the phone, Household
tablet, Device store wired in the client, Admin panel on the real
server. Part of stage 5.

```text
Using $project-lead, finish only the work package "Quiet states in the apps" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Sounds and vibration

Start when: these are merged: Notifications wired in the server, Desktop
voice, Android voice service, Settings tables, Shared screens in the
desktop app, Shared screens on the phone. Part of stage 5.

```text
Using $project-lead, finish only the work package "Sounds and vibration" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

## Wave 11

1 thread.

### M3 The joined release path

Start when: these are merged: M2 The joined voice path, M2 The joined
screens, Media sources, Clipboard, New-email notifications, Wallpapers, Glance bars,
Device control, Household tablet, Linux glue, Cards an assistant
composes, Claude Code and Codex, Cloud speech, Tailscale, Updates and
backups, Models and notices, Admin pages: features of milestone 3,
Voice enrolment: what is recorded, Voice enrolment screens, Launcher: applications, Report a bug from the
apps, Reset and sign out on the clients, Push-to-talk message, Accents
of the household and a device, Quiet states in the apps, Sounds and
vibration. Part of stage 5.

```text
Using $project-lead, finish only the work package "M3 The joined release path" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

## Wave 12

1 thread.

### Signed packages

Start when: every building package of milestones 1 to 3 is merged. Part
of stage 6.

```text
Using $project-lead, finish only the work package "Signed packages" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

## Wave 13

1 thread, and the owner's run.

### Install guide

Start when: these are merged: Signed packages. Part of stage 6.

```text
Using $project-lead, finish only the work package "Install guide" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review; start nothing outside it, and decide nothing the documents do not record.
```

### Run on real hardware

Start when: these are merged: Signed packages; and the owner's hardware
is ready. Part of stage 6.

No thread. The owner does this, without a pull request, and confirms it.

## Wave 14

1 thread.

### Release pull request

Start when: these are merged: Install guide; and the owner has confirmed
Run on real hardware. Part of stage 6.

```text
Using $project-lead, finish only the work package "Release pull request" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until the release pull request from develop into main is open and ready for the owner to merge and tag; do not merge it, start nothing outside it, and decide nothing the documents do not record.
```

## Open questions

None at the moment.