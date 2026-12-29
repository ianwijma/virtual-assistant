# Instructions for agents

The implementation plan is agreed, and code may start. The owner starts
every implementation thread himself. No agent starts one unasked. See
[docs/implementation-kickoff.md](docs/implementation-kickoff.md).

- Start with [docs/README.md](docs/README.md). The design is in
  `docs/design/`, split into `technical/` and `visual/`, one subject per
  file. Read the `README.md` of a folder first, then only the files for
  the subject you are working on.
- This is a clean rewrite in Rust. The earlier voice assistant
  (`personal-voice-assistance`) is a reference only. Do not port its code or
  copy its summoning rules.
- Do not decide open questions on your own. `docs/open-questions.md` is
  the full list the owner answers from, and each question also sits at the
  end of its design file. Keep the two in step. You may suggest answers.
  See [Open questions](#open-questions).
- When an answer raises a new question, add it to
  `docs/open-questions.md` and its design file. When you had to interpret
  an answer, write your reading into the design and under "To confirm",
  and carry on. Do not ask the owner to clarify in the thread. The lead
  puts new questions to the owner through the question input. See
  [Open questions](#open-questions).
- Keep one subject per file. Split a file that grows past one subject, and
  add new files to their folder's `README.md`.
- What a design file states is decided. When the owner decides something,
  write it into the design file it belongs to, remove the matching open
  question, and add a line to `docs/decisions.md`. Do not append review
  notes or history to a design document.
- During implementation, getting things done comes before thorough
  testing and validation. The aim is to reach a minimum viable product as
  soon as possible; fixes and hardening come after it. Write the tests a
  change needs to be trusted, and no more. Do not add broad test suites,
  extra validation passes or polish that slows the path to a working
  product.
- Review during implementation: the few tests run in CI and must pass.
  Follow the review rules under
  [Commits and pull requests](#commits-and-pull-requests).
- `docs/sources/` is never edited.
- Work goes through pull requests into `develop`. Releases are made from
  `develop` too, for now; `main` is left as it is.
- The licence is GPLv3. Every dependency, model and voice must allow use in
  hardware that is sold.

## How the owner works

These are the ways of working the owner has asked for more than once.
Follow them without being asked.

### Open questions

Every new module, feature or design raises decisions. They go through
this cycle. Run it until every question that is due in the thread is
settled, or the owner says stop. These stay on the list and do not hold
the thread up:

- questions on other subjects, which have their own threads;
- questions set aside for a later stage;
- questions under "To research". The owner starts a research thread for
  those. In that thread the finding is put to the owner.

Only the lead asks the owner. A subagent registers new questions, may
write suggested answers, and reports them to the lead.

1. **Register.** Write every new question into `docs/open-questions.md`
   and its design file as soon as it comes up. Do this first, before
   asking anything. A question that sits in several design files is
   listed once in `docs/open-questions.md`. Update every design file that
   holds it when you suggest an answer, note feedback or record the
   decision.
2. **Suggest answers.** Try to answer each question yourself. Where you
   are not sure, leave the question open. Where you are fairly sure:
   - In `docs/open-questions.md`, move the question under "To confirm".
     Add a line "Suggested answer: ..." and note the part it came from,
     for example "(from 2. Next)". Renumber the list.
   - In the design file, the question stays under "Open questions" with
     the same "Suggested answer" line. Nothing goes into the design
     itself yet.
3. **Ask the open questions.** Put the questions that are due in the
   thread, and that you could not answer, to the owner, in the list's
   order.
4. **Have the suggested answers approved.** Then put the suggested answers
   to the owner. A suggested answer is not a decision until the owner
   approves it. Do not build on it before that. When the owner does not
   approve one, use their feedback. If it settles the question, record it
   as the answer. If not, move the question back to the part it came
   from. Remove the rejected suggestion from both files, note the
   feedback with the question in both, and take it through the cycle
   again.
5. **Record.** Write each answer into its design file, remove the
   question, and add a line to `docs/decisions.md`. Commit and push.
6. **Repeat.** Answers raise new questions. Take them through the same
   cycle, starting at step 1.

How to ask:

- Ask in the question input, not in a thread message. This is the tool
  that shows the owner choices to pick from, for example
  `AskUserQuestion`. The owner often reads on a phone, where long thread
  messages are hard to follow.
- Show three or four items at a time. Put the full text of each item in
  the input, so it can be answered without reading the thread.
- For suggested answers, make it a multiple choice. The owner ticks every
  answer they approve and writes feedback on the ones they do not. If
  the input allows only one choice, give each suggested answer its own
  question with "Approve" and "Change" as the choices.
- For open questions, give two or three concrete options. The owner can
  always type their own answer.
- A question about what a person sees, or how it moves, comes with a
  preview. See [Previews](#previews).
- Tables are not put to the owner as a question. The thread chooses
  them, and the owner reviews them in the pull request.
- The owner often dictates. An answer can be loose or misheard. Record an
  unclear answer as a reading under "To confirm", on a line that starts
  "Reading: ...", not as a suggested answer. Write the reading into the
  design too. Do not stop to ask.

### Previews

The owner does not judge a design blind. Every question, suggested answer
or approval about how something looks or moves comes with a preview.

- Show the preview in the thread first, then ask. The preview is a
  rendered picture of the real thing: the options side by side for a
  choice, or the component or screen the question is about.
- If a preview already exists, show that one. Bring it up to date first
  if the design has changed since.
- If none exists, make a quick one. It does not need polish.
- Show each picture whole. Split a tall one into several pictures.
- Show movement as a short film of the real motion, not as a row of
  stills.
- A film of an animation is shown as mp4, at one third speed first and
  then at normal speed. This holds for animations only, not for other
  recordings.
- Never draw a user interface with text characters.
- This also holds for a technical question whose options differ in what
  a person sees on the screen.

### Design work

- Go from narrow to wide. Agree on the style first, then on one example,
  then build the rest. Do the same in levels: core parts, then the parts
  built from them, then whole screens. Do not produce many things at once.
- Show several clearly different designs of one thing and let the owner
  choose, before drawing many screens.
- Components are reviewed four at a time, with the key picture of each
  in the thread and one approve-or-change question per component.
- A size, spacing or wording that is drawn on an approved page counts as
  approved with the page. Only points with a real alternative are put to
  the owner.
- Present research as a report that is mostly visual, with little text,
  and end it with a recommendation.
- Each subject has its own thread and its own pull request. When a
  decision in one area changes another, for example a visual decision
  that changes the technical design, carry it into the other area's
  documents, or name it as work for that area's thread.

### Delegation

- The agent the owner talks to is the lead. It plans, briefs, decides what
  to suggest and checks the result. Subagents do the writing, reading and
  research.
- Follow the `/delegate` skill. It says which model and effort to give
  each kind of work, how to write a brief, and how many subagents may run
  at once. Load it before handing work to a subagent. It is the owner's
  own skill and is not in this repository. Where it is not available, use
  the cheapest model that can do the job and set the model for every
  subagent.

### Commits and pull requests

- Commit and push every change to a document as the work is done, so
  there is a trace. Do not wait to be asked. Large files such as videos
  stay out of the repository.
- Before you call a pull request ready, check two things and report them.
  Every decision and every answered question is written into its design
  file. No open question or suggested answer that the pull request
  depends on is still waiting.
- Have Sol (the GPT Sol model, through Codex) review every pull
  request before the owner sees it. Fix the findings and have it
  reviewed again: two or three rounds. Stop earlier when a round finds
  nothing major. This holds for each pull request, also when one step
  raises several. When Sol cannot run, for example when its usage
  limit is reached, a Claude Sonnet or Opus review counts in its place.
  Say in the pull request which reviewer did which round. Fix the small findings yourself. A finding that needs a decision becomes an open
  question, with a suggested answer where you are fairly sure. If the
  pull request depends on it, wait for the owner's answer before the
  merge. What remains and can wait goes into `docs/open-questions.md`
  when it is a planning question, and into a GitHub issue when it is
  about code.

## Implementation

How a building thread works in the code. The thread's package in
[the work packages](docs/implementation-packages.md) says what to build,
and [the kick-off](docs/implementation-kickoff.md) gives the rules. The
layout is in [repository](docs/design/technical/repository.md).

Every thread keeps its own part up to date on the Heem Build Plan page,
when its pull request is ready and again when it is merged. The page is
on the owner's Personal Artifacts server, updated with the `pa` tool.
The old claude.ai page is retired: never read or update it. See
[the build plan page](docs/implementation-kickoff.md#the-build-plan-page).

### The checks

`just check` runs every check, and CI runs the same recipes on every
pull request. Each check is a recipe of its own:

| Recipe | Checks |
|---|---|
| `just fmt-check` | Formatting: rustfmt and Biome. `just fmt` applies it |
| `just lint` | Clippy, with warnings as errors, and Biome |
| `just typecheck` | TypeScript, in every package |
| `just test` | cargo-nextest and Vitest |
| `just wasm` | The core built for the browser |
| `just unused` | cargo-shear: unused dependencies |
| `just e2e` | Playwright: signing in to the admin panel on a real server |
| `just e2e-saved-copy` | Playwright: the web app's saved copy in a browser, without a server |

- The tools are on the development machine. `scripts/check-tools.sh`
  lists them with their versions, and `scripts/install-tools.sh` installs
  them on a fresh machine. See
  [the development machine](docs/development-machine.md).
- The Rust version is pinned in `rust-toolchain.toml`. The tool versions
  are pinned at the top of `scripts/install-tools.sh` and mirrored in
  `.github/workflows/ci.yml`. Change them together.
- A crate that also builds for the browser is listed in `wasm_crates` in
  the `justfile`.
- A release candidate is made by the owner, by hand: Actions → Release
  → Run workflow, on `develop`, with a patch, minor or major bump. The
  release type is a release candidate by default, and the dry run is on
  by default. A thread does not start one unless its package says so.

### Which tests a subagent runs

Builds and tests load the whole machine.

- A subagent runs only the checks of the part it touched, one at a time:
  for example `cargo nextest run -p heem-core`,
  `cargo clippy -p heem-core -- -D warnings` or
  `bun run --filter @heem/ui typecheck`.
- A subagent does not run `just check`. It asks the lead, who runs it
  once before the pull request is called ready. CI runs the rest.

### Which folders a thread owns

- A thread writes in the folders on the `Owns` line of its package. It
  may change another package's folders when its own work really needs
  it: keep the change small and name it in the pull request. Do not ask
  the owner first.
- The entry points of an app or a crate (`main.rs`, `lib.rs`, the
  router, the app's root component) are wired by the package that owns
  that root. Add your own module, and ask for the wiring in a small pull
  request of its own.
- A crate is named `heem-<folder>` and a TypeScript package
  `@heem/<folder>`.
- Every dependency and its version is declared once at the root: in
  `[workspace.dependencies]` of `Cargo.toml` for Rust, and in the
  `catalog` of `package.json` for TypeScript. A crate or package refers
  to it with `workspace = true` or `catalog:`. Add the lines you need
  in your own pull request, in alphabetical order. Only a change to an
  existing version goes in a small pull request of its own.
- No tool checks licences. A dependency with a new licence is checked
  by hand: it must allow GPLv3 and hardware that is sold.

### Names

- A name says what it holds. Vague words such as `thing`, `things`,
  `stuff`, `data`, `info` or `item` on their own are not allowed in a
  database schema: not for a table, a column or an index.
- The same holds for the fields of a message and of a shared interface,
  and as far as possible for variables.
- A table is named after what one row is, such as `record_versions`,
  and a column after its value, such as `record_key`.

### How a contract changes

- The protocol crate has one file per area. A feature thread adds its
  messages in its own file.
- A change to a shared interface goes in a small pull request of its
  own, which is merged before the work that needs it.
- Unknown fields are ignored, so a new field does not break an older
  part.
- Before the first release, nothing is kept backwards compatible: no
  alias for a renamed field, no handling of older builds or old stored
  data. Things may break during development. A reviewer does not ask
  for it.
- Backend first. A part that builds a screen, a page or another front
  end starts only when the backend part it needs is merged, and its
  "Done when" is checked against the real server or core, not the mock.
  Between backend parts, build against the fakes and do not wait for
  another thread's real part.
- Stored means a database table. State that must survive a restart goes
  in tables of the package's own, with its own migration folder; the event
  table only records that something happened. Memory is only for what is
  sent and forgotten, and the package says so. The thread chooses the
  table names, and the owner reviews them in the pull request. See
  [the kick-off](docs/implementation-kickoff.md#rules-for-a-building-thread).
- Tables are modular, like the code. Shape a table so a later feature can
  add to it. Where there may be more than one of something later, give it
  a table of its own with a row each, not a single column. A module keeps
  its own tables; another module refers to them by key and adds its own
  table, not columns in someone else's.

## Keeping this file current

This file is improved all the time. The owner should not have to ask for
the same thing again and again.

- Watch for repetition. When the owner asks for the same thing, or
  corrects the same thing, two or more times, in one thread or across
  threads, it is a pattern.
- Suggest adding the pattern to this file. Give the wording you would
  add. Do it at a natural pause, not in the middle of other work, and do
  not wait for the owner to bring it up.
- When the owner agrees, add it to "How the owner works" in a pull
  request. Keep each entry short and general. Leave out anything that
  only held for one task.
- When the owner changes how they work, change the entry. Do not keep a
  rule that is no longer followed.
