#!/usr/bin/env bash
# Proofs of the settings on a real heem-server and the real desktop app (debug
# build, real core, no HEEM_CLIENT_FAKE), with no person and no display of its
# own: it starts Xvfb (DRIVE_DISPLAY, default :77), the server, the stub AI and
# tauri-driver, and a drive script clicks through every clause.
# Evidence (screenshots, logs) goes to $EVIDENCE.
#
# On a person's computer they stop after the set-up now: the drives wait for the
# main window there, and the launcher opens instead. See issue #930.
#
# Needs: bun, cargo, sqlite3, ffmpeg, Xvfb, the Tauri system libraries, a built
# app (cd apps/client && bun run tauri build --debug --no-bundle; the binary
# embeds the frontend, APP_BINARY overrides its path) and two tools, whose
# paths come from the environment:
#   TAURI_DRIVER     the tauri-driver binary:
#                    cargo binstall --root "$DIR" tauri-driver   ($DIR/bin/tauri-driver)
#   WEBKIT_WEBDRIVER the WebKitWebDriver of the same version as the system
#                    WebKitGTK, without a system install:
#                    apt-get download webkitgtk-webdriver && dpkg -x webkitgtk-webdriver_*.deb "$DIR"
#                    ($DIR/usr/bin/WebKitWebDriver)
# Build the frontend, the figure's wasm (bun run --filter @heem/figure-view
# wasm:build) and the app before any network-less run (unshare -rn).
#
# SCENARIO=reset runs the desktop proof of "Reset and sign out":
# scripts/reset-drive.ts. Without port 11434 free, run it in its own network
# namespace and session bus (see that script for what else it needs):
#   unshare --user --map-current-user --net --keep-caps sh -c \
#     'ip link set lo up && exec dbus-run-session -- env SCENARIO=reset scripts/desktop-screens-proof.sh'
#
# SCENARIO=sounds runs the desktop half of the proof of "Sounds
# and vibration": scripts/sounds-drive.ts sends notifications from a second
# device, switches the sounds with their real switches, starts a call, restarts
# the app and the server, and records what the app plays from a null sink
# (module-null-sink, made and unloaded by this script; the default sink is
# never changed). scripts/sounds-recording.ts judges each recording from its
# samples. Needs pactl and parecord (PipeWire's Pulse server), xdotool, ffmpeg.
#
# SCENARIO=feedback runs the desktop proof of "Report a bug from
# the apps": scripts/feedback-drive.ts files a bug report and a suggestion from
# the settings and opens the admin panel's page Feedback, then files a bug with
# the server stopped, restarts the app and starts the server again. Needs
# Playwright's Chromium.
set -euo pipefail

SCENARIO="${SCENARIO:-}"
case "$SCENARIO" in
  reset | sounds | feedback) ;;
  *) echo "set SCENARIO to reset, sounds or feedback" >&2; exit 2 ;;
esac

REPO="$(cd "$(dirname "$0")/.." && pwd)"
PROOF_BASE="${PROOF_DIR:-$REPO/target/desktop-screens-proof}"
mkdir -p "$PROOF_BASE"
OUT="$(mktemp -d "$PROOF_BASE/run.XXXXXX")" # this run's own folder; nothing is deleted
EVIDENCE="${EVIDENCE:-$OUT/evidence}"
EMAIL="admin@example.org"
DEVICE_NAME="proof-desktop"
HTTPS_PORT=8443
MAIL_PORT=2525
STUB_PORT=11434 # Ollama's default address, which the server uses without any setting
DRIVER_PORT=4444
DRIVE_DISPLAY="${DRIVE_DISPLAY:-:77}"
APP_BINARY="${APP_BINARY:-$REPO/apps/client/src-tauri/target/debug/heem-client}"
# A reply with reply tags (see docs/design/technical/voice/reply-tags.md).
STUB_REPLY='Hello [[smile]] there. [[pause:300]] Glad to help. [[smile]]'

DATA="$OUT/data"
APP_HOME="$OUT/app-home" # the app's own data dir (XDG), so it starts unpaired
LOG="$OUT/logs"
DB="$DATA/heem.db"
ADMIN_FILE="$OUT/admin.json"
PIDS=()

port_free() { ! (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null; }
say() { printf '\n== %s\n' "$*"; }

SOUND_SINK=heem_proof
SINK_MODULE=""
cleanup() {
  # The null sink goes in every case, also after a failure.
  if [ -n "$SINK_MODULE" ]; then
    pactl unload-module "$SINK_MODULE" 2>/dev/null || true
    SINK_MODULE=""
  fi
  if [ -n "${KEEP_RUNNING:-}" ]; then
    say "KEEP_RUNNING is set: the server and the helpers stay up"
    return
  fi
  say "stopping the app, the server and the helpers this run started"
  # The drive may have started the server again: its pid is in this file.
  [ -f "$OUT/server.pid" ] && PIDS+=("$(cat "$OUT/server.pid")")
  for pid in "${PIDS[@]}"; do kill "$pid" 2>/dev/null || true; done
  sleep 2
  for pid in "${PIDS[@]}"; do kill -9 "$pid" 2>/dev/null || true; done
}
trap cleanup EXIT

start() { # name, command...
  local name="$1"
  shift
  "$@" >"$LOG/$name.log" 2>&1 &
  PIDS+=("$!")
}

wait_for() { # seconds, description, shell condition (evaluated every second)
  local seconds="$1" what="$2" condition="$3"
  for _ in $(seq "$seconds"); do
    if eval "$condition" >/dev/null 2>&1; then return 0; fi
    sleep 1
  done
  echo "timed out waiting for: $what" >&2
  return 1
}

for port in "$STUB_PORT" "$HTTPS_PORT" "$MAIL_PORT" "$DRIVER_PORT"; do
  if ! port_free "$port"; then
    echo "127.0.0.1:$port is taken. Stop what uses it (the server needs Ollama's default" >&2
    echo "address for the stub), or run this script in a network namespace of its own" >&2
    echo "(for example: unshare -rn)." >&2
    exit 1
  fi
done
[ -x "${TAURI_DRIVER:-}" ] || { echo "set TAURI_DRIVER to the tauri-driver binary (see the header)" >&2; exit 1; }
[ -x "${WEBKIT_WEBDRIVER:-}" ] || { echo "set WEBKIT_WEBDRIVER to the WebKitWebDriver binary (see the header)" >&2; exit 1; }
[ -x "$APP_BINARY" ] || { echo "build the app first: cd apps/client && bun run tauri build --debug --no-bundle" >&2; exit 1; }

mkdir -p "$LOG" "$EVIDENCE" "$DATA" "$APP_HOME"
echo "this run's folder: $OUT"
chmod 700 "$DATA"
# The voice models (the server's speech engines), when they are on this machine:
# a call needs them on the server's side. HEEM_VOICE_MODELS names the folder.
MODELS="${HEEM_VOICE_MODELS:-$HOME/.cache/heem-voice-models}"
[ -d "$MODELS" ] && ln -s "$MODELS" "$DATA/models"
cd "$REPO"

say "building the server"
cargo build -p heem-server

say "starting the mail sink, the stub Ollama and the server"
start mail-sink bun scripts/proof-mail-sink.ts "$MAIL_PORT" "$OUT/mail"
# The feedback proof also opens the admin panel.
ADMIN_PANEL=()
if [ "$SCENARIO" = feedback ]; then
  say "building the admin panel"
  just admin-panel
  ADMIN_PANEL=(--admin-dir "$REPO/apps/web-admin/dist")
fi
RUST_LOG=info start server target/debug/heem-server --data-dir "$DATA" --https-port "$HTTPS_PORT" --http-port 8080 "${ADMIN_PANEL[@]}"
SERVER_PID="${PIDS[-1]}"
wait_for 60 "the server" 'grep -q "HTTPS on" "$LOG/server.log"'

say "first-run set-up over the connection (mail, admin, assistant, speech)"
PROOF_FIGURE=axolotl PROOF_ADMIN_FILE="$ADMIN_FILE" bun scripts/proof-setup.ts "$HTTPS_PORT" "$MAIL_PORT" "$OUT/mail" "$EMAIL"
ADMIN_PERSON="$(bun -e 'console.log(JSON.parse(require("fs").readFileSync(process.argv[1],"utf8")).person)' "$ADMIN_FILE")"
echo "admin person: $ADMIN_PERSON"

# The stub starts after set-up: the first typed turn makes the AI call
# notifications.send (to the admin's person, which the desktop belongs to);
# every other turn gets STUB_REPLY, with its reply tags.
say "starting the stub AI"
TITLE_FILE="$OUT/notification-title"
printf 'Heem desktop proof' >"$TITLE_FILE"
STUB_PORT="$STUB_PORT" STUB_TITLE_FILE="$TITLE_FILE" STUB_REPLY="$STUB_REPLY" \
  STUB_TOOL_ARGS="{\"person\":\"$ADMIN_PERSON\",\"title\":\"Heem desktop proof\",\"body\":\"Sent by the assistant\"}" \
  start stub-ollama bun scripts/stub-ollama.ts
wait_for 20 "the stub" 'grep -q listening "$LOG/stub-ollama.log"'

say "a virtual display, tauri-driver, and the drive script walk every clause"
start xvfb Xvfb "$DRIVE_DISPLAY" -screen 0 1440x900x24 -nolisten tcp
export DISPLAY="$DRIVE_DISPLAY"
wait_for 20 "the display" "[ -e /tmp/.X11-unix/X${DRIVE_DISPLAY#:} ]"
# tauri-driver starts the app with its own environment: no HEEM_CLIENT_FAKE,
# and the app's data dir under XDG_DATA_HOME, so it starts unpaired.
unset HEEM_CLIENT_FAKE HEEM_CLIENT_WALK
SOUND_ENV=()
if [ "$SCENARIO" = sounds ]; then
  # A null sink of its own: only the app is pointed at it (PULSE_SINK for the
  # pulse plugin, PIPEWIRE_NODE for the pipewire one). The default sink is
  # never changed. The module is unloaded by `cleanup`, also after a failure.
  command -v pactl >/dev/null || { echo "SCENARIO=sounds needs pactl and parecord" >&2; exit 1; }
  SINK_MODULE="$(pactl load-module module-null-sink "sink_name=$SOUND_SINK" "sink_properties=device.description=$SOUND_SINK")"
  echo "null sink $SOUND_SINK is module $SINK_MODULE; the default sink stays: $(pactl get-default-sink)"
  SOUND_ENV=("PULSE_SINK=$SOUND_SINK" "PIPEWIRE_NODE=$SOUND_SINK")
fi
start tauri-driver env "XDG_DATA_HOME=$APP_HOME" "${SOUND_ENV[@]}" \
  "$TAURI_DRIVER" --native-driver "$WEBKIT_WEBDRIVER" --port "$DRIVER_PORT"
wait_for 20 "tauri-driver" "! port_free $DRIVER_PORT"

# Every drive cuts the server off and starts it again on the same data: it
# writes the new process id to server.pid.
echo "$SERVER_PID" >"$OUT/server.pid"
drive_status=0
DRIVER_URL="http://127.0.0.1:$DRIVER_PORT" APP_BINARY="$APP_BINARY" EVIDENCE="$EVIDENCE" \
  MAIL_DIR="$OUT/mail" EMAIL="$EMAIL" DEVICE_NAME="$DEVICE_NAME" HTTPS_PORT="$HTTPS_PORT" \
  ADMIN_FILE="$ADMIN_FILE" REPO="$REPO" DB="$DB" DATA="$DATA" LOG="$LOG" \
  SERVER_PID_FILE="$OUT/server.pid" APP_HOME="$APP_HOME" \
  TITLE_FILE="$TITLE_FILE" STUB_PORT="$STUB_PORT" SINK="$SOUND_SINK" \
  bun "scripts/$SCENARIO-drive.ts" 2>&1 | tee "$LOG/drive.log" || drive_status=$?

say "summary"
cat "$EVIDENCE/drive-clauses.txt" 2>/dev/null | tee "$EVIDENCE/summary.txt"
[ "$SCENARIO" = sounds ] && echo "default sink after the run: $(pactl get-default-sink)"
echo "evidence: $EVIDENCE"
if [ "$drive_status" -ne 0 ] || grep -qE ': failed|^stopped' "$EVIDENCE/summary.txt"; then
  echo "the proof FAILED (drive exit $drive_status)" >&2
  exit 1
fi
