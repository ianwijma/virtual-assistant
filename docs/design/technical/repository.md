# Repository layout

How the monorepo is organised. Part of [the technical design](README.md).

Status: draft. Planning is finished and code may start. The
implementation threads are started by the owner.

## Layout

One monorepo with two workspaces side by side: a Cargo workspace for
the Rust parts and a Bun workspace for the TypeScript parts. One shared
Rust core is used by every binary. The split into `crates/`, `packages/`
and `apps/` is the one most similar projects use; see
[repository layouts](../../reference/repository-layouts.md).

```text
Cargo.toml  package.json  justfile
rust-toolchain.toml  rustfmt.toml  deny.toml  biome.json
crates/        # Rust (Cargo workspace); folder `core` holds `heem-core`
  protocol/  core/  modules/  ai/  figure/
  bridge/      # the one message interface the UI talks to
  bridge-wasm/ # the same interface built for the browser (WebAssembly)
               # the seven above also build for the browser
  voice/  tailnet/   # native only; the core does not depend on them
packages/      # TypeScript (Bun workspace, React)
  ui/          # the component library, with its Storybook
  screens/     # the shared screens
  bridge/      # the TypeScript side of the bridge, types generated from Rust
  figure-view/ # draws the figure with three.js
  tokens/      # the token source and what is generated from it
  assets/      # the bundled fonts, icons, sounds and logo
apps/
  server/      # Rust
  client/      # the web app, with the one Tauri 2 project in src-tauri/
  web-admin/   # TypeScript, with the core built for the browser
  web-voice/   # TypeScript; empty until after the first release
  glass-trial/ # the first build task; temporary; its removal is GitHub issue 30
figures/       # the figure build scripts
xtask/         # Rust build steps, created when the first one is needed
docs/
```

The glass trial is the one exception to the rules of the workspace,
while it exists:

- Its Rust crate, `apps/glass-trial/src-tauri`, stands outside the Cargo
  workspace, with its own `Cargo.lock` and a throwaway identifier,
  `dev.heem.glass-trial`. Its dependencies are not declared at the root,
  and the workspace's checks and `cargo deny` do not cover it. Its
  licences were checked by hand against `deny.toml` on 2 December 2026:
  two are not on that list, Zlib and Apache-2.0 with the LLVM exception,
  and both allow GPLv3 and hardware that is sold. The desktop shell
  brings Tauri into the workspace.
- A built copy of the axolotl is kept in git in
  `apps/glass-trial/public/figure`: `axolotl.vrm` and three clips, built
  from `figures/axolotl`, because CI has no Blender. How built figures
  are packaged is for the figure package to decide.

The desktop client's Rust crate, `apps/client/src-tauri`, is its own Cargo
workspace for now, as `apps/glass-trial` is. Its dependency versions are
written there and not in the root list. The checks of `ci.yml` install no
WebKit or GTK packages, so the client's own workflow builds and tests it,
and the root licence check does not cover it yet.

A folder keeps a short name and its package carries the prefix. The
browser build of `bridge-wasm` is written into `packages/bridge` and is
not kept in git. The generated TypeScript types are kept in git, and CI
checks that they are current.

The component library and the shared screens are written in React.

Crates and binaries are prefixed with the product's name: `heem-`, as
in `heem-core` and `heem-server`. The crates are parts of this
workspace and are not published to crates.io on their own. A TypeScript
package is called `@heem/<folder>`, as in `@heem/ui`.

Every dependency and its version is declared once at the root: in the
root `Cargo.toml` for Rust and in the catalog of the root `package.json`
for TypeScript. Every thread adds the lines it needs in its own pull
request, kept in alphabetical order. Only a change to an existing
version goes in a small pull request of its own.

The token source is the single source of every theme. Our own generator
turns it into CSS as a build step. The token source and
the bundled fonts, icons, sounds and logo are kept together, apart from
the code. See [design tokens](design-tokens.md). English is the only language at
first, so translations are not worked out now: where they live is looked
into when a second language is added.

## Tools

For TypeScript:

- **Bun** installs the packages and runs the scripts, as a Bun
  workspace. Plain npm is the fallback where a tool does not work with
  Bun, and Yarn only if nothing else does. pnpm is not used.
- **Vite, React and TypeScript** build the UI. Its few tests run in
  Vitest. Biome formats and checks the TypeScript.
- **Tailwind CSS** styles most of the components. Its theme is made
  from the tokens, see [design tokens](design-tokens.md). The glass and
  the few styles Tailwind cannot express stay as hand-written CSS. The
  approved component pages with their hand-written CSS stay in `docs/`
  as the picture each component is checked against, and are not
  shipped. **Motion** (once Framer Motion, MIT) moves them.
- **Components are developed in isolation, in Storybook.** Each
  component of the library has its stories, which is how a component is
  checked against its approved page. The library is written so that
  other people can use it to build on top of the project.
- **Publishing.** CI publishes the Storybook with every release
  candidate, in two forms: a live web page on GitHub Pages, at
  <https://ianwijma.github.io/virtual-assistant/>, and an archive
  attached to the release. A dry run publishes neither. The library goes to npm after the first release,
  when the owner has reviewed it, as for our crates.

For Rust:

| Need | Tool |
|---|---|
| Format and lint | rustfmt, and Clippy with the lint levels set once for the workspace |
| Tests | cargo-nextest |
| Rust version | Pinned in `rust-toolchain.toml` |
| One place for commands | `just`, for Rust and TypeScript alike |
| Licences and advisories | cargo-deny |
| Unused dependencies | cargo-shear |
| Build cache | sccache between worktrees, rust-cache in CI |
| Browser build | wasm-bindgen with wasm-opt |
| Server for ARM64 | GitHub's ARM runners |
| Android | Tauri's own build |
| Releases | tauri-action, and a plain workflow for the server |

No task orchestrator such as Turborepo is used. The reasons for each
pick are in
[repository layouts](../../reference/repository-layouts.md#b-rust-tooling).

## Packaging

Everything of the first release is published on GitHub's releases page.
No app store is used for the first release.

| Program | Package |
|---|---|
| Server | One program for x86-64 and for ARM64, with a systemd unit; and a container image |
| Desktop app | An AppImage and a `.deb` |
| Android app | A signed APK |

CI builds the same packages for the release candidates that the owner
downloads.

### Release candidates

A release candidate is made by hand, with the workflow "Release" on
GitHub. It follows the release workflow of the earlier assistant.

- **Inputs.** The version bump: patch, minor or major, with patch as the
  default. The release type: a release candidate, which is the default,
  or a stable release. And a dry run, which is on by default.
- **Version.** A candidate is of the next version and is always marked
  `rc`: 1.2.3 with a minor bump gives `1.3.0-rc.0`, and the same run
  again gives `1.3.0-rc.1`. A stable release of the same bump then gives
  `1.3.0`. The version is kept in one place, the root `Cargo.toml`.
- **Steps.** It runs from `develop` only. It plans the version and
  stops on a blocker, such as a tag that exists. It runs the checks of
  CI. Then it commits the version to `develop`, pushes the tag
  `v<version>`, builds the programs and publishes them on GitHub's
  releases page: a candidate as a pre-release, a stable release as the
  latest.
- **No approval step.** Starting the workflow is the approval. Only the
  owner can start it.
- **Dry run.** It does everything except push and publish. The programs
  are built with the new version and can be downloaded from the run.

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
- Native Kotlin parts on Android reach the core through bindings generated
  by UniFFI (MPL-2.0), behind the same message interface the screens
  use. If UniFFI proves not to work in the build, the bindings are
  written by hand over JNI with the `jni` crate.
- A language other than Rust is allowed only in the UI and platform-glue
  layer. See principle 4 in [the overarching design](../README.md).

## The core's interfaces

The interfaces are Rust traits in `crates/core/src/ports`, one file for
each.

### What a platform fills in

Storage, network, clock and sound are filled in by each platform.

- They are Rust interfaces (traits) that the core calls and awaits,
  written with the `async-trait` crate (MIT or Apache-2.0), with one
  small error type for all of them.
- **Storage** is a set of typed stores, one per functionality: the sync
  client's outbox, read positions and saved events, and the bridge's
  sign-in details and last page. Each has a fake for tests. There is no
  generic key-value store, except for a cache. The Tauri clients
  (desktop, phone and tablet) back the stores with dedicated SQLite
  tables with proper columns, in a storage module of their own in
  `apps/client/src-tauri`, so the saved copy, the outbox and the
  positions survive a restart. The browser fills the same stores in with
  its tab storage. Each of the five stores keeps its state in a table of
  its own on the device; nothing that must survive a restart is kept
  only in memory in an app, and the in-memory fakes are never the store
  of a running Tauri app. See
  [data and sync](server/data-and-sync.md#local-first-then-sync).
- **Network** opens the one connection, which sends and receives text and
  binary messages. Finding the server is not part of it.
- **The clock** gives the time and a time that never runs back, and does
  not wait.
- **Sound in** gives a stream of audio frames.
- **Sound out** plays frames, stops at once, and tells how far playback
  has got when asked.

### Between parts

These are the first shapes of the interfaces between parts.

| Interface | What it does |
|---|---|
| Event log | Appends to one log, refuses a change based on an old version, and reads from a position |
| Permission check | Gets who acts (the device, the person and the role) and what is asked (an area, a risk and whose it is), and answers allow or deny with a reason |
| Tool | Has a name, its module, a description and parameters for the model, and a risk |
| Lists | Lists the lists, adds an item and reads the items |
| AI provider | Streams one turn of the model; the conversation runs the tools and asks again |
| Speech to text | Takes a stream of audio and gives the events of the speech design, with the text at an end of turn |
| Text to speech | Takes clauses and gives audio marked with its clause |
| Wake word | Gives a score from 0 to 1 |
| Speaker match | Gets the voiceprints handed to it and answers a person or unrecognised |

A thread that needs a different shape changes it in a small pull
request, as for every contract.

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
  The licence check allows MIT, Apache-2.0, BSD-3-Clause, ISC and
  MPL-2.0, the licences of the starting list, and Unicode-3.0, which the
  Unicode tables inside common crates carry. It also allows 0BSD, which
  asks for nothing and so fits GPLv3 and hardware that is sold; the
  message builder of `lettre` needs a crate under it
  (`quoted_printable`). It also allows CDLA-Permissive-2.0, a permissive
  licence for data: it allows use, change and sharing, also in a product
  that is sold. `webpki-root-certs`, Mozilla's list of root
  certificates, carries it and comes in through `genai`. Any other
  licence fails
  the check until it is added by hand, after checking that it fits
  GPLv3 and hardware that is sold.

### The starting list of crates

These are existing crates, adopted as a start and adjusted while
building.

| Need | Crate | Licence |
|---|---|---|
| Async runtime | `tokio` | MIT |
| Async interfaces | `async-trait` | MIT or Apache-2.0 |
| WebSocket | `axum` on the server, `tokio-tungstenite` in the native client, `gloo-net` in the browser | MIT or Apache-2.0 |
| HTTP | `axum` and `tower-http` | MIT |
| Types to TypeScript | `serde` and `ts-rs` | MIT |
| SQLite | `rusqlite`, with `sqlite-wasm-rs` only for the voice page after the first release, if that page keeps data | MIT |
| Migrations | `rusqlite_migration` | Apache-2.0 |
| mDNS | `mdns-sd` | Apache-2.0 or MIT |
| TLS | `rustls`, `rcgen` | Apache-2.0, ISC or MIT |
| Passcodes and passkeys | `argon2`, `webauthn-rs` | MIT or Apache-2.0; MPL-2.0 |
| Device keys | `ed25519-dalek`, `x25519-dalek`, `chacha20poly1305` | BSD-3-Clause; BSD-3-Clause; Apache-2.0 or MIT |
| Audio | `cpal`, `rodio` | Apache-2.0; MIT or Apache-2.0 |
| Opus | `opus` | MIT or Apache-2.0 |
| Resampling | `rubato` | MIT or Apache-2.0 |
| Speech models | `sherpa-onnx` (version 2) | Apache-2.0 |
| Local voices | `ort`, linked to sherpa-onnx's ONNX Runtime, and espeak-ng built from source | `ort`: MIT or Apache-2.0. ONNX Runtime: MIT. espeak-ng: GPL-3.0-or-later |
| Echo cancellation | `sonora` | BSD-3-Clause |
| Time and schedules | `croner`, `jiff` | MIT |
| Email | `async-imap`, `mail-parser`, `lettre` | MIT or Apache-2.0; Apache-2.0 or MIT; MIT |
| Tailscale | the official `tailscale` crate (unfinished: no Android yet) | BSD-3-Clause |
| AI provider clients | our own (decision 1189), so no crate and no licence of its own; `genai` (MIT or Apache-2.0) stays only until the OpenRouter client is ours | none; `genai`: MIT or Apache-2.0 |
| MCP | `rmcp` | Apache-2.0 |
| Logging | `tracing`, with `tracing-web` in the browser | MIT |
| Configuration | `toml` and `serde` | MIT or Apache-2.0 |
| Self-update | `self-replace`, `minisign-verify` | Apache-2.0; MIT |
| HTML cleaning | `ammonia` | MIT or Apache-2.0 |
| A2UI | `@a2ui/react` (TypeScript) | Apache-2.0 |
| Styling and motion | `tailwindcss` and `motion` (TypeScript) | MIT |
| Drawing the figure | `three` and `@pixiv/three-vrm` (TypeScript) | MIT |

PostgreSQL clients are not needed.

Migrations are numbered folders. A thread takes the next free number when
it opens its pull request, and renumbers if another pull request merged
first.

Our own code, where no crate fits:

- the event log and sync;
- checking and compiling A2UI: the `a2ui-express` crate compiles, pinned to an exact
  version, and our own code adds the type check and holds a screen back
  until it checks out (see
  [how screens are produced](a2ui.md#how-screens-are-produced));
- driving AI command-line tools;
- a certificate-pinning verifier;
- a thin WebSocket wrapper over native and browser;
- the server's update flow;
- a small crate that asks a Linux desktop to blur what is behind a window.
  See [desktop](clients/desktop.md#glass-over-the-desktop);
- the `figure` crate, which loads, poses and moves the character. See
  [the figure framework](figure/README.md).

### Crates that could be published

These are the crates the design describes as useful to others. The list
grows as such crates are found.

- The small crate that asks a Linux desktop to blur behind a window.

The token generator writes only our CSS, which is little to
publish.

## Git

- Pull requests go into `develop`. For now all work and every release,
  candidate or stable, is made from `develop`, and `main` is left as it
  is. This is expected to change later. Until it does, the release pull
  request from `develop` into `main` at the end of the first release is
  not needed.
- The plan lives in `docs/` as Markdown, not in GitHub issues.
- The product name is "Heem", and crates and binaries carry it.
- The web address is postponed, since nothing in the first release needs
  one. App identifiers are provisional until it is chosen. An Android
  app's identifier cannot be changed once the app is published. The
  Android release candidates use `app.heem.client`; see
  [the phone and tablet app](clients/mobile.md#the-android-build).

## Review and testing

Speed to a first working product comes before thorough testing.

- There are few tests. They run in CI, and they must pass.
- The owner starts the research threads, each in a thread of its own.
- **Each pull request is reviewed by Sol** before the owner sees it,
  and the findings are fixed: two or three rounds, and fewer when a
  round finds nothing major. What is still open after that is filed as
  an issue on GitHub. The owner then reviews and merges it.

## Test machines

Testing happens on the development virtual machine, for now, with one
exception: the first build task runs on the owner's Linux machine. CI
builds the programs and publishes them as a release candidate on
GitHub's releases page, and the owner downloads them from there. The
virtual machine can run an Android emulator, to test the app including
sound, and virtual machines inside it, to test other things such as
Linux desktops. `/dev/kvm` exists and nested virtualisation is passed
through (checked on the machine on 30 November 2026; 16 CPUs, 46 GB).

What is installed on the machine is in
[the development machine](../../development-machine.md).

## Build order

1. The set-up of the repository, then the core, the bridge and the
   message types. The first build task runs beside them, since only
   the glass layer and the launcher wait for its outcome.
2. The server, with pairing.
3. The component library and the admin panel.
4. The desktop app.
5. Voice.
6. The Android app.
7. The features.

It can change as we learn.

## Planning is finished

Planning is finished, and code may start, from 1 December 2026. The
Cargo workspace and CI are created by the set-up thread of
[the implementation plan](../../implementation-plan.md). The owner
starts each implementation thread himself, to pace how much usage the
project takes. No agent starts one unasked.

## Verified and assumed

Verified from documentation and source code on 30 November 2026:

- WebAuthn refuses an IP address as the relying party, and Chromium
  accepts any host name equal to the page's host, with a certificate
  from a trusted root. See
  <https://www.w3.org/TR/webauthn-3/>,
  <https://chromium.googlesource.com/chromium/src/+/main/components/webauthn/core/browser/webauthn_security_utils.cc>.
- WebKitGTK has no released WebAuthn support. See
  <https://bugs.webkit.org/show_bug.cgi?id=205350>.

Assumed:

- Safari and Firefox with a user-installed root behave as Chromium does.

## Open questions

- Reading: UniFFI is used for the Kotlin bindings if it works in the
  build. If it does not, the bindings are written by hand over JNI.
- Reading: the Rust tools are approved as suggested. The owner's answer
  changed only pnpm.
- Reading: Bun is the first choice and is used unless a tool we need
  does not work with it.
- Reading: "most of it" in Tailwind means that the glass and the few
  styles Tailwind cannot express stay as hand-written CSS.
- Where the translations live, when a second language is added. English
  is the only language at first, so this is not worked out now. The
  strings could sit in one folder at the root with a text direction for
  each language, or in each crate and app that uses them. The owner does
  not want this worked out before a second language is added.
- Which web address does the project use? heem.com, heem.app, heem.nl
  and heem.dev are taken. A prefix is likely, such as getheem.com.
- Do passkeys work with the server's own certificate? They need a secure
  page and a domain name in the browser. The owner
  does not want this worked out now.
- How does the core wait, for a time-out or the next ping, without a
  clock of its own: with a timer the platform provides, or with a tick
  the platform calls?
- Reading: "create an issue for this" means that removing the glass
  trial is tracked as GitHub issue 30 and is not decided further here.
  The issue proposes that the Launcher thread removes the trial after
  it has taken what it needs from the trial's canvas glass.