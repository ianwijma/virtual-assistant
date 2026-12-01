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
    @echo "==> licences"
    @just licences
    @echo "==> unused"
    @just unused
    @echo "==> all checks passed"

# Install the Bun dependencies from the lockfile, for every platform, so the
# licence check sees the whole locked graph.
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
    bunx biome lint .

# Type-check every TypeScript package.
typecheck:
    bun run --filter '*' typecheck

# Run the tests.
test:
    cargo nextest run --workspace --no-tests=pass
    bunx vitest run --passWithNoTests

# Build the core for the browser.
wasm:
    cargo build --target wasm32-unknown-unknown {{wasm_crates}}

# Build the browser bundle into packages/bridge/wasm (not part of check).
wasm-bundle:
    cargo build --release --target wasm32-unknown-unknown -p heem-bridge-wasm
    wasm-bindgen --target web --out-dir packages/bridge/wasm target/wasm32-unknown-unknown/release/heem_bridge_wasm.wasm
    wasm-opt -Oz -o packages/bridge/wasm/heem_bridge_wasm_bg.wasm packages/bridge/wasm/heem_bridge_wasm_bg.wasm

# Check licences and advisories.
licences:
    cargo deny check
    bun scripts/check-licences.ts

# Find unused dependencies.
unused:
    cargo shear
