# The one place for commands, Rust and TypeScript alike.

# The ten crates that also build for the browser, with the web app's part of
# heem-bridge-wasm.
wasm_crates := "-p heem-protocol -p heem-core -p heem-modules -p heem-ai -p heem-figure -p heem-bridge -p heem-bridge-wasm -p heem-browser-database -p heem-device-store -p heem-device-copy --features heem-bridge-wasm/saved-copy"

# List the recipes.
default:
    @just --list

# Run every check, stopping at the first failure.
check:
    @echo "==> install"
    @just install
    @echo "==> tauri-locks"
    @just tauri-locks
    @echo "==> fmt-check"
    @just fmt-check
    @echo "==> lint"
    @just lint
    @echo "==> typecheck"
    @just typecheck
    @echo "==> test"
    @just test
    @echo "==> wasm"
    @just wasm
    @echo "==> unused"
    @just unused
    @echo "==> e2e"
    @just e2e
    @echo "==> e2e-saved-copy"
    @just e2e-saved-copy
    @echo "==> all checks passed"

# Check that the Cargo.lock of every Tauri `src-tauri` folder is current. They
# are not members of the workspace, so `cargo fetch --locked` misses them, and
# `just licences` needs them current.
tauri-locks:
    #!/usr/bin/env bash
    set -euo pipefail
    for manifest in $(find apps packages -path '*/node_modules' -prune -o -path '*/src-tauri/Cargo.toml' -print | sort); do
        if ! cargo metadata --locked --format-version 1 --manifest-path "$manifest" > /dev/null; then
            echo "error: $(dirname "$manifest")/Cargo.lock is behind its manifest." >&2
            echo "Refresh it with: cargo metadata --format-version 1 --manifest-path $manifest > /dev/null" >&2
            echo "and commit the changed Cargo.lock." >&2
            exit 1
        fi
    done

# Install the Bun dependencies from the lockfile, for every platform, and the
# npm packages of the figure checks (`just licences` reads both).
install:
    bun install --frozen-lockfile --cpu='*' --os='*'
    cd figures/tools/external && npm ci

# Apply formatting.
fmt:
    cargo fmt --all
    bunx biome format --write .

# Check formatting.
fmt-check:
    cargo fmt --all --check
    bunx biome format .

# Lint Rust and TypeScript.
lint:
    cargo clippy --workspace --all-targets -- -D warnings
    cargo clippy -p heem-bridge --features android-voice --all-targets -- -D warnings
    bunx biome lint .

# Type-check every TypeScript package.
typecheck:
    bun run --filter '*' typecheck

# Run the tests.
test:
    cargo nextest run --workspace --no-tests=pass
    cargo nextest run -p heem-bridge --features android-voice
    bunx vitest run --passWithNoTests

# Build the core for the browser.
wasm:
    cargo build --target wasm32-unknown-unknown {{wasm_crates}}

# Build the admin panel's browser bundle into packages/bridge/wasm (check builds
# it for e2e).
wasm-bundle:
    cargo build --release --target wasm32-unknown-unknown -p heem-bridge-wasm
    wasm-bindgen --target web --out-dir packages/bridge/wasm target/wasm32-unknown-unknown/release/heem_bridge_wasm.wasm
    wasm-opt -Oz -o packages/bridge/wasm/heem_bridge_wasm_bg.wasm packages/bridge/wasm/heem_bridge_wasm_bg.wasm

# Build the web app's browser bundle into packages/bridge/wasm-app: the core
# that keeps the saved copy in the browser, with SQLite.
wasm-bundle-app:
    cargo build --release --target wasm32-unknown-unknown -p heem-bridge-wasm --features saved-copy
    wasm-bindgen --target web --out-dir packages/bridge/wasm-app target/wasm32-unknown-unknown/release/heem_bridge_wasm.wasm
    wasm-opt -Oz -o packages/bridge/wasm-app/heem_bridge_wasm_bg.wasm packages/bridge/wasm-app/heem_bridge_wasm_bg.wasm

# Find unused dependencies.
unused:
    cargo shear

# Make the licence list of the whole workspace: target/licences/licences.json
# and THIRD-PARTY.txt. The apps read licences.json from their public folder,
# where it is not kept in git. Needs both installs, `bun install` at the root
# and `npm ci` in `figures/tools/external` (both in `just install`), and the
# model catalogue. No network: a locked package that no machine installs is read
# from xtask/src/licences/not_installed.toml and its vendored files.
licences:
    cargo run -q -p heem-xtask -- licences --out target/licences
    mkdir -p apps/web-admin/public apps/web-voice/public apps/client/public
    cp target/licences/licences.json apps/web-admin/public/licences.json
    cp target/licences/licences.json apps/web-voice/public/licences.json
    cp target/licences/licences.json apps/client/public/licences.json

# Make every icon of Heem from the one drawing in
# packages/assets/scripts/make-icons.ts. The results are kept in git.
icons:
    bun packages/assets/scripts/make-icons.ts

# Build the admin panel for production. Its About page reads the licence list,
# so that is made first; the build stops without it.
admin-panel: wasm-bundle licences
    bun run --filter @heem/web-admin build

# Build the web app for production. Its About page reads the licence list too, and
# the build stops without it: run `just licences` first. It is not made here,
# since a release makes it once, on another machine.
web-app: wasm-bundle-app
    bun run --filter @heem/web-voice build

# Make the Kotlin bindings of the Android voice service. They are read from
# the client's Android library, so that is built first.
android-bindings:
    cd apps/client && bun run tauri android build --apk --debug --target x86_64 --ci --config '{"version":"0.0.1-dev"}'
    cargo run -p heem-bridge --features uniffi-cli --bin uniffi-bindgen -- generate --library apps/client/src-tauri/target/x86_64-linux-android/debug/libheem_client_lib.so --language kotlin --out-dir apps/client/src-tauri/gen/android/app/src/main/java

# Prove the Android voice service on a real server and the emulator `heem-phone`:
# a wake clip fed to the microphone, screen off, starts a request, and a
# notification sent by the assistant shows on the phone. Evidence goes to
# target/android-voice-proof/evidence.
android-voice-proof:
    scripts/android-voice-proof.sh

# Prove the shared screens on the phone: the emulator `heem-phone`, a real
# server, taps by uiautomator. APK=<path> uses a prebuilt APK (a baseline), and
# PROOF_LABEL names the run's folder under target/android-phone-proof/.
phone-screens-proof:
    SCENARIO=phone-screens scripts/android-voice-proof.sh

# The proof of the household tablet: a tablet emulator (AVD=heem-tablet, made
# when missing) with the real app as the device owner, paired as a Household
# device and approved by an admin, against a real server: kiosk mode, the idle
# screen with its glance bars and wallpaper, dark by the hours, the wake word,
# the chip and the wrong-match touch. Shots and clauses go to
# target/household-tablet-proof/<PROOF_LABEL>/evidence. APK=<path> uses a prebuilt APK.
household-tablet-proof:
    scripts/household-tablet-proof.sh

# Sign in to the built admin panel on a real server, in a browser, and open the
# built web app from it.
# Other browser versions on the machine are left alone (no clean-up).
e2e: admin-panel web-app
    cargo build -p heem-server --bin heem-server
    PLAYWRIGHT_SKIP_BROWSER_GC=1 bun run --filter @heem/web-admin e2e:browser
    bun run --filter @heem/web-admin e2e
    bun run --filter @heem/web-admin e2e:people

# Test the saved copy of the web app in a browser, on a page of its own, with a
# real server and without one, a spoken conversation, and a call in the built web
# app. Talking downloads the speech models (200 MB), and keeps them in the folder
# HEEM_VOICE_MODELS if set. The web app's build needs the licence list: run
# `just licences` first.
e2e-saved-copy: web-app
    cargo build -p heem-server --bin heem-server
    PLAYWRIGHT_SKIP_BROWSER_GC=1 bun run --filter @heem/bridge e2e:browser
    bun run --filter @heem/bridge e2e:page
    bun run --filter @heem/bridge e2e

# Test the web app of a server package in a browser: the tarball is unpacked, its
# server runs as an installed one, and the folder is removed after. It builds
# nothing, and needs Ollama's port (11434) free.
e2e-package tarball:
    #!/usr/bin/env bash
    set -euo pipefail
    package="$(mktemp -d)"
    trap 'rm -rf "$package"' EXIT
    tar -xzf "{{tarball}}" -C "$package"
    PLAYWRIGHT_SKIP_BROWSER_GC=1 bun run --filter @heem/bridge e2e:browser
    HEEM_PACKAGE_DIR="$package" bun run --filter @heem/bridge e2e:package

# Measure how many listening household pages a small server can hear: a release
# server held to these cores and this memory, for about 15 minutes. Needs Linux
# with systemd, sudo without a password, and Ollama's port free. SERVER uses a
# server that is built already. See docs/reference/listening-pages.md.
measure-listening-pages cores="4" memory_gb="4":
    #!/usr/bin/env bash
    set -euo pipefail
    if [ -z "${SERVER:-}" ]; then
        cargo build --release --locked -p heem-server
    fi
    HEEM_MEASURE_SERVER="${SERVER:-$PWD/target/release/heem-server}" \
        bun packages/bridge/e2e/measure/listening-pages.ts {{cores}} {{memory_gb}}

# Measure the figure of the built web app in a slowed-down Chromium: rough
# numbers. The web app's build needs the licence list: run `just licences` first.
measure-figure: web-app
    PLAYWRIGHT_SKIP_BROWSER_GC=1 bun run --filter @heem/bridge measure:browser
    bun run --filter @heem/bridge measure:figure
