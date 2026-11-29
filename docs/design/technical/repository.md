# Repository layout

How the monorepo is organised. Part of [the technical design](README.md).

Status: draft. The repository holds documents only. No code is written
until the technical details are clear.

## Layout

One monorepo with two workspaces side by side: a Cargo workspace for
the Rust parts and a pnpm workspace for the TypeScript parts. One shared
Rust core is used by every binary. The tree below shows the parts and how
they are split; the folders and their names are not fixed, see the open
questions:

```text
crates/        # Rust (Cargo workspace)
  protocol/  core/  modules/  voice/  ai/  tailnet/
  bridge/      # the one message interface the UI talks to
  bridge-wasm/ # the same interface built for the browser (WebAssembly)
packages/      # TypeScript (pnpm workspace, React)
  ui/          # the component library
  screens/     # the shared screens
  bridge/      # the TypeScript side of the bridge, types generated from Rust
  tokens/      # CSS generated from the token source
apps/
  server/      # Rust
  client/      # one Tauri 2 project: Linux desktop and Android
  web-admin/   # TypeScript, with the core built for the browser
  web-voice/   # TypeScript, later
docs/
```

The component library and the shared screens are written in React.

Crates and binaries are prefixed with the product's name: `heem-`, as
in `heem-core` and `heem-server`. The crates are parts of this
workspace and are not published to crates.io on their own.

The token source is the single source of every theme. Our own generator
turns it into CSS as a build step. The token source and the bundled
fonts, icons, sounds and logo are kept together, apart from the code. See
[design tokens](design-tokens.md). English is the only language at
first, so translations are not worked out now: where they live is looked
into when a second language is added.

## Rules

- Message types live in the `protocol` crate, which every Rust binary
  imports. There is no code generation between Rust parts.
- The message types are generated from Rust into TypeScript.
- The core does all the logic and does no input or output itself.
  Storage, network, clock and sound are interfaces that each platform
  fills in. There are no files, sockets, threads or system clock in the
  core's crates, and nothing in it blocks. See
  [the Rust core in a browser](../../reference/core-in-the-browser.md).
- There is one message interface for every UI. CI builds the core for the
  browser from the first commit.
- Native Kotlin parts on Android reach the core through bindings. Which
  kind of bindings is not chosen.
- A language other than Rust is allowed only in the UI and platform-glue
  layer. See principle 4 in [the overarching design](../README.md).

## Dependencies

- **Existing crates come first.** A need is met with a publicly
  available crate where one exists.
- **A missing feature is contributed** to the existing crate, in place
  of writing our own. The owner approves each contribution first and
  reviews its code before it is offered, since it goes out under the
  project's name.
- **Our own crate is the last resort.** It is written only when no crate
  exists, or the existing ones are abandoned or lack whole pieces we
  need.
- **Age alone does not rule a crate out.** A crate that is complete,
  does what it says and needs no new features is fine, however old its
  last release. What counts is whether it is abandoned: whether issues
  and pull requests have sat open for a long time without an answer. A
  maintainer who still replies to issues is still there.
- **No crate of ours is published before the first release.** A crate
  that could serve others is written as a generic crate, with a strong,
  unique name of its own and without the `heem-` prefix, and is put on
  the list below. After the first release the owner decides whether a
  listed crate is published, once the owner has reviewed its code.
- Every dependency must fit [the licence](licensing-and-hardware.md).

### Crates that could be published

These are the crates the design describes as useful to others. The list
grows as such crates are found.

None for now. The token generator writes CSS only, which is little to
publish.

## Git

- Pull requests go into `develop`. `main` receives releases.
- The plan lives in `docs/` as Markdown, not in GitHub issues.
- "Virtual Assistant" is a working title. The product name is "Heem",
  and crates and binaries carry it. App identifiers and the web
  address are provisional until the web address is chosen.

## Review and testing

Speed to a first working product comes before thorough testing.

- There are few tests. They run in CI, and they must pass.
- The owner starts the research threads, each in a thread of its own.
- Each pull request is reviewed by an agent.
- **A review takes at most two rounds,** and fewer is better. What is
  still open after that is filed as an issue on GitHub, and the pull
  request is merged once CI is green.

## Test machines

Testing happens on the development virtual machine only, for now. It
should run an Android emulator, to test the app including sound, and
virtual machines of its own, to test other things such as Linux desktops.

## No code before planning is finished

The Cargo workspace and CI are created when planning is finished, not
before.

## Open questions

- Creating a crate against reusing one: per need, which existing crates
  are used, where a contribution to one is needed, and where our own
  crate is the only way. For each candidate, whether it is abandoned:
  recent commits, and issues or pull requests left open for a long time
  without a reply from a maintainer. This is research still to do.
- Which of the listed crates are published after the first release, and
  how publishing works then: the name, the account that owns it on
  crates.io, who keeps it up, and what it costs the project.
- The layout of the repository as a monorepo of crates and applications,
  with the names of its folders. An agent proposes it when
  implementation starts, since the owner is not a Rust developer and
  wants guidance.
- Where the translations live, when a second language is added. English
  is the only language at first, so this is not worked out now. The
  strings could sit in one folder at the root with a text direction for
  each language, or in each crate and app that uses them.
- Which web address does the project use?
- Can the development virtual machine run an Android emulator with sound
  and virtual machines inside it? Both need virtualisation inside a
  virtual machine. The Rust toolchain is not installed on it yet either.
  This is research still to do.
- The build order of the parts. There is no roadmap yet; it is decided
  after the technical details are clear.
