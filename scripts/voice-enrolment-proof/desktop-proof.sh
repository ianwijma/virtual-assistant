#!/usr/bin/env bash
# The desktop part of the voice enrolment proof, on a real heem-server and the
# real desktop app (debug build, real core, no HEEM_CLIENT_FAKE):
#
#   VARIANT=after  (default)  points (a), (b) and (c) of the package's "Done when"
#       and the pictures of the mounted places, with the app of THIS checkout.
#   VARIANT=before            only the "before" pictures, with APP_BINARY set to
#       an app built from origin/develop.
#
# The sound is real, from a virtual microphone (virtual-mic.sh) that the clips
# are played into (play-clip.sh): the app records through its own audio path.
# Stubbed: the AI (scripts/stub-ollama.ts answers every turn) and the second
# voice device, "the room" (room-device.ts, a protocol client, see its header).
# Evidence goes to $EVIDENCE (default: the run's own folder under
# target/voice-enrolment-proof/desktop-$VARIANT, an older one is moved aside).
#
# Needs, besides what scripts/desktop-screens-proof.sh needs (bun, cargo,
# sqlite3, ffmpeg, Xvfb, TAURI_DRIVER, WEBKIT_WEBDRIVER, the built app):
#   HEEM_VOICE_MODELS      the speech models (cargo run -p heem-xtask -- fetch-models --to <dir>)
#   HEEM_VOICE_RECORDINGS  the recorded clips (VARIANT=after only), see RUNSHEET.md
#   pactl, paplay, parec   PipeWire's or PulseAudio's tools
#
#   bash scripts/voice-enrolment-proof/desktop-proof.sh
set -euo pipefail

REPO="$(cd "$(dirname "$0")/../.." && pwd)"
PROOF="$REPO/scripts/voice-enrolment-proof"
VARIANT="${VARIANT:-after}"
[ "$VARIANT" = after ] || [ "$VARIANT" = before ] || { echo "VARIANT is after or before" >&2; exit 1; }

PROOF_BASE="${PROOF_DIR:-$REPO/target/voice-enrolment-proof}"
OUT="$PROOF_BASE/desktop-$VARIANT"
mkdir -p "$PROOF_BASE"
if [ -e "$OUT" ]; then mv "$OUT" "$OUT.$(date +%Y%m%d-%H%M%S)"; fi # nothing is deleted
mkdir -p "$OUT"
EVIDENCE="${EVIDENCE:-$OUT/evidence}"
EMAIL="admin@example.org"
DEVICE_NAME="proof-desktop"
HTTPS_PORT=8443
MAIL_PORT=2525
STUB_PORT=11434 # Ollama's default address, which the server uses without any setting
DRIVER_PORT=4444
DRIVE_DISPLAY="${DRIVE_DISPLAY:-:77}"
WAKE_PHRASE="${PROOF_WAKE_PHRASE:-nightfall}"

DATA="$OUT/data"
LOG="$OUT/logs"
DB="$DATA/heem.db"
ADMIN_FILE="$OUT/admin.json"
ROOM_FILE="$OUT/room.json"
APP_HOME="$OUT/app-home" # the app's own data dir (XDG), so it starts unpaired
APP_BINARY="${APP_BINARY:-$REPO/apps/client/src-tauri/target/debug/heem-client}"
MODELS="${HEEM_VOICE_MODELS:-$HOME/.cache/heem-voice-models}"
CLIPS="${HEEM_VOICE_RECORDINGS:-}"
PIDS=()
MIC_UP=0

say() { printf '\n== %s\n' "$*"; }
port_free() { ! (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null; }

cleanup() {
  if [ -n "${KEEP_RUNNING:-}" ]; then
    say "KEEP_RUNNING is set: the server and the helpers stay up (the virtual microphone too)"
    return
  fi
  say "stopping what this run started"
  for pid in "${PIDS[@]}"; do kill "$pid" 2>/dev/null || true; done
  sleep 2
  for pid in "${PIDS[@]}"; do kill -9 "$pid" 2>/dev/null || true; done
  if [ "$MIC_UP" = 1 ]; then bash "$PROOF/virtual-mic.sh" down || true; fi
}
trap cleanup EXIT

start() { # name, command...
  local name="$1"
  shift
  "$@" >"$LOG/$name.log" 2>&1 &
  PIDS+=("$!")
}

wait_for() { # seconds, description, shell condition
  local seconds="$1" what="$2" condition="$3"
  for _ in $(seq "$seconds"); do
    if eval "$condition" >/dev/null 2>&1; then return 0; fi
    sleep 1
  done
  echo "timed out waiting for: $what" >&2
  return 1
}

for port in "$STUB_PORT" "$HTTPS_PORT" "$MAIL_PORT" "$DRIVER_PORT"; do
  port_free "$port" || { echo "127.0.0.1:$port is taken: stop what uses it" >&2; exit 1; }
done
[ -x "${TAURI_DRIVER:-}" ] || { echo "set TAURI_DRIVER to the tauri-driver binary (see scripts/desktop-screens-proof.sh)" >&2; exit 1; }
[ -x "${WEBKIT_WEBDRIVER:-}" ] || { echo "set WEBKIT_WEBDRIVER to the WebKitWebDriver binary (see scripts/desktop-screens-proof.sh)" >&2; exit 1; }
[ -x "$APP_BINARY" ] || { echo "build the app first: cd apps/client && bun run tauri build --debug --no-bundle (or set APP_BINARY)" >&2; exit 1; }
[ -d "$MODELS" ] || { echo "no voice models at $MODELS: set HEEM_VOICE_MODELS" >&2; exit 1; }

mkdir -p "$LOG" "$EVIDENCE" "$DATA" "$APP_HOME"
chmod 700 "$DATA"
ln -s "$MODELS" "$DATA/models"
echo "this run's folder: $OUT"
{
  echo "variant: $VARIANT"
  echo "app binary: $APP_BINARY"
  echo "commit: $(git -C "$REPO" rev-parse HEAD)"
  echo "started: $(date -Is)"
} >"$EVIDENCE/run-info.txt"

if [ "$VARIANT" = after ]; then
  [ -n "$CLIPS" ] && [ -d "$CLIPS" ] || { echo "set HEEM_VOICE_RECORDINGS to the folder with the clips (RUNSHEET.md)" >&2; exit 1; }
  say "the clips"
  bash "$PROOF/check-clips.sh" "$CLIPS" | tee "$EVIDENCE/clips-check.txt"
  say "the virtual microphone"
  pactl get-default-source >"$EVIDENCE/default-input-before.txt"
  bash "$PROOF/virtual-mic.sh" up | tee "$EVIDENCE/virtual-mic-up.txt"
  MIC_UP=1
  bash "$PROOF/virtual-mic.sh" level 3 | tee "$EVIDENCE/quiet-level-idle.txt"
fi

say "building the server"
(cd "$REPO" && cargo build -p heem-server)

say "starting the mail sink and the server"
cd "$REPO"
start mail-sink bun scripts/proof-mail-sink.ts "$MAIL_PORT" "$OUT/mail"
RUST_LOG=info start server target/debug/heem-server --data-dir "$DATA" --https-port "$HTTPS_PORT" --http-port 8080
wait_for 60 "the server" 'grep -q "HTTPS on" "$LOG/server.log"'

say "first-run set-up over the connection (assistant wakes on \"$WAKE_PHRASE\")"
PROOF_WAKE_PHRASE="$WAKE_PHRASE" PROOF_ADMIN_FILE="$ADMIN_FILE" bun scripts/proof-setup.ts "$HTTPS_PORT" "$MAIL_PORT" "$OUT/mail" "$EMAIL"
ADMIN_PERSON="$(bun -e 'console.log(JSON.parse(require("fs").readFileSync(process.argv[1],"utf8")).person)' "$ADMIN_FILE")"

say "the stub AI"
printf 'Heem enrolment proof' >"$OUT/notification-title"
STUB_PORT="$STUB_PORT" STUB_TITLE_FILE="$OUT/notification-title" STUB_REPLY='Hello. Nice to hear you.' \
  STUB_TOOL_ARGS="{\"person\":\"$ADMIN_PERSON\",\"title\":\"Heem enrolment proof\",\"body\":\"Sent by the assistant\"}" \
  start stub-ollama bun scripts/stub-ollama.ts
wait_for 20 "the stub" 'grep -q listening "$LOG/stub-ollama.log"'

if [ "$VARIANT" = after ]; then
  say "the room: a household device that hears requests and says who spoke"
  bun "$PROOF/room-device.ts" "$HTTPS_PORT" "$ADMIN_FILE" "$ROOM_FILE" register | tee "$EVIDENCE/room-register.txt"
fi

say "a virtual display and tauri-driver"
start xvfb Xvfb "$DRIVE_DISPLAY" -screen 0 1440x900x24 -nolisten tcp
export DISPLAY="$DRIVE_DISPLAY"
# On a Wayland desktop the app would open its windows there, not on Xvfb.
unset WAYLAND_DISPLAY XAUTHORITY EGL_PLATFORM
export GDK_BACKEND=x11
wait_for 20 "the display" "[ -e /tmp/.X11-unix/X${DRIVE_DISPLAY#:} ]"
# The launcher step needs the focus, which only a window manager gives (as in
# scripts/launcher-proof.sh): WINDOW_MANAGER, WINDOW_MANAGER_ARGS, WINDOW_MANAGER_LIBS.
if [ -n "${WINDOW_MANAGER:-}" ]; then
  # shellcheck disable=SC2086
  LD_LIBRARY_PATH="${WINDOW_MANAGER_LIBS:-}" XDG_DATA_DIRS="${WINDOW_MANAGER_DATA:-/usr/share}:/usr/share" start window-manager "$WINDOW_MANAGER" ${WINDOW_MANAGER_ARGS:-}
  sleep 2
fi
unset HEEM_CLIENT_FAKE HEEM_CLIENT_WALK
# The audio comes from the person's own PipeWire session: its socket is found
# through XDG_RUNTIME_DIR, which the app keeps.
XDG_DATA_HOME="$APP_HOME" start tauri-driver "$TAURI_DRIVER" --native-driver "$WEBKIT_WEBDRIVER" --port "$DRIVER_PORT"
wait_for 20 "tauri-driver" "! port_free $DRIVER_PORT"

say "the drive ($VARIANT)"
drive_status=0
DRIVER_URL="http://127.0.0.1:$DRIVER_PORT" APP_BINARY="$APP_BINARY" EVIDENCE="$EVIDENCE" \
  MAIL_DIR="$OUT/mail" EMAIL="$EMAIL" DEVICE_NAME="$DEVICE_NAME" HTTPS_PORT="$HTTPS_PORT" \
  ADMIN_FILE="$ADMIN_FILE" ROOM_FILE="$ROOM_FILE" REPO="$REPO" DB="$DB" CLIPS="$CLIPS" VARIANT="$VARIANT" \
  bun "$PROOF/desktop-drive.ts" 2>&1 | tee "$LOG/drive.log" || drive_status=$?

say "what the server holds"
{
  sqlite3 -header -column "$DB" "select decision_id, device_id, person_id, from_state, to_state, reason_code from summoning_decisions order by decision_id"
} | tee "$EVIDENCE/db-summoning-decisions.txt"
sed 's/\x1b\[[0-9;]*m//g' "$LOG/server.log" >"$EVIDENCE/server.log"
if [ "$VARIANT" = after ]; then
  say "the quiet between clips, as the app heard it"
  cat "$EVIDENCE/quiet-levels.txt" 2>/dev/null || echo "no quiet-levels.txt (no take was recorded)"
  pactl get-default-source >"$EVIDENCE/default-input-during.txt"
fi

say "summary"
cp "$EVIDENCE/drive-clauses.txt" "$EVIDENCE/summary.txt" 2>/dev/null || true
cat "$EVIDENCE/summary.txt" 2>/dev/null || true
echo "evidence: $EVIDENCE"
if [ "$drive_status" -ne 0 ] || grep -q ': failed' "$EVIDENCE/drive-clauses.txt" 2>/dev/null; then
  echo "the desktop proof FAILED (drive exit $drive_status): see $EVIDENCE/drive-clauses.txt" >&2
  exit 1
fi
echo "the desktop proof passed ($VARIANT)"
