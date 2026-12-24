#!/usr/bin/env bash
# The desktop app's and the admin panel's part of the proof of "Quiet states in
# the apps" and "Accents of the household and a device", on a real heem-server
# with an empty database, two real desktop apps (debug build, real core, no
# HEEM_CLIENT_FAKE) under Xvfb and the built admin panel in Chromium, with no
# person. scripts/quiet-accents-desktop-drive.ts says which clauses it walks.
# The phone's and the tablet's part is scripts/quiet-accents-proof.sh.
#
# Evidence (a picture per step, logs) goes to $EVIDENCE, default
# target/quiet-accents-desktop-proof/<run>/. Everything else this run made is
# removed when it ends, also when it fails.
#
# Needs: bun, Xvfb, dbus-run-session, setsid, Playwright's Chromium, and what is
# built beforehand:
#   just install && just admin-panel && cargo build -p heem-server
#   cd apps/client && bun run tauri build --debug --no-bundle
# TAURI_DRIVER and WEBKIT_WEBDRIVER: see scripts/composed-cards-proof.sh.
# BUILD: the checkout whose builds are run, default this one. BEFORE=1 with a
# BUILD from before the two packages takes the "before" pictures only.
# The server listens on every interface and announces itself during a run.
# Ports, when taken: HTTPS_PORT, HTTP_PORT, MAIL_PORT, DRIVER_PORT (it and the
# three after it).
set -euo pipefail

REPO="$(cd "$(dirname "$0")/.." && pwd)"
BUILD="${BUILD:-$REPO}"
APP_BINARY="${APP_BINARY:-$BUILD/apps/client/src-tauri/target/debug/heem-client}"
SERVER_BINARY="${SERVER_BINARY:-$BUILD/target/debug/heem-server}"
ADMIN_DIR="$BUILD/apps/web-admin/dist"
HTTPS_PORT="${HTTPS_PORT:-8443}"
HTTP_PORT="${HTTP_PORT:-8080}"
MAIL_PORT="${MAIL_PORT:-2525}"
DRIVER_PORT="${DRIVER_PORT:-4444}"
EMAIL="admin@example.org"

say() { printf '\n== %s\n' "$*"; }
port_free() { ! (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null; }

[ -x "${TAURI_DRIVER:-}" ] || { echo "set TAURI_DRIVER (see the header)" >&2; exit 1; }
[ -x "${WEBKIT_WEBDRIVER:-}" ] || { echo "set WEBKIT_WEBDRIVER (see the header)" >&2; exit 1; }
for built in "$APP_BINARY" "$SERVER_BINARY" "$ADMIN_DIR/index.html"; do
  [ -e "$built" ] || { echo "not built: $built (see the header)" >&2; exit 1; }
done
for tool in bun Xvfb dbus-run-session setsid; do
  command -v "$tool" >/dev/null || { echo "missing: $tool" >&2; exit 1; }
done
for port in "$HTTPS_PORT" "$HTTP_PORT" "$MAIL_PORT" "$DRIVER_PORT" $((DRIVER_PORT + 1)) $((DRIVER_PORT + 2)) $((DRIVER_PORT + 3)); do
  port_free "$port" || { echo "127.0.0.1:$port is taken (see the header for the port settings)" >&2; exit 1; }
done

RUN="$(mktemp -d /tmp/heem-quiet-accents.XXXXXX)"
EVIDENCE="${EVIDENCE:-$REPO/target/quiet-accents-desktop-proof/${RUN##*.}}"
LOG="$RUN/logs"
DATA="$RUN/data"
PIDS=()

# Every process this run started, also those that left their group: they all
# inherit this variable.
run_processes() {
  local environment pid
  for environment in /proc/[0-9]*/environ; do
    pid="${environment#/proc/}"
    pid="${pid%/environ}"
    [ "$pid" != "$$" ] && grep -qzxF "HEEM_PROOF_RUN=$RUN" "$environment" 2>/dev/null && echo "$pid"
  done
  return 0
}

cleanup() {
  local status=$?
  set +e
  say "stopping and removing what this run started"
  for pid in "${PIDS[@]}"; do kill -- "-$pid" 2>/dev/null; done
  sleep 2
  for pid in $(run_processes); do kill -9 "$pid" 2>/dev/null; done
  cp "$LOG"/*.log "$EVIDENCE/" 2>/dev/null
  for app in one two; do
    # A document portal of the private bus may have mounted here.
    command -v fusermount >/dev/null && fusermount -uz "$RUN/$app/runtime/doc" 2>/dev/null
  done
  rm -rf "$RUN"
  echo "evidence: $EVIDENCE"
  exit "$status"
}
trap cleanup EXIT
trap 'exit 130' INT TERM

start() { # name, command...
  local name="$1"
  shift
  HEEM_PROOF_RUN="$RUN" setsid "$@" >"$LOG/$name.log" 2>&1 &
  PIDS+=("$!")
}

wait_for() { # seconds, description, command...
  local seconds="$1" what="$2"
  shift 2
  for _ in $(seq "$seconds"); do
    if "$@" >/dev/null 2>&1; then return 0; fi
    sleep 1
  done
  echo "timed out waiting for: $what" >&2
  return 1
}

# A tauri-driver whose app has folders and a session bus of its own, so the
# person's own desktop sees nothing of it.
start_driver() { # name, port
  local folder="$RUN/$1"
  mkdir -p "$folder"/{runtime,data,config,cache}
  chmod 700 "$folder/runtime"
  start "tauri-driver-$1" env -u HEEM_CLIENT_FAKE -u HEEM_CLIENT_WALK -u WAYLAND_DISPLAY \
    DISPLAY=":$(cat "$RUN/display")" GDK_BACKEND=x11 TMPDIR="$RUN/tmp" \
    XDG_RUNTIME_DIR="$folder/runtime" XDG_DATA_HOME="$folder/data" \
    XDG_CONFIG_HOME="$folder/config" XDG_CACHE_HOME="$folder/cache" \
    dbus-run-session -- "$TAURI_DRIVER" --native-driver "$WEBKIT_WEBDRIVER" \
    --port "$2" --native-port "$(($2 + 1))"
  wait_for 20 "tauri-driver $1" bash -c "exec 3<>/dev/tcp/127.0.0.1/$2"
}

mkdir -p "$LOG" "$EVIDENCE" "$DATA" "$RUN/tmp"
chmod 700 "$DATA"
# The voice models, when they are on this machine, so none are fetched.
MODELS="${HEEM_VOICE_MODELS:-$HOME/.cache/heem-voice-models}"
[ -d "$MODELS" ] && ln -s "$MODELS" "$DATA/models"
cd "$REPO"

say "starting the mail sink and the server"
start mail-sink bun scripts/proof-mail-sink.ts "$MAIL_PORT" "$RUN/mail"
SERVER=(--data-dir "$DATA" --admin-dir "$ADMIN_DIR" --https-port "$HTTPS_PORT" --http-port "$HTTP_PORT")
start server env TMPDIR="$RUN/tmp" RUST_LOG=info "$SERVER_BINARY" "${SERVER[@]}"
SERVER_PID="${PIDS[-1]}" # the drive stops it and starts its own
wait_for 60 "the server" grep -q "HTTPS on" "$LOG/server.log"

say "first-run set-up over the connection (mail, admin, assistant, speech)"
bun scripts/proof-setup.ts "$HTTPS_PORT" "$MAIL_PORT" "$RUN/mail" "$EMAIL"

say "a virtual display, two tauri-drivers and the drive"
start xvfb bash -c 'exec Xvfb -displayfd 3 -screen 0 1440x900x24 -nolisten tcp 3>"$1"' _ "$RUN/display"
wait_for 20 "the display" test -s "$RUN/display"
start_driver one "$DRIVER_PORT"
start_driver two "$((DRIVER_PORT + 2))"

status=0
HEEM_PROOF_RUN="$RUN" REPO="$REPO" EVIDENCE="$EVIDENCE" APP_BINARY="$APP_BINARY" \
  DRIVER_URL="http://127.0.0.1:$DRIVER_PORT" DRIVER_URL_TWO="http://127.0.0.1:$((DRIVER_PORT + 2))" \
  MAIL_DIR="$RUN/mail" EMAIL="$EMAIL" HTTPS_PORT="$HTTPS_PORT" \
  SERVER_PID="$SERVER_PID" SERVER_BINARY="$SERVER_BINARY" SERVER_DATA="$DATA" \
  SERVER_ARGUMENTS="$(bun -e 'console.log(JSON.stringify(process.argv.slice(1)))' -- "${SERVER[@]}")" \
  SERVER_LOG="$LOG/server.log" SERVER_TMPDIR="$RUN/tmp" \
  bun scripts/quiet-accents-desktop-drive.ts 2>&1 | tee "$LOG/drive.log" || status=$?
exit "$status"
