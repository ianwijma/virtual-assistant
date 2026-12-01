#!/usr/bin/env bash
# Installs the tools Heem needs to build and test, on Ubuntu or Debian.
# The list is docs/development-machine.md. Safe to run again: whatever is
# already there at the right version is skipped (and needs no sudo).
#
#   scripts/install-tools.sh              everything needed to build
#   scripts/install-tools.sh --check      only print the table, install nothing
#   --no-system   no apt, no sudo (system packages, Java, Node, extras)
#   --no-android  skip the Android SDK
#   --avd         also create the emulator phone `heem-phone` (large download)
#   --extras      also Ollama, Docker, Blender (not needed to build)
#
# Not installed, they need the owner's sign-in: gh, Claude Code, Codex,
# Tailscale. No secret is written; keys live in ~/.heem-secrets.env.
set -euo pipefail

# ---- Versions (the table in docs/development-machine.md) -------------------
NEXTEST_VERSION=0.9.152
DENY_VERSION=0.22.2
SHEAR_VERSION=1.14.1
SCCACHE_VERSION=0.20.1
TAURI_CLI_VERSION=2.13.0
JUST_VERSION=1.45.0
BINARYEN_VERSION=120
BUN_VERSION=1.3.9
NODE_MAJOR=22
JAVA_MAJOR=17
ANDROID_PLATFORM=36
ANDROID_TAURI_PLATFORM=37.0 # not in the doc: Tauri 2.13's Android template compiles against it
ANDROID_BUILD_TOOLS=36.0.0
ANDROID_NDK_VERSION=28.2.13676358
ANDROID_CMDLINE_TOOLS_BUILD=11076708 # only the bootstrap; sdkmanager updates itself
ANDROID_AVD_IMAGE="system-images;android-36;google_apis;x86_64"
RUST_EXTRA_TARGETS="aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android aarch64-unknown-linux-gnu"
# ----------------------------------------------------------------------------

MODE=install
DO_SYSTEM=1 DO_ANDROID=1 DO_AVD=0 DO_EXTRAS=0
for arg in "$@"; do
  case "$arg" in
    --check) MODE=check ;;
    --no-system) DO_SYSTEM=0 ;;
    --no-android) DO_ANDROID=0 ;;
    --avd) DO_AVD=1 ;;
    --extras) DO_EXTRAS=1 ;;
    -h | --help) sed -n '2,15p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "unknown flag: $arg" >&2; exit 2 ;;
  esac
done

# Check mode only reports: rustup must not install a toolchain when probed.
[ "$MODE" = check ] && export RUSTUP_AUTO_INSTALL=0

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO"

say() { printf '\n== %s\n' "$*"; }
have() { command -v "$1" >/dev/null 2>&1; }
SUDO=""
[ "$(id -u)" -ne 0 ] && SUDO="sudo"

# Paths and environment for this run (same shape as ~/.heem-dev-env).
if [ -z "${ANDROID_HOME:-}" ]; then
  if [ -d /workspace/tools ]; then ANDROID_HOME=/workspace/tools/android-sdk; else ANDROID_HOME="$HOME/android-sdk"; fi
fi
ARCH_DEB="$(dpkg --print-architecture 2>/dev/null || echo amd64)"
JAVA_HOME="${JAVA_HOME:-/usr/lib/jvm/java-${JAVA_MAJOR}-openjdk-${ARCH_DEB}}"
NDK_HOME="${NDK_HOME:-$ANDROID_HOME/ndk/$ANDROID_NDK_VERSION}"
ANDROID_AVD_HOME="${ANDROID_AVD_HOME:-$(dirname "$ANDROID_HOME")/android-avd}"
export ANDROID_HOME ANDROID_SDK_ROOT="$ANDROID_HOME" ANDROID_AVD_HOME JAVA_HOME NDK_HOME ANDROID_NDK_HOME="$NDK_HOME"
export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$PATH"
# Install without the compile cache: it may not be installed yet.
unset RUSTC_WRAPPER

# The Rust version comes from rust-toolchain.toml.
RUST_CHANNEL="$(grep -E '^channel[[:space:]]*=' rust-toolchain.toml | head -1 | sed -E 's/.*"([^"]+)".*/\1/')"
# The wasm-bindgen version comes from the workspace pin in Cargo.toml.
WASM_BINDGEN_VERSION=""
wb_line="$(grep -E '^wasm-bindgen[[:space:]]*=' Cargo.toml | head -1 || true)"
if [[ "$wb_line" =~ \"=?([0-9]+\.[0-9]+\.[0-9]+)\" ]]; then WASM_BINDGEN_VERSION="${BASH_REMATCH[1]}"; fi

# ---- Install steps ----------------------------------------------------------

apt_ensure() {
  local missing=() p
  for p in "$@"; do dpkg -s "$p" >/dev/null 2>&1 || missing+=("$p"); done
  if [ "${#missing[@]}" -gt 0 ]; then
    echo "apt: installing ${missing[*]}"
    $SUDO apt-get update -y
    $SUDO env DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends "${missing[@]}"
  fi
}

install_system() {
  say "System packages"
  have apt-get || { echo "apt-get not found: this script targets Ubuntu/Debian" >&2; exit 1; }
  apt_ensure build-essential curl wget file unzip xz-utils git ca-certificates pkg-config clang libclang-dev cmake mold \
    libwebkit2gtk-4.1-dev libgtk-3-dev libssl-dev libxdo-dev libayatana-appindicator3-dev librsvg2-dev patchelf \
    libasound2-dev libpipewire-0.3-dev libspa-0.2-dev \
    ffmpeg qemu-system-x86 qemu-utils "openjdk-${JAVA_MAJOR}-jdk-headless" binaryen nodejs npm
  ensure_node
  ensure_wasm_opt
}

ensure_node() {
  local major
  major="$(node --version 2>/dev/null | sed -E 's/^v([0-9]+).*/\1/' || true)"
  if [ "$major" != "$NODE_MAJOR" ]; then
    echo "Node $NODE_MAJOR missing (found: ${major:-none}); using NodeSource"
    if [ -n "$SUDO" ]; then
      curl -fsSL "https://deb.nodesource.com/setup_${NODE_MAJOR}.x" | sudo -E bash -
    else
      curl -fsSL "https://deb.nodesource.com/setup_${NODE_MAJOR}.x" | bash -
    fi
    $SUDO env DEBIAN_FRONTEND=noninteractive apt-get install -y nodejs
  fi
}

ensure_wasm_opt() {
  # Ubuntu's binaryen may differ from the wanted release: fetch that one.
  local found
  found="$(wasm-opt --version 2>/dev/null | sed -E 's/.*version ([0-9]+).*/\1/' || true)"
  [ "$found" = "$BINARYEN_VERSION" ] && return 0
  echo "wasm-opt $BINARYEN_VERSION wanted (found: ${found:-none}); downloading binaryen"
  local arch=x86_64 dir
  [ "$(uname -m)" = "aarch64" ] && arch=aarch64
  dir="$(mktemp -d)"
  curl -fsSL "https://github.com/WebAssembly/binaryen/releases/download/version_${BINARYEN_VERSION}/binaryen-version_${BINARYEN_VERSION}-${arch}-linux.tar.gz" | tar -xz -C "$dir"
  mkdir -p "$HOME/.local/bin" "$HOME/.local/lib"
  cp "$dir/binaryen-version_${BINARYEN_VERSION}/bin/wasm-opt" "$HOME/.local/bin/wasm-opt"
  cp -a "$dir"/binaryen-version_"${BINARYEN_VERSION}"/lib/libbinaryen* "$HOME/.local/lib/" 2>/dev/null || true
  rm -rf "$dir"
}

install_rust() {
  say "Rust $RUST_CHANNEL"
  if ! have rustup; then
    curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs | sh -s -- -y --default-toolchain none --no-modify-path
    export PATH="$HOME/.cargo/bin:$PATH"
  fi
  if ! rustup toolchain list | grep -q "^${RUST_CHANNEL}-"; then
    rustup toolchain install "$RUST_CHANNEL" --profile minimal -c rustfmt -c clippy -c rust-src -t wasm32-unknown-unknown
  fi
  local installed t
  installed="$(rustup target list --installed --toolchain "$RUST_CHANNEL")"
  for t in wasm32-unknown-unknown $RUST_EXTRA_TARGETS; do
    grep -qx "$t" <<<"$installed" || rustup target add --toolchain "$RUST_CHANNEL" "$t"
  done
}

# cargo_tool <crate> <version> <version command...>: skip if the version is there.
cargo_tool() {
  local crate="$1" want="$2"
  shift 2
  if "$@" 2>/dev/null | grep -qF "$want"; then return 0; fi
  echo "installing $crate $want"
  if have cargo-binstall && cargo binstall --no-confirm --locked "$crate@$want"; then return 0; fi
  cargo install --locked "$crate" --version "$want"
}

install_cargo_tools() {
  say "Cargo tools"
  if ! have cargo-binstall; then
    curl -fsSL https://raw.githubusercontent.com/cargo-bins/cargo-binstall/main/install-from-binstall-release.sh | bash \
      || cargo install --locked cargo-binstall
  fi
  cargo_tool cargo-nextest "$NEXTEST_VERSION" cargo-nextest nextest --version
  cargo_tool cargo-deny "$DENY_VERSION" cargo-deny --version
  cargo_tool cargo-shear "$SHEAR_VERSION" cargo-shear --version
  cargo_tool sccache "$SCCACHE_VERSION" sccache --version
  cargo_tool tauri-cli "$TAURI_CLI_VERSION" cargo-tauri tauri --version
  cargo_tool just "$JUST_VERSION" just --version
  if [ -n "$WASM_BINDGEN_VERSION" ]; then
    cargo_tool wasm-bindgen-cli "$WASM_BINDGEN_VERSION" wasm-bindgen --version
  else
    echo "warning: no wasm-bindgen pin found in Cargo.toml; wasm-bindgen-cli not installed" >&2
  fi
}

install_bun() {
  say "Bun $BUN_VERSION"
  [ "$(bun --version 2>/dev/null || true)" = "$BUN_VERSION" ] && return 0
  curl -fsSL https://bun.sh/install | bash -s "bun-v${BUN_VERSION}"
  mkdir -p "$HOME/.local/bin"
  ln -sf "$HOME/.bun/bin/bun" "$HOME/.local/bin/bun"
  ln -sf "$HOME/.bun/bin/bun" "$HOME/.local/bin/bunx"
}

install_android() {
  say "Android SDK in $ANDROID_HOME"
  if [ ! -x "$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager" ]; then
    local tmp
    tmp="$(mktemp -d)"
    mkdir -p "$ANDROID_HOME/cmdline-tools"
    curl -fsSL -o "$tmp/cmdline.zip" "https://dl.google.com/android/repository/commandlinetools-linux-${ANDROID_CMDLINE_TOOLS_BUILD}_latest.zip"
    unzip -q "$tmp/cmdline.zip" -d "$tmp"
    rm -rf "$ANDROID_HOME/cmdline-tools/latest"
    mv "$tmp/cmdline-tools" "$ANDROID_HOME/cmdline-tools/latest"
    rm -rf "$tmp"
  fi
  local want=()
  [ -d "$ANDROID_HOME/platform-tools" ] || want+=("platform-tools")
  [ -d "$ANDROID_HOME/emulator" ] || want+=("emulator")
  [ -d "$ANDROID_HOME/platforms/android-$ANDROID_PLATFORM" ] || want+=("platforms;android-$ANDROID_PLATFORM")
  # Tauri's generated Android project compiles against platform 37.0; Gradle
  # would fetch it by itself, so install it up front (found in the set-up trial).
  [ -d "$ANDROID_HOME/platforms/android-$ANDROID_TAURI_PLATFORM" ] || want+=("platforms;android-$ANDROID_TAURI_PLATFORM")
  [ -d "$ANDROID_HOME/build-tools/$ANDROID_BUILD_TOOLS" ] || want+=("build-tools;$ANDROID_BUILD_TOOLS")
  [ -d "$NDK_HOME" ] || want+=("ndk;$ANDROID_NDK_VERSION")
  if [ "${#want[@]}" -gt 0 ]; then
    # `yes` exits with SIGPIPE when sdkmanager stops reading; that is fine.
    { yes || true; } 2>/dev/null | sdkmanager --licenses >/dev/null || true
    sdkmanager "${want[@]}"
  fi
  if [ "$DO_AVD" = 1 ] && [ ! -d "$ANDROID_AVD_HOME/heem-phone.avd" ]; then
    sdkmanager "$ANDROID_AVD_IMAGE"
    mkdir -p "$ANDROID_AVD_HOME"
    echo no | avdmanager create avd -n heem-phone -k "$ANDROID_AVD_IMAGE" --device pixel_8 --force
  fi
}

install_extras() {
  say "Extras (Ollama, Docker, Blender)"
  have ollama || curl -fsSL https://ollama.com/install.sh | sh
  apt_ensure docker.io blender
}

write_env_file() {
  local f="$HOME/.heem-dev-env"
  [ -e "$f" ] && return 0
  say "Writing $f (no secrets)"
  cat >"$f" <<EOF
# Tools for the Heem build. Source it from ~/.bashrc, before the interactive
# guard, so that agent shells get it too. Written by scripts/install-tools.sh.
export PATH="\$HOME/.cargo/bin:\$HOME/.local/bin:\$PATH"
export JAVA_HOME=$JAVA_HOME
export ANDROID_HOME=$ANDROID_HOME
export ANDROID_SDK_ROOT="\$ANDROID_HOME"
export ANDROID_AVD_HOME=$ANDROID_AVD_HOME
export NDK_HOME="\$ANDROID_HOME/ndk/$ANDROID_NDK_VERSION"
export ANDROID_NDK_HOME="\$NDK_HOME"
export PATH="\$ANDROID_HOME/cmdline-tools/latest/bin:\$ANDROID_HOME/platform-tools:\$ANDROID_HOME/emulator:\$PATH"
# One compile cache shared by every worktree.
export RUSTC_WRAPPER=sccache
export SCCACHE_DIR=${HEEM_SCCACHE_DIR:-$HOME/.cache/sccache}
export SCCACHE_CACHE_SIZE=${HEEM_SCCACHE_SIZE:-40G}
# Secrets (API keys) live in ~/.heem-secrets.env, which is not in any repository.
[ -f "\$HOME/.heem-secrets.env" ] && . "\$HOME/.heem-secrets.env"
EOF
}

# Source the env file from ~/.bashrc, once, before the interactive guard of a
# stock Ubuntu ~/.bashrc, so that agent shells get it too: prepend the line.
hook_bashrc() {
  local rc="$HOME/.bashrc" line tmp
  line=". \"\$HOME/.heem-dev-env\""
  # A symlinked ~/.bashrc (dotfile managers): write to its target, keep the link.
  rc="$(readlink -f "$rc")"
  if [ -f "$rc" ] && grep -qF -- "$line" "$rc"; then return 0; fi
  say "Adding the env file to $rc"
  tmp="$(mktemp)"
  { echo "$line"; [ -f "$rc" ] && cat "$rc"; true; } >"$tmp"
  cat "$tmp" >"$rc" # not mv: keeps the file's mode and owner
  rm -f "$tmp"
}

# ---- Verification -----------------------------------------------------------

FAILED=0
DIFFERS=0
printf_row() { printf '%-26s %-14s %-24s %s\n' "$@"; }

# row <name> <wanted> <found> [exact]: found empty means missing (fails).
# A different version only warns, unless "exact" (wasm-bindgen must match).
row() {
  local name="$1" want="$2" found="$3" exact="${4:-}" status
  if [ -z "$found" ]; then
    status="MISSING"; FAILED=1
  elif [ -z "$want" ] || [[ "$found" == *"$want"* ]]; then
    status="ok"
  elif [ -n "$exact" ]; then
    status="WRONG VERSION"; FAILED=1
  else
    status="differs"; DIFFERS=1
  fi
  printf_row "$name" "${want:--}" "${found:-none}" "$status"
}

ver() { "$@" 2>/dev/null | head -1 | grep -oE '[0-9]+(\.[0-9]+)+' | head -1 || true; }

verify() {
  say "Verification"
  printf_row Tool Wanted Found Status
  local f
  # Never install in check mode: only probe a toolchain that is already there.
  f=""
  if rustup toolchain list 2>/dev/null | grep -q "^${RUST_CHANNEL}-"; then
    f="$(rustup run "$RUST_CHANNEL" rustc --version 2>/dev/null | cut -d' ' -f2 || true)"
  fi
  row "rust (rust-toolchain.toml)" "$RUST_CHANNEL" "$f" exact
  f="$(rustup component list --installed --toolchain "$RUST_CHANNEL" 2>/dev/null | grep -cE '^(rustfmt|clippy|rust-src)' || true)"
  row "rustfmt+clippy+rust-src" "3" "${f/#0/}"
  local installed t missing=""
  installed="$(rustup target list --installed --toolchain "$RUST_CHANNEL" 2>/dev/null || true)"
  for t in wasm32-unknown-unknown $RUST_EXTRA_TARGETS; do
    [ "$DO_ANDROID" = 0 ] && [[ "$t" == *android* ]] && continue
    grep -qx "$t" <<<"$installed" || missing="$missing $t"
  done
  if [ -z "$missing" ]; then row "rust targets (6)" "" "all"; else row "rust targets" "" ""; echo "  missing:$missing"; fi
  row cargo-nextest "$NEXTEST_VERSION" "$(ver cargo-nextest nextest --version)"
  row cargo-deny "$DENY_VERSION" "$(ver cargo-deny --version)"
  row cargo-shear "$SHEAR_VERSION" "$(ver cargo-shear --version)"
  row sccache "$SCCACHE_VERSION" "$(ver sccache --version)"
  row "tauri-cli" "$TAURI_CLI_VERSION" "$(ver cargo-tauri tauri --version)"
  row just "$JUST_VERSION" "$(ver just --version)"
  row "wasm-bindgen (pin)" "$WASM_BINDGEN_VERSION" "$(ver wasm-bindgen --version)" exact
  row wasm-opt "$BINARYEN_VERSION" "$(wasm-opt --version 2>/dev/null | sed -E 's/.*version ([0-9]+).*/\1/' || true)"
  row bun "$BUN_VERSION" "$(ver bun --version)"
  row node "$NODE_MAJOR" "$(ver node --version)"
  row npm "" "$(ver npm --version)"
  row java "$JAVA_MAJOR" "$( (java -version 2>&1 || true) | head -1 | grep -oE '[0-9]+(\.[0-9]+)+' | head -1 || true)"
  row "webkit2gtk-4.1" "" "$(pkg-config --modversion webkit2gtk-4.1 2>/dev/null || true)"
  row "alsa" "" "$(pkg-config --modversion alsa 2>/dev/null || true)"
  row "pipewire" "" "$(pkg-config --modversion libpipewire-0.3 2>/dev/null || true)"
  for f in clang cmake mold pkg-config; do row "$f" "" "$(ver "$f" --version)"; done
  row ffmpeg "" "$(ver ffmpeg -version)"
  row qemu "" "$(ver qemu-system-x86_64 --version)"
  if [ "$DO_ANDROID" = 1 ]; then
    row "android platform $ANDROID_PLATFORM" "" "$([ -d "$ANDROID_HOME/platforms/android-$ANDROID_PLATFORM" ] && echo yes)"
    row "android platform $ANDROID_TAURI_PLATFORM" "" "$([ -d "$ANDROID_HOME/platforms/android-$ANDROID_TAURI_PLATFORM" ] && echo yes)"
    row "android build-tools" "$ANDROID_BUILD_TOOLS" "$(ls "$ANDROID_HOME/build-tools" 2>/dev/null | grep -Fx "$ANDROID_BUILD_TOOLS" || true)"
    row "android ndk" "$ANDROID_NDK_VERSION" "$(ls "$ANDROID_HOME/ndk" 2>/dev/null | grep -Fx "$ANDROID_NDK_VERSION" || true)"
    row adb "" "$(ver adb --version)"
    row emulator "" "$(ver emulator -version)"
  fi
  echo
  echo "Optional, not checked: Ollama, Docker, Blender, emulator phone heem-phone."
  echo "Need the owner's sign-in, install yourself: gh, Claude Code, Codex, Tailscale."
  [ "$DIFFERS" = 1 ] && echo "Some versions differ from the doc: shown as 'differs'. Not fatal."
  if [ "$FAILED" = 1 ]; then echo "FAILED: a required tool is missing or at the wrong version."; return 1; fi
  echo "All required tools present."
}

# ---- Run --------------------------------------------------------------------

if [ "$MODE" = install ]; then
  [ "$DO_SYSTEM" = 1 ] && install_system
  install_rust
  install_cargo_tools
  install_bun
  [ "$DO_ANDROID" = 1 ] && install_android
  [ "$DO_SYSTEM" = 1 ] && [ "$DO_EXTRAS" = 1 ] && install_extras
  write_env_file
  hook_bashrc
fi
verify
