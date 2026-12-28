#!/usr/bin/env bash
# The device-control proof, on a real heem-server and the real desktop app
# (debug build, real core, no fake): Xvfb with an EWMH window manager,
# tauri-driver and WebKitWebDriver, the server with a mail sink and the stub AI
# (scripts/stub-ollama.ts answers "open the settings" with a call of the tool
# open_device_settings), and scripts/device-control-drive.ts, which pairs the
# app, speaks to the assistant from the app's chat, and checks that the app
# opens its Settings view while a second paired device receives nothing. With
# TARGET_APP set it then asks for the four window actions on an xeyes window.
#
# On a person's computer it stops after the set-up now: see issue #930.
#
# Needs: bun, cargo, sqlite3, ffmpeg, Xvfb, a built app
# (cd apps/client && bun run tauri build --debug --no-bundle; APP_BINARY
# overrides its path), and tools whose paths come from the environment:
#   TAURI_DRIVER, WEBKIT_WEBDRIVER (see scripts/desktop-screens-proof.sh),
#   XDOTOOL, WMCTRL   the xdotool and wmctrl binaries (apt-get download; dpkg -x)
#   WINDOW_MANAGER    an EWMH window manager, for example openbox (without one the
#                     app does not announce window control); WINDOW_MANAGER_ARGS
#                     its arguments, WINDOW_MANAGER_LIBS its LD_LIBRARY_PATH and
#                     WINDOW_MANAGER_DATA its XDG_DATA_DIRS
#   TOOL_LIBS         LD_LIBRARY_PATH for xdotool, wmctrl and the target app
#   TARGET_APP        the xeyes binary (x11-apps): the window the window actions
#                     are run on (xterm does not start in a user namespace)
# Run in a network namespace of its own (the stub takes Ollama's port):
#   unshare -rn bash -c 'ip link set lo up; DRIVE=1 ... bash scripts/device-control-proof.sh'
set -euo pipefail

REPO="$(cd "$(dirname "$0")/.." && pwd)"
PROOF_BASE="${PROOF_DIR:-$REPO/target/device-control-proof}"
mkdir -p "$PROOF_BASE"
OUT="$(mktemp -d "$PROOF_BASE/run.XXXXXX")"
EVIDENCE="${EVIDENCE:-$OUT/evidence}"
EMAIL="admin@example.org"
DEVICE_NAME="proof-desktop"
HTTPS_PORT=8443
MAIL_PORT=2525
STUB_PORT=11434
DRIVER_PORT=4444
DRIVE_DISPLAY="${DRIVE_DISPLAY:-:77}"
STUB_REPLY='Done.'

DATA="$OUT/data"
APP_HOME="$OUT/app-home"
LOG="$OUT/logs"
DB="$DATA/heem.db"
ADMIN_FILE="$OUT/admin.json"
PIDS=()

port_free() { ! (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null; }
say() { printf '\n== %s\n' "$*"; }
start() {
  local name="$1"
  shift
  "$@" >"$LOG/$name.log" 2>&1 &
  PIDS+=("$!")
}
wait_for() {
  local seconds="$1" what="$2" condition="$3"
  for _ in $(seq "$seconds"); do
    if eval "$condition" >/dev/null 2>&1; then return 0; fi
    sleep 1
  done
  echo "timed out waiting for: $what" >&2
  return 1
}
cleanup() {
  say "stopping what this run started"
  for pid in "${PIDS[@]}"; do kill "$pid" 2>/dev/null || true; done
  sleep 2
  for pid in "${PIDS[@]}"; do kill -9 "$pid" 2>/dev/null || true; done
}
trap cleanup EXIT

[ "${DRIVE:-}" = 1 ] || { echo "set DRIVE=1" >&2; exit 1; }
for port in "$STUB_PORT" "$HTTPS_PORT" "$MAIL_PORT" "$DRIVER_PORT"; do
  port_free "$port" || { echo "127.0.0.1:$port is taken (try unshare -rn)" >&2; exit 1; }
done
for tool in TAURI_DRIVER WEBKIT_WEBDRIVER XDOTOOL WMCTRL; do
  [ -x "${!tool:-}" ] || { echo "set $tool to the binary" >&2; exit 1; }
done
APP_BINARY="${APP_BINARY:-$REPO/apps/client/src-tauri/target/debug/heem-client}"
[ -x "$APP_BINARY" ] || { echo "build the app first (see the header)" >&2; exit 1; }

mkdir -p "$LOG" "$EVIDENCE" "$DATA" "$APP_HOME"
chmod 700 "$DATA"
echo "this run's folder: $OUT"
cd "$REPO"

say "building the server"
cargo build -p heem-server

say "starting the mail sink and the server"
start mail-sink bun scripts/proof-mail-sink.ts "$MAIL_PORT" "$OUT/mail"
RUST_LOG=info start server target/debug/heem-server --data-dir "$DATA" --https-port "$HTTPS_PORT" --http-port 8080
wait_for 60 "the server" 'grep -q "HTTPS on" "$LOG/server.log"'

say "first-run set-up over the connection"
PROOF_FIGURE=axolotl PROOF_ADMIN_FILE="$ADMIN_FILE" bun scripts/proof-setup.ts "$HTTPS_PORT" "$MAIL_PORT" "$OUT/mail" "$EMAIL"

say "starting the stub AI"
STUB_PORT="$STUB_PORT" STUB_REPLY="$STUB_REPLY" start stub-ollama bun scripts/stub-ollama.ts
wait_for 20 "the stub" 'grep -q listening "$LOG/stub-ollama.log"'

say "a virtual display, a window manager, tauri-driver, and the drive script"
start xvfb Xvfb "$DRIVE_DISPLAY" -screen 0 1440x900x24 -nolisten tcp
export DISPLAY="$DRIVE_DISPLAY"
# On a Wayland desktop the app would open its windows there, not on Xvfb.
unset WAYLAND_DISPLAY XAUTHORITY EGL_PLATFORM
export GDK_BACKEND=x11
# The app takes XDG_SESSION_TYPE=wayland as "no window control" (windows/x11.rs).
export XDG_SESSION_TYPE=x11
wait_for 20 "the display" "[ -e /tmp/.X11-unix/X${DRIVE_DISPLAY#:} ]"
# The app announces window control only on a display whose window manager
# speaks EWMH (_NET_SUPPORTED), so the manager runs before the app starts.
if [ -n "${WINDOW_MANAGER:-}" ]; then
  # shellcheck disable=SC2086
  LD_LIBRARY_PATH="${WINDOW_MANAGER_LIBS:-}" XDG_DATA_DIRS="${WINDOW_MANAGER_DATA:-/usr/share}:/usr/share" \
    start window-manager "$WINDOW_MANAGER" ${WINDOW_MANAGER_ARGS:-}
  sleep 2
fi
unset HEEM_CLIENT_FAKE HEEM_CLIENT_WALK
XDG_DATA_HOME="$APP_HOME" \
  start tauri-driver "$TAURI_DRIVER" --native-driver "$WEBKIT_WEBDRIVER" --port "$DRIVER_PORT"
wait_for 20 "tauri-driver" "! port_free $DRIVER_PORT"

drive_status=0
DRIVER_URL="http://127.0.0.1:$DRIVER_PORT" APP_BINARY="$APP_BINARY" EVIDENCE="$EVIDENCE" XDOTOOL="$XDOTOOL" WMCTRL="$WMCTRL" \
  TOOL_LIBS="${TOOL_LIBS:-}" TARGET_APP="${TARGET_APP:-}" STUB_LOG="$LOG/stub-ollama.log" \
  MAIL_DIR="$OUT/mail" EMAIL="$EMAIL" DEVICE_NAME="$DEVICE_NAME" HTTPS_PORT="$HTTPS_PORT" \
  ADMIN_FILE="$ADMIN_FILE" REPO="$REPO" DB="$DB" \
  bun scripts/device-control-drive.ts 2>&1 | tee "$LOG/drive.log" || drive_status=$?
echo "evidence: $EVIDENCE"
if [ "$drive_status" -ne 0 ] || grep -q '^FAILED' "$LOG/drive.log"; then
  echo "the device-control proof FAILED (drive exit $drive_status)" >&2
  exit 1
fi
echo "the device-control proof passed"
