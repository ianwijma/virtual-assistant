# Kick-off: when each thread can start, and its goal

How the owner starts the threads of
[the implementation plan](implementation-plan.md). Each thread gets a
goal of one line. The goal points at the thread's entry in
[the work packages](implementation-packages.md) and at the rules below,
so the line stays short and the thread can work until the goal is
reached.

Status: proposal, with the plan.

## How to use it

- Start a thread when everything under its "Start when" holds. It is the
  same list as the "Needs" of its package.
- Paste the goal as it is. Nothing else is needed.
- Every goal starts with `$delegate`. It loads the owner's delegate
  skill, so the thread acts as lead and hands the work to subagents.
- Threads in one wave can all run at the same time.
- A later wave does not wait for the whole wave before it. Each thread
  waits only for what it names.

## Rules for a building thread

A goal that says "by the rules" means these.

1. **Read first.** `AGENTS.md`, your entry in the work packages, the
   design files it names, and
   [the development machine](development-machine.md).
2. **Branch from `develop`.** Fetch first. Work in the folders the
   `Owns` line of your package names.
3. **Do not edit another thread's folders.** A change to a shared
   interface goes in a small pull request of its own, merged before the
   work that needs it. See
   [how a contract changes](implementation-plan.md#how-a-contract-changes-later).
4. **Shared roots have one owner.** The entry points of an app or a
   crate (`main.rs`, `lib.rs`, the router, the app's root component) are
   wired by the package that owns that root, and the server's database
   migrations by the package that owns `apps/server/migrations`. Add
   your own module or migration file, and ask for the wiring through a
   small pull request of its own.
5. **Build against the fakes.** Do not wait for another thread's real
   part.
6. **Test little.** Write the tests the change needs to be trusted. Run
   only the checks of the part you touched; CI runs the rest.
7. **Design gaps do not stop you.** Where a decision is missing, register
   it as an open question with a suggested answer, build the logic, and
   carry on. Ask the owner through the question input only when you
   cannot go further without the answer.
8. **Work in parts.** Open small pull requests into `develop`, often.
   Review follows "Commits and pull requests" in `AGENTS.md`: planning
   questions go to the open questions list, code findings to GitHub
   issues, and a finding that blocks waits for the owner.
9. **Do not merge.** The owner reviews the output, answers the open
   questions and merges. Put those questions to the owner through the
   question input.
10. **Show what a person sees.** Show every visual change as an image,
    before and after side by side, in the thread and in the pull
    request. Use a film only where it is really needed, such as for
    movement.
11. **You are done** when the "Done when" of your package holds on your
    branch, CI passes and the pull request is ready for the owner. Say
    what you verified and what you did not.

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

## Rules for a design thread

Follow "Previews" and "Design work" in `AGENTS.md`: narrow to wide,
several designs of one thing first, a preview before every question,
four items at a time.

## Wave 0: can start now

8 threads, one of them already running. These do not wait for the plan
to be agreed.

### Research: agent runtime

Start when: now. Part of stage 2.

No new thread. It continues in its own thread, pull request 9, and waits
for the owner's answers there.

### Research: speaker model

Start when: now. Part of stage 2.

```text
$delegate Finish "Research: speaker model" in docs/implementation-packages.md by the research rules in docs/implementation-kickoff.md, until the owner has chosen from your finding and it is recorded in the design, in a pull request ready for the owner to review.
```

### Research: a2ui-express

Start when: now. Part of stage 2.

```text
$delegate Finish "Research: a2ui-express" in docs/implementation-packages.md by the research rules in docs/implementation-kickoff.md, until the owner has chosen from your finding and it is recorded in the design, in a pull request ready for the owner to review.
```

### Research: tag timing

Start when: now. Part of stage 2.

```text
$delegate Finish "Research: tag timing" in docs/implementation-packages.md by the research rules in docs/implementation-kickoff.md, until the owner has chosen from your finding and it is recorded in the design, in a pull request ready for the owner to review.
```

### Design: overview and timeline screens

Start when: now. Part of stage 2.

```text
$delegate Finish "Design: overview and timeline screens" in docs/implementation-packages.md by the design rules in docs/implementation-kickoff.md, until the owner has approved every screen from a preview and its pull request is ready for the owner to review.
```

### Design: assistant, call and chat screens

Start when: now. Part of stage 2.

```text
$delegate Finish "Design: assistant, call and chat screens" in docs/implementation-packages.md by the design rules in docs/implementation-kickoff.md, until the owner has approved every screen from a preview and its pull request is ready for the owner to review.
```

### Design: lists and timers screens

Start when: now. Part of stage 2.

```text
$delegate Finish "Design: lists and timers screens" in docs/implementation-packages.md by the design rules in docs/implementation-kickoff.md, until the owner has approved every screen from a preview and its pull request is ready for the owner to review.
```

### Design: the four cards

Start when: now. Part of stage 2.

```text
$delegate Finish "Design: the four cards" in docs/implementation-packages.md by the design rules in docs/implementation-kickoff.md, until the owner has approved every card from a preview and its pull request is ready for the owner to review.
```

## Before wave 1: the owner's two decisions

No thread. Waves 1 and later wait for both. Wave 0 does not.

### Code may start

Start when: now. Part of stage 0.

No thread. The owner does this.

### The plan

Start when: now. Part of stage 0.

No thread. The owner does this.

## Wave 1

2 threads.

### Set-up

Start when: the plan is agreed and pull request 14 is merged. Part of
stage 1.

```text
$delegate Finish every work package of "Stage 1: Set-up" in docs/implementation-packages.md in one pull request, by the rules in docs/implementation-kickoff.md, until `just check` and CI pass and its pull request is ready for the owner to review.
```

### First build task

Start when: the plan is agreed. Publishing needs the set-up merged. Part
of stage 2.

```text
$delegate Finish the work package "First build task" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until a release candidate with both forms of the glass is on GitHub, the owner's choice is recorded in the design, and its pull request is ready for the owner to review.
```

## Wave 2

2 threads.

### C1 Protocol and core interfaces

Start when: these are merged: Set-up. Part of stage 2.

```text
$delegate Finish the work package "C1 Protocol and core interfaces" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### C3 Tokens, assets and the UI base

Start when: these are merged: Set-up. Part of stage 2.

```text
$delegate Finish the work package "C3 Tokens, assets and the UI base" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

## Wave 3

7 threads.

### C2 The bridge

Start when: these are merged: Set-up, the envelope pull request of C1
Protocol and core interfaces. Part of stage 2.

```text
$delegate Finish the work package "C2 The bridge" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### S1 Storage and sync

Start when: these are merged: C1 Protocol and core interfaces. Part of
stage 3.

```text
$delegate Finish the work package "S1 Storage and sync" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### S2 Server, identity and pairing

Start when: these are merged: C1 Protocol and core interfaces. Part of
stage 3.

```text
$delegate Finish the work package "S2 Server, identity and pairing" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### S3 AI and tools

Start when: these are merged: C1 Protocol and core interfaces. Part of
stage 3.

```text
$delegate Finish the work package "S3 AI and tools" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### S5 Core components

Start when: these are merged: C3 Tokens, assets and the UI base. Part of
stage 3.

```text
$delegate Finish the work package "S5 Core components" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### S7 Figure

Start when: these are merged: C1 Protocol and core interfaces. Part of
stage 3.

```text
$delegate Finish the work package "S7 Figure" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### S8 Speech parts

Start when: these are merged: C1 Protocol and core interfaces. Part of
stage 3.

```text
$delegate Finish the work package "S8 Speech parts" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

## Wave 4

18 threads.

### S4 Desktop shell

Start when: these are merged: C2 The bridge, C3 Tokens, assets and the UI
base. Part of stage 3.

```text
$delegate Finish the work package "S4 Desktop shell" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### S6 Admin panel

Start when: these are merged: C2 The bridge, C3 Tokens, assets and the UI
base. Part of stage 3.

```text
$delegate Finish the work package "S6 Admin panel" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Voice loop

Start when: these are merged: S3 AI and tools, S8 Speech parts. Part of
stage 4.

```text
$delegate Finish the work package "Voice loop" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Wake word

Start when: these are merged: S8 Speech parts. Part of stage 4.

```text
$delegate Finish the work package "Wake word" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Speaker match

Start when: these are merged: S8 Speech parts, Research: speaker model.
Part of stage 4.

```text
$delegate Finish the work package "Speaker match" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Echo cancelling

Start when: these are merged: S8 Speech parts. Part of stage 4.

```text
$delegate Finish the work package "Echo cancelling" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Settings and audit log

Start when: these are merged: S1 Storage and sync, S2 Server, identity and
pairing. Part of stage 4.

```text
$delegate Finish the work package "Settings and audit log" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Notifications and routing

Start when: these are merged: S1 Storage and sync, S2 Server, identity and
pairing. Part of stage 4.

```text
$delegate Finish the work package "Notifications and routing" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Lists

Start when: these are merged: S1 Storage and sync. Part of stage 4.

```text
$delegate Finish the work package "Lists" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Composed components: frames and settings

Start when: these are merged: S5 Core components. Part of stage 4.

```text
$delegate Finish the work package "Composed components: frames and settings" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Composed components: notifications and conversation

Start when: these are merged: S5 Core components. Part of stage 4.

```text
$delegate Finish the work package "Composed components: notifications and conversation" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Composed components: tools

Start when: these are merged: S5 Core components. Part of stage 4.

```text
$delegate Finish the work package "Composed components: tools" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### A2UI renderer and bundled layouts

Start when: these are merged: S5 Core components, C2 The bridge, Design:
the four cards, Design: lists and timers screens. Part of stage 4.

```text
$delegate Finish the work package "A2UI renderer and bundled layouts" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Ollama provider

Start when: these are merged: S3 AI and tools. Part of stage 4.

```text
$delegate Finish the work package "Ollama provider" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Claude Code and Codex

Start when: these are merged: S3 AI and tools, Research: agent runtime.
Part of stage 5.

```text
$delegate Finish the work package "Claude Code and Codex" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Cloud speech

Start when: these are merged: S8 Speech parts. Part of stage 5.

```text
$delegate Finish the work package "Cloud speech" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Tailscale

Start when: these are merged: S2 Server, identity and pairing. Part of
stage 5.

```text
$delegate Finish the work package "Tailscale" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Models and notices

Start when: these are merged: Set-up, C3 Tokens, assets and the UI base,
S8 Speech parts; and the owner has answered the question on bundling the
speech models in the open questions list. Part of stage 5.

```text
$delegate Finish the work package "Models and notices" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

## Wave 5

20 threads.

### M1 The joined path

Start when: these are merged: S1 Storage and sync, S2 Server, identity and
pairing, S3 AI and tools, S4 Desktop shell, S6 Admin panel. Part of
stage 3.

```text
$delegate Finish the work package "M1 The joined path" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Summoning

Start when: these are merged: Voice loop. Part of stage 4.

```text
$delegate Finish the work package "Summoning" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Reply tags and character state

Start when: these are merged: Voice loop, S7 Figure. Part of stage 4.

```text
$delegate Finish the work package "Reply tags and character state" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Approvals

Start when: these are merged: Notifications and routing, S3 AI and tools.
Part of stage 4.

```text
$delegate Finish the work package "Approvals" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Timers and reminders

Start when: these are merged: Notifications and routing. Part of stage 4.

```text
$delegate Finish the work package "Timers and reminders" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Feedback

Start when: these are merged: Notifications and routing. Part of stage 4.

```text
$delegate Finish the work package "Feedback" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Launcher

Start when: these are merged: S4 Desktop shell, Composed components:
tools; and the owner's glass choice from First build task is recorded.
Part of stage 4.

```text
$delegate Finish the work package "Launcher" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Notification cards and settings view

Start when: these are merged: S4 Desktop shell, Composed components:
frames and settings, Composed components: notifications and
conversation. Part of stage 4.

```text
$delegate Finish the work package "Notification cards and settings view" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Shared screens: overview and timeline

Start when: these are merged: Composed components: frames and settings,
Composed components: notifications and conversation, Composed
components: tools, Design: overview and timeline screens. Part of
stage 4.

```text
$delegate Finish the work package "Shared screens: overview and timeline" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Shared screens: assistant, call and chat

Start when: these are merged: Composed components: frames and settings,
Composed components: notifications and conversation, S7 Figure, Design:
assistant, call and chat screens. Part of stage 4.

```text
$delegate Finish the work package "Shared screens: assistant, call and chat" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Android shell

Start when: these are merged: S4 Desktop shell. Part of stage 4.

```text
$delegate Finish the work package "Android shell" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Admin pages: people and devices

Start when: these are merged: S6 Admin panel, Composed components: frames
and settings, Composed components: tools. Part of stage 4.

```text
$delegate Finish the work package "Admin pages: people and devices" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Admin pages: assistants, AI and speech

Start when: these are merged: S6 Admin panel, Composed components: frames
and settings, Composed components: tools. Part of stage 4.

```text
$delegate Finish the work package "Admin pages: assistants, AI and speech" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Admin pages: logs

Start when: these are merged: S6 Admin panel, Composed components: frames
and settings, Composed components: tools. Part of stage 4.

```text
$delegate Finish the work package "Admin pages: logs" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Admin pages: features

Start when: these are merged: S6 Admin panel, Composed components: frames
and settings, Composed components: tools. Part of stage 4.

```text
$delegate Finish the work package "Admin pages: features" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Wallpapers

Start when: these are merged: Settings and audit log. Part of stage 5.

```text
$delegate Finish the work package "Wallpapers" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Device control

Start when: these are merged: S3 AI and tools, S4 Desktop shell. Part of
stage 5.

```text
$delegate Finish the work package "Device control" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Linux glue

Start when: these are merged: S4 Desktop shell. Part of stage 5.

```text
$delegate Finish the work package "Linux glue" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Cards an assistant composes

Start when: these are merged: S3 AI and tools, A2UI renderer and bundled
layouts, Research: a2ui-express, Design: the four cards; and the owner
has answered the two [a2ui] questions under "Described screens" in the
open questions list. Part of stage 5.

```text
$delegate Finish the work package "Cards an assistant composes" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Updates and backups

Start when: these are merged: Set-up, S1 Storage and sync, Notifications
and routing. Part of stage 5.

```text
$delegate Finish the work package "Updates and backups" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

## Wave 6

7 threads.

### Figure driven by the server

Start when: these are merged: S7 Figure, Reply tags and character state.
Part of stage 4.

```text
$delegate Finish the work package "Figure driven by the server" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Shared screens: lists and timers

Start when: these are merged: A2UI renderer and bundled layouts, Lists,
Timers and reminders, S4 Desktop shell, Composed components: frames and
settings, Design: lists and timers screens. Part of stage 4.

```text
$delegate Finish the work package "Shared screens: lists and timers" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Android voice service

Start when: these are merged: Android shell, Voice loop, Wake word. Part
of stage 4.

```text
$delegate Finish the work package "Android voice service" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Clipboard

Start when: these are merged: S1 Storage and sync, Approvals, Launcher.
Part of stage 5.

```text
$delegate Finish the work package "Clipboard" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### New-email notifications

Start when: these are merged: Notifications and routing, S3 AI and tools,
Approvals. Part of stage 5.

```text
$delegate Finish the work package "New-email notifications" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Glance bars

Start when: these are merged: Timers and reminders, Notifications and
routing, Lists. Part of stage 5.

```text
$delegate Finish the work package "Glance bars" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Household tablet

Start when: these are merged: Android shell, Shared screens: overview and
timeline, Shared screens: assistant, call and chat, S7 Figure. Part of
stage 5.

```text
$delegate Finish the work package "Household tablet" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

## Wave 7

1 thread.

### M2 The joined voice path

Start when: these are merged: M1 The joined path, Voice loop, Summoning,
Wake word, Speaker match, Echo cancelling, Figure driven by the server,
Notifications and routing, Timers and reminders, Lists. Part of stage 4.

```text
$delegate Finish the work package "M2 The joined voice path" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

## Wave 8

1 thread, and a check by the owner.

### Early hardware check

Start when: these are merged: M2 The joined voice path, Android voice
service. Part of stage 4.

No thread. The owner does this.

### Signed packages

Start when: every building package of milestones 1 to 3 is merged. Part
of stage 6.

```text
$delegate Finish the work package "Signed packages" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

## Wave 9

1 thread, and the owner's run.

### Install guide

Start when: these are merged: Signed packages. Part of stage 6.

```text
$delegate Finish the work package "Install guide" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until its "Done when" holds and its pull request is ready for the owner to review.
```

### Run on real hardware

Start when: these are merged: Signed packages; and the owner's hardware
is ready. Part of stage 6.

No thread. The owner does this, without a pull request, and confirms it.

## Wave 10

1 thread.

### Release pull request

Start when: these are merged: Install guide; and the owner has confirmed
Run on real hardware. Part of stage 6.

```text
$delegate Finish the work package "Release pull request" in docs/implementation-packages.md by the rules in docs/implementation-kickoff.md, until the release pull request from develop into main is open and ready for the owner to merge and tag. Do not merge it.
```

## Open questions

- Reading: threads may merge their own pull requests later, when the
  owner says so. Until then the owner reviews and merges each one.
