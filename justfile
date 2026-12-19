# The one place for commands, Rust and TypeScript alike.

# The seven crates that also build for the browser.
wasm_crates := "-p heem-protocol -p heem-core -p heem-modules -p heem-ai -p heem-figure -p heem-bridge -p heem-bridge-wasm"

# List the recipes.
default:
    @just --list

# Run every check, stopping at the first failure.
check:
    @echo "==> install"
    @just install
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
    @echo "==> all checks passed"

# Install the Bun dependencies from the lockfile, for every platform.
install:
    bun install --frozen-lockfile --cpu='*' --os='*'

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

# Build the browser bundle into packages/bridge/wasm (check builds it for e2e).
wasm-bundle:
    cargo build --release --target wasm32-unknown-unknown -p heem-bridge-wasm
    wasm-bindgen --target web --out-dir packages/bridge/wasm target/wasm32-unknown-unknown/release/heem_bridge_wasm.wasm
    wasm-opt -Oz -o packages/bridge/wasm/heem_bridge_wasm_bg.wasm packages/bridge/wasm/heem_bridge_wasm_bg.wasm

# Find unused dependencies.
unused:
    cargo shear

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

# Sign in to the built admin panel on a real server, in a browser.
# Other browser versions on the machine are left alone (no clean-up).
e2e: wasm-bundle
    bun run --filter @heem/web-admin build
    cargo build -p heem-server --bin heem-server
    PLAYWRIGHT_SKIP_BROWSER_GC=1 bun run --filter @heem/web-admin e2e:browser
    bun run --filter @heem/web-admin e2e
    bun run --filter @heem/web-admin e2e:people
