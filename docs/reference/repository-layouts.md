# Repository layouts and Rust tools

Research into how real projects lay out a monorepo of Rust and
TypeScript, and which tools they use for Rust itself. It serves
[the repository layout](../design/technical/repository.md) and the
layout in [the implementation plan](../implementation-plan.md#the-layout).
Nothing here is decided. The front end tools (Vite, React, Vitest,
TypeScript, Biome, Storybook) are decided and not looked at again.

Researched on 1 December 2026 from each project's default branch: the
tree, root manifests, toolchain file and CI workflows. Nothing was built.

## In short

- `crates/` + `packages/` + `apps/` is the common shape. Folder names
  are short or prefixed; package names carry the prefix.
- The Tauri project sits inside its app; the WebAssembly crate sits in
  `crates/` and writes into an npm package folder.
- Versions are declared once in `[workspace.dependencies]` (all nine),
  lints once in `[workspace.lints]` (six). Seven of nine use no
  Turborepo or Nx.

## The projects

Chosen for being close to Heem: a Rust core under several apps, Tauri,
a WebAssembly build of the core, types generated for TypeScript. All
nine had commits in the last two weeks.

Dropped: AppFlowy (the front end is Flutter); Rivet (SDKs in five
languages, a different problem); plugins-workspace (one note under
Tauri). Not opened, as the nine already cover their shape: Matrix
rust-sdk and Element X (no TypeScript), Deno, Rspack, Hoppscotch.

### Spacedrive: a Rust core under Tauri, mobile, server and CLI

```text
apps/       cli  mobile  native  server  tauri  web
core/       the core crate (sd-core)
crates/     actors  crypto  fs-watcher  images  sdk  store  ... (30)
packages/   assets  config  interface  swift-client  ts-client
adapters/   extensions/   scripts/   xtask/   docs/
apps/tauri/ src/  src-tauri/  sd-tauri-core/  crates/  assets/
```

- `crates/<name>` holds package `sd-<name>`. Tauri in
  `apps/tauri/src-tauri`, web code beside it; screens in
  `packages/interface`; assets in `packages/assets`.
- Types: `specta` (a fork) into `packages/ts-client`. Bun workspaces,
  `justfile` and `xtask/`, no orchestrator.
- CI: rust-cache, clippy, rustfmt, mold, paths-filter, tauri-action,
  an ARM runner. Pins Rust 1.97.1.

### Cap: many small crates, TypeScript web app

```text
apps/      cli  desktop-gpui  web  media-server  mobile-ios  ...
crates/    audio  camera  editor  export  media  recording  ... (70+)
packages/  database  ui  utils  web-api-contract  tsconfig  ...
infra/  packaging/  scripts/  vendor/  patches/
```

- `crates/<name>` holds `cap-<name>`; a `workspace-hack` crate. The
  desktop app moved from Tauri to GPUI; no `src-tauri` is left.
- Types: `specta`. Bun workspaces with **Turborepo**.
- CI: nextest, clippy, rustfmt, lld, paths-filter, ARM runners, a merge
  queue. Pins 1.88.0.

### Yaak: Tauri app, Rust split by where it runs

```text
apps/           yaak-client (React)  yaak-proxy
crates/         yaak-core  yaak-models  yaak-http  yaak-wasm  ... (no Tauri)
crates-tauri/   yaak-app-client (the Tauri project)  yaak-window  ...
crates-server/  crates-cli/  crates-proxy/
packages/       ui  theme  tailwind-config  model-store  ...
plugins/  npm/  flatpak/
```

- Prefix in folder and package. `crates/` must not depend on Tauri.
  The Tauri project sits apart from the React app; `frontendDist`
  points at `../../dist/apps/yaak-client`.
- Types: `ts-rs`, into a committed `bindings/` folder per crate. npm
  workspaces. CI: rust-cache, tauri-action. No pinned toolchain.

### AFFiNE: Rust add-ons inside a TypeScript monorepo

```text
packages/backend/   server  native
packages/common/    native  nbstore  infra  theme  ...
packages/frontend/  apps/{web,electron,android,ios,mobile}  core  component  native
blocksuite/  tests/  tools/  scripts/
```

- Crates sit beside the TS package they serve, as `native/`. Types:
  `napi-rs`. Yarn workspaces with its own CLI.
- CI: nextest, clippy, rust-cache, paths-filter, an ARM runner,
  `deny.toml`. Pins 1.97.1.

### Bitwarden: a Rust SDK for WebAssembly, Kotlin and Swift

```text
crates/             bitwarden-core  bitwarden-crypto  bitwarden-wasm-internal
                    bitwarden-uniffi  wasm-bindgen-cli-runner  ... (50+)
bitwarden_license/  commercial crates
e2e/                kotlin  swift  wasm
support/  test-vectors/  scripts/
```

- Prefix in folder and package. `bitwarden-wasm-internal` builds with
  `cargo build`, `wasm-bindgen` and `wasm-opt` into an `npm/` folder.
  The apps live in `bitwarden/clients` (Nx) and take it as an npm
  package.
- Types: `tsify` with `wasm-bindgen`; `uniffi` for Kotlin and Swift.
- CI: rust-cache, clippy, cargo-udeps, cargo-hack, cross, `deny.toml`.
  Cargo tools pinned in `[workspace.metadata.bin]`. Pins 1.99.0.

### Tauri: the framework itself

```text
crates/     tauri  tauri-build  tauri-cli  tauri-runtime  tauri-utils  ...
packages/   api  cli  api-e2e
examples/   api  helloworld  multiwindow  ...
bench/  audits/  supply-chain/
```

- `crates/tauri-<name>`; pnpm with `pnpm -F`. In plugins-workspace,
  each `plugins/<name>/` holds its crate, `guest-js/`, `android/` and
  `ios/` together.
- CI: rust-cache, cargo-audit, cargo-vet, rustfmt, cross,
  cargo-zigbuild, taplo, paths-filter, `tauri android build`; releases
  with covector. No pinned toolchain.

### Biome: Rust tool with a WebAssembly build for npm

```text
crates/    biome_cli  biome_wasm  biome_js_parser  ... (150+)
packages/  @biomejs/{biome, wasm-web, wasm-bundler, wasm-nodejs, js-api, cli-*}
xtask/     codegen  coverage  publish_crates  rules_check
e2e-tests/  fuzz/  scripts/
```

- `crates/biome_<name>`; pnpm, no orchestrator. `crates/biome_wasm` is
  built by `wasm-pack` straight into `packages/@biomejs/wasm-web` and
  its siblings. Types from its own generator in `xtask/`.
- CI: nextest, cargo-deny, cargo-udeps, rustfmt, `just`, ARM runners,
  paths-filter; also `wasm-bindgen-cli` and `wasm-opt`.

### Zed: workspace conventions at scale (pure Rust)

```text
crates/    editor  gpui  project  language  collab  ... (250+)
extensions/  tooling/  script/  assets/  legal/  nix/
```

- `crates/<name>`, no prefix. CI: nextest, sccache, clippy, rustfmt,
  cargo-shear, typos; workflows generated by `cargo xtask`. Pins
  1.100.0.

### Turborepo: Rust CLI, TypeScript packages

```text
crates/    turborepo-cache  turborepo-lib  turborepo-api-client  ... (60+)
packages/  turbo  create-turbo  turbo-types  eslint-plugin-turbo  ...
apps/      docs
examples/  turborepo-tests/
```

- `crates/turborepo-<name>`; pnpm with Turborepo; types with `ts-rs`.
- CI: nextest, cargo-deny, cargo-zigbuild, lld, rust-cache. Pins a
  nightly.

## Comparison

| Project | Crates | Prefix | Tauri sits | Types to TS | JS tasks | Pinned Rust | deny/audit |
|---|---|---|---|---|---|---|---|
| Spacedrive | `crates/`, `core/` | package only | `apps/tauri/src-tauri` | specta | Bun + just | yes | no |
| Cap | `crates/` | package only | (left Tauri) | specta | Turborepo | yes | no |
| Yaak | `crates*/` by layer | folder and package | `crates-tauri/` | ts-rs | npm | no | no |
| AFFiNE | beside TS packages | no | (Electron) | napi-rs | Yarn | yes | deny |
| Bitwarden | `crates/` | folder and package | (no app) | tsify, uniffi | npm | yes | deny |
| Tauri | `crates/` | folder and package | `examples/*/src-tauri` | own | pnpm | no | audit, vet |
| Biome | `crates/` | folder and package | none | own codegen | pnpm + just | yes | deny |
| Zed | `crates/` | no | none | none | none | yes | no |
| Turborepo | `crates/` | folder and package | none | ts-rs | Turborepo | nightly | deny |

## A. The layout

**Where the suggested tree agrees** with most projects: `crates/` + `packages/` + `apps/`,
the `heem-` prefix on packages, `bridge-wasm` in `crates/`, the server
binary under `apps/`.

**Where it differs.**

- *Root `tokens/` and `assets/`.* Projects make UI assets a package
  (Spacedrive's `packages/assets`), which still keeps them apart from
  the code, as the design asks, and lets apps import them by name.
- *`tools/`.* No project has a mixed `tools/` folder. A Rust build step
  goes in `xtask/` or a crate; a TypeScript step is a package script.
- *`apps/gallery/`.* Storybook is already decided as the component
  viewer; a second gallery app is likely the same thing.
- *Nine crates created at once.* That suits parallel threads. The split
  that matters is between crates that build for the browser and crates
  that touch hardware or the network (`voice`, `tailnet`): the core must
  not depend on them, or the WebAssembly build breaks. Yaak makes the
  same split with folders.

**Recommended tree** (a recommendation, not a decision):

```text
Cargo.toml  pnpm-workspace.yaml  package.json  justfile
rust-toolchain.toml  rustfmt.toml  deny.toml  biome.json
crates/
  protocol/      heem-protocol: message types; ts-rs writes packages/bridge/src/generated
  core/          heem-core: logic, no input or output; builds for the browser
  modules/       heem-modules: the features, one module per folder inside
  ai/            heem-ai
  figure/        heem-figure
  bridge/        heem-bridge: the one message interface
  bridge-wasm/   heem-bridge-wasm: output into packages/bridge/wasm (gitignored)
  voice/         heem-voice: native only
  tailnet/       heem-tailnet: native only
packages/
  ui/  screens/  bridge/  figure-view/
  tokens/        the token source and the generated CSS
  assets/        fonts, icons, sounds, logo
apps/
  server/        heem-server binary
  client/        Vite app; src-tauri/ inside, with gen/android/
  web-admin/     Vite app using packages/bridge with the WebAssembly core
figures/         figure build scripts (Blender), as now
xtask/           Rust build steps, only when one is needed (the token generator if in Rust)
docs/
```

One line per root folder:

- `crates/`: every library crate; one glob in `members`.
- `packages/`: everything a TypeScript app imports by name.
- `apps/`: everything that is shipped or deployed.
- `figures/`: not code; it has its own tools.
- `xtask/`: Rust build steps via `cargo xtask`; only once one exists.
- `docs/`: as now.

**`src-tauri` inside `apps/client`.** Recommended. It is what
`tauri init` makes, what the Tauri docs assume, and what Spacedrive
does. `tauri android init` puts the Android project in
`src-tauri/gen/android`, where the Kotlin voice service can live.
Yaak's separate `crates-tauri/` pays off only with several Tauri apps.

**Where the WebAssembly crate goes.** `crates/bridge-wasm`, built into
`packages/bridge/wasm`, as Biome builds into its npm packages.

**One crate per area or fewer.** Cargo builds small crates in parallel
and rebuilds only what changed; the cost is wiring, and threads need the
borders. Keep the nine; no crate per module before the first release.

## B. Rust tooling

| Need | Pick | Licence | Why | Seen in the nine |
|---|---|---|---|---|
| Formatting | rustfmt, with a short `rustfmt.toml` (stable options) | MIT/Apache-2.0 | Ships with Rust; nobody uses anything else | all |
| Lint | Clippy, `[workspace.lints]` in the root, `lints.workspace = true` per crate, `-D warnings` in CI | MIT/Apache-2.0 | One place for lint levels | 7 run clippy in CI; 6 use workspace lints |
| Tests | cargo-nextest 0.9.152 (13 Nov 2026), plus `cargo test --doc` | Apache-2.0/MIT | Faster, clearer output; one process per test | Cap, AFFiNE, Biome, Zed, Turborepo |
| Toolchain | `rust-toolchain.toml`, exact stable (1.100.1, 27 Nov 2026), with targets and components | – | Every worktree and CI build with the same compiler | 7 of 9 |
| Task runner | `just` 1.59.0 (15 Oct 2026); one `just check` | CC0-1.0 | Calls cargo and pnpm alike; reads like npm scripts | Spacedrive, Biome, Cap |
| Licences and advisories | cargo-deny 0.22.2 (27 Nov 2026) | MIT/Apache-2.0 | Licences, advisories, duplicates and sources in one tool | AFFiNE, Bitwarden, Biome, Turborepo |
| Unused dependencies | cargo-shear 1.14.1 (13 Nov 2026) | MIT | Stable toolchain; also finds unused workspace entries; can fix | Zed (udeps: Biome, Bitwarden) |
| Local cache, many worktrees | sccache 0.20.1 (24 Nov 2026) with `SCCACHE_BASEDIRS`; each worktree its own `target/` | Apache-2.0 | Shares compiled dependencies across worktree paths | Zed |
| CI cache | Swatinem/rust-cache 2.9.3 (20 Oct 2026) | LGPL-3.0 (CI only, not shipped) | Standard; caches `~/.cargo` and `target/` | 6 of 9 |
| Linker | Rust's default `rust-lld` | – | Default on x86-64 Linux since Rust 1.90; add mold only if linking is slow | Spacedrive uses mold |
| WebAssembly | `wasm-bindgen-cli` at the crate's exact version, then `wasm-opt` (binaryen 133) for releases | Apache-2.0/MIT; Apache-2.0 | One step fewer than wasm-pack; version kept in step with `Cargo.lock` | Bitwarden, Biome |
| Server on ARM64 | native `ubuntu-24.04-arm` runner; cargo-zigbuild 0.24.1 locally if ever needed | –; MIT | Free on public repositories; no emulation | 7 of 9 use ARM runners |
| Android | Tauri's own `tauri android build` | Apache-2.0/MIT | Builds the Rust library into the app; cargo-ndk only for a library outside Tauri | Tauri |
| Releases | tauri-action 1.0.0 (29 Jun 2026) for the client; a plain workflow for the server | MIT | Builds and uploads to a draft release | Spacedrive, Yaak |
| Installing tools in CI | taiki-e/install-action | Apache-2.0/MIT | Prebuilt binaries, seconds not minutes | Biome, Tauri, AFFiNE, Turborepo, Zed |
| JS tasks | plain pnpm (`pnpm -r`, `pnpm --filter`) | MIT | Six packages and three apps; Turborepo can come later | 7 of 9 use no Turborepo or Nx |

Notes on the alternatives:

- **cargo test** is enough for few tests; nextest skips doctests, hence
  `cargo test --doc` beside it. **cargo-audit** 0.23.0 checks advisories
  only. **cargo-machete** 0.10.1 guesses from source text;
  **cargo-udeps** 0.1.61 needs nightly. **cargo-make** has had no
  release since January 2025. **cargo xtask** suits Rust build steps,
  not pnpm.
- **A shared `CARGO_TARGET_DIR`** makes worktrees wait on one lock and
  rebuild each other's branches. sccache skips workspace crates in debug
  builds (incremental) unless `SCCACHE_ALLOW_INCREMENTAL=cache`; the
  gain is the dependencies, most of a clean build.
- **wasm-pack** 0.15.1 (30 Oct 2026) is maintained again, under the
  `wasm-bindgen` organisation since `rustwasm` closed in 2025. It is
  the simpler choice if one command matters more.
- **cross** 0.2.5 dates from February 2023 (main is active, unreleased).
  **cargo-ndk** 4.1.2 dates from August 2025.
- **cargo-dist** 0.34.0 makes installers; the server has its own update
  flow. **release-please** 17.11.2 or **release-plz** 0.4.3 can write
  versions and changelogs later.
- **Turborepo** 2.11.13 does not cache the Rust build, which dominates.

## C. For many agents in one repository

Worth copying:

- **`[workspace.dependencies]`** with `dep = { workspace = true }` per
  crate (all nine; already in the plan).
- **`[workspace.lints]`** with `lints.workspace = true` (six of nine).
- **Generated TypeScript committed and checked in CI** (Yaak commits
  ts-rs output; Tauri runs `check-generated-files`), so a message change
  shows on both sides of the diff.
- **Path filters in CI** (`dorny/paths-filter`, five of nine): a
  TypeScript-only pull request skips the Rust jobs, and the reverse.
- **CODEOWNERS** (five of nine) mirroring which thread owns which folder.
- **Cargo tools pinned in one place** (Bitwarden's
  `[workspace.metadata.bin]`), so every worktree runs the same versions.
- **`AGENTS.md` at the root** (six of nine), and later a merge queue
  (Cap) once several pull requests land a day.

Not worth it yet: a `workspace-hack` crate (Cap), CI workflows generated
from code (Zed), cargo-vet (Tauri).

## Verified and assumed

Verified on 1 December 2026 with the GitHub API, by reading each
repository's tree, root manifests and workflow files:

- The trees, crate names and workspace settings above: [Spacedrive](https://github.com/spacedriveapp/spacedrive), [Cap](https://github.com/CapSoftware/Cap), [Yaak](https://github.com/mountain-loop/yaak), [AFFiNE](https://github.com/toeverything/AFFiNE), [Bitwarden sdk-internal](https://github.com/bitwarden/sdk-internal), [Bitwarden clients](https://github.com/bitwarden/clients), [Tauri](https://github.com/tauri-apps/tauri), [plugins-workspace](https://github.com/tauri-apps/plugins-workspace), [Biome](https://github.com/biomejs/biome), [Zed](https://github.com/zed-industries/zed), [Turborepo](https://github.com/vercel/turborepo).
- Latest releases and licences from each tool's GitHub repository: [nextest](https://github.com/nextest-rs/nextest), [just](https://github.com/casey/just), [cargo-deny](https://github.com/EmbarkStudios/cargo-deny), [cargo-shear](https://github.com/Boshen/cargo-shear), [cargo-machete](https://github.com/bnjbvr/cargo-machete), [cargo-udeps](https://github.com/est31/cargo-udeps), [sccache](https://github.com/mozilla/sccache), [rust-cache](https://github.com/Swatinem/rust-cache), [mold](https://github.com/rui314/mold), [wasm-bindgen](https://github.com/wasm-bindgen/wasm-bindgen), [wasm-pack](https://github.com/wasm-bindgen/wasm-pack), [binaryen](https://github.com/WebAssembly/binaryen), [cross](https://github.com/cross-rs/cross), [cargo-zigbuild](https://github.com/rust-cross/cargo-zigbuild), [cargo-ndk](https://github.com/bbqsrc/cargo-ndk), [cargo-dist](https://github.com/axodotdev/cargo-dist), [tauri-action](https://github.com/tauri-apps/tauri-action), [release-please](https://github.com/googleapis/release-please), [release-plz](https://github.com/release-plz/release-plz), [Turborepo](https://github.com/vercel/turborepo), [Rust](https://github.com/rust-lang/rust/releases).
- `SCCACHE_BASEDIRS` and the incremental limits:
  [sccache Rust docs](https://github.com/mozilla/sccache/blob/main/docs/Rust.md).
- `rust-lld` is the default on x86-64 Linux since Rust 1.90:
  [Rust blog](https://blog.rust-lang.org/2025/09/01/rust-lld-on-1.90.0-stable).
- ARM64 runners are free in public repositories, and in private ones
  since January 2026 from the plan's minutes:
  [GitHub changelog](https://github.blog/changelog/2026-01-29-arm64-standard-runners-are-now-available-in-private-repositories).
  The Heem repository is public.
- The `rustwasm` organisation closed and wasm-bindgen moved:
  [Inside Rust blog](https://blog.rust-lang.org/inside-rust/2025/07/21/sunsetting-the-rustwasm-github-org).
  `gloo` now lives at [ranile/gloo](https://github.com/ranile/gloo) and is active.

Assumed:

- Tool counts come from searching workflows and composite actions; a
  tool called from a script may be missed.
- That nine small crates build no slower than three large ones for Heem.
  Not measured.
- That `wasm-bindgen-cli` pinned to the lockfile is less trouble than
  wasm-pack for us. Biome uses both.
- cargo-deny's licence as MIT or Apache-2.0: GitHub's API shows only
  Apache-2.0.
