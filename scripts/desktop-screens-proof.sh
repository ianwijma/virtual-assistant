#!/usr/bin/env bash
# The desktop screens proof, on a real heem-server and the real desktop app
# (debug build, real core, no HEEM_CLIENT_FAKE):
#   automated: the server, the stub AI, first-run set-up, the app's start, the
#     second device (a timer push, the setting follow), the photo upload, the
#     screenshots of each step, and the checks of the server's database and log.
#   by hand (without DRIVE=1): the clicks in the app. The script says what to
#     do, waits for Enter, then takes the screenshot and checks the server's
#     side. The microphone stays off.
# Evidence (screenshots, logs, database rows) goes to $EVIDENCE.
#
# Needs: bun, cargo, sqlite3, ffmpeg (screenshots and the recording), curl, the
# Tauri system libraries, and a display. XVFB=1 runs the whole proof under a
# virtual display (xvfb-run): then nothing can be clicked, so only the
# automated steps are checked. NONINTERACTIVE=1 does not wait for Enter.
#
# DRIVE=1 needs no person and no display: it starts Xvfb (DRIVE_DISPLAY,
# default :77) and tauri-driver, and scripts/desktop-screens-drive.ts clicks
# through every clause, with a screenshot per step and a film of the call.
# It also needs Xvfb, a built app (cd apps/client && bun run tauri build
# --debug --no-bundle; the binary embeds the frontend, APP_BINARY overrides
# its path) and two tools, whose paths come from the environment:
#   TAURI_DRIVER     the tauri-driver binary:
#                    cargo binstall --root "$DIR" tauri-driver   ($DIR/bin/tauri-driver)
#   WEBKIT_WEBDRIVER the WebKitWebDriver of the same version as the system
#                    WebKitGTK, without a system install:
#                    apt-get download webkitgtk-webdriver && dpkg -x webkitgtk-webdriver_*.deb "$DIR"
#                    ($DIR/usr/bin/WebKitWebDriver)
# Build the frontend, the figure's wasm (bun run --filter @heem/figure-view
# wasm:build) and the app before any network-less run (unshare -rn).
#
# SCENARIO=lists-timers (with DRIVE=1) runs the proof of "Shared screens: lists
# and timers" instead: scripts/lists-timers-drive.ts makes a list and a timer on
# a second device, makes a list, an alarm and a timer from the sheets, snoozes
# the alarm (a real ten minute wait; FAST=1 skips it), cuts the server off and
# starts it again on the same data, seeds the newer `timers` layout, pins a
# list and makes one private. The drive writes its clauses to
# $EVIDENCE/drive-clauses.txt. BEFORE_SHOTS=1 with APP_BINARY set to a build of
# origin/develop only takes the two "before" pictures (the Placeholder).
#
# SCENARIO=reset (with DRIVE=1) runs the desktop proof of "Reset and sign out":
# scripts/reset-drive.ts. Without port 11434 free, run it in its own network
# namespace and session bus (see that script for what else it needs):
#   unshare --user --map-current-user --net --keep-caps sh -c \
#     'ip link set lo up && exec dbus-run-session -- env SCENARIO=reset DRIVE=1 scripts/desktop-screens-proof.sh'
#
# SCENARIO=sounds (with DRIVE=1) runs the desktop half of the proof of "Sounds
# and vibration": scripts/sounds-drive.ts sends notifications from a second
# device, switches the sounds with their real switches, starts a call, restarts
# the app and the server, and records what the app plays from a null sink
# (module-null-sink, made and unloaded by this script; the default sink is
# never changed). scripts/sounds-recording.ts judges each recording from its
# samples. Needs pactl and parecord (PipeWire's Pulse server), xdotool, ffmpeg.
#
# SCENARIO=feedback (with DRIVE=1) runs the desktop proof of "Report a bug from
# the apps": scripts/feedback-drive.ts files a bug report and a suggestion from
# the settings and opens the admin panel's page Feedback, then files a bug with
# the server stopped, restarts the app and starts the server again. Needs
# Playwright's Chromium.
set -euo pipefail

REPO="$(cd "$(dirname "$0")/.." && pwd)"

if [ "${XVFB:-}" = 1 ] && [ -z "${PROOF_UNDER_XVFB:-}" ]; then
  PROOF_UNDER_XVFB=1 NONINTERACTIVE=1 exec xvfb-run -a -s "-screen 0 1440x900x24" "$0" "$@"
fi

PROOF_BASE="${PROOF_DIR:-$REPO/target/desktop-screens-proof}"
mkdir -p "$PROOF_BASE"
OUT="$(mktemp -d "$PROOF_BASE/run.XXXXXX")" # this run's own folder; nothing is deleted
EVIDENCE="${EVIDENCE:-$OUT/evidence}"
EMAIL="admin@example.org"
DEVICE_NAME="proof-desktop"
HTTPS_PORT=8443
MAIL_PORT=2525
STUB_PORT=11434 # Ollama's default address, which the server uses without any setting
# A reply with reply tags (see docs/design/technical/voice/reply-tags.md):
# the figure moves when the call's turn (typed in the folded chat) is answered.
STUB_REPLY='Hello [[smile]] there. [[pause:300]] Glad to help. [[smile]]'

DATA="$OUT/data"
APP_HOME="$OUT/app-home" # the app's own data dir (XDG), so it starts unpaired
LOG="$OUT/logs"
DB="$DATA/heem.db"
ADMIN_FILE="$OUT/admin.json"
PIDS=()
RESULTS=()

port_free() { ! (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null; }
say() { printf '\n== %s\n' "$*"; }
db() { sqlite3 "$DB" "$@"; }
# The proof's own notification (its title) is acknowledged (so settled), snoozed, or settled by an answer.
notification_acted() {
  [ "$(db "select count(*) from notifications n where n.title='Heem desktop proof' and (n.section='settled' or exists (select 1 from notification_snoozes s where s.notification_id=n.notification_id) or exists (select 1 from notification_answers a where a.notification_id=n.notification_id))")" -ge 1 ]
}
shot() { ffmpeg -loglevel error -y -f x11grab -i "${DISPLAY:?no display}" -frames:v 1 "$EVIDENCE/$1.png"; }
# Note a clause: ok or failed. A failed clause does not stop the proof. In a
# DRIVE=1 run every clause is checked, so any result but ok fails the run.
PROOF_FAILED=0
clause() {
  RESULTS+=("$1: $2")
  echo "[clause] $1: $2"
  if [ -n "${DRIVE:-}" ] && [ "$2" != ok ]; then PROOF_FAILED=1; fi
}
# Wait for the person to do a step in the app (skipped when NONINTERACTIVE).
manual() {
  echo
  echo ">>> DO NOW IN THE APP: $*"
  if [ -z "${NONINTERACTIVE:-}" ]; then read -r -p ">>> Press Enter when done " _; fi
}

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
  # The lists and timers drive may have started the server again: its pid is in this file.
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

for port in "$STUB_PORT" "$HTTPS_PORT" "$MAIL_PORT"; do
  if ! port_free "$port"; then
    echo "127.0.0.1:$port is taken. Stop what uses it (the server needs Ollama's default" >&2
    echo "address for the stub), or run this script in a network namespace of its own" >&2
    echo "(for example: unshare -rn)." >&2
    exit 1
  fi
done
APP_BINARY="${APP_BINARY:-$REPO/apps/client/src-tauri/target/debug/heem-client}"
DRIVER_PORT=4444
if [ -n "${DRIVE:-}" ]; then
  [ -x "${TAURI_DRIVER:-}" ] || { echo "DRIVE=1: set TAURI_DRIVER to the tauri-driver binary (see the header)" >&2; exit 1; }
  [ -x "${WEBKIT_WEBDRIVER:-}" ] || { echo "DRIVE=1: set WEBKIT_WEBDRIVER to the WebKitWebDriver binary (see the header)" >&2; exit 1; }
  [ -x "$APP_BINARY" ] || { echo "DRIVE=1: build the app first: cd apps/client && bun run tauri build --debug --no-bundle" >&2; exit 1; }
  port_free "$DRIVER_PORT" || { echo "127.0.0.1:$DRIVER_PORT is taken (tauri-driver)" >&2; exit 1; }
  DRIVE_DISPLAY="${DRIVE_DISPLAY:-:77}"
else
  [ -n "${DISPLAY:-}" ] || { echo "no DISPLAY: set one, or run with XVFB=1" >&2; exit 1; }
fi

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
if [ "${SCENARIO:-}" = feedback ]; then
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
ADMIN_CREDENTIAL="$(bun -e 'console.log(JSON.parse(require("fs").readFileSync(process.argv[1],"utf8")).credential)' "$ADMIN_FILE")"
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

if [ -n "${DRIVE:-}" ]; then
  say "DRIVE=1: a virtual display, tauri-driver, and the drive script walk every clause"
  start xvfb Xvfb "$DRIVE_DISPLAY" -screen 0 1440x900x24 -nolisten tcp
  export DISPLAY="$DRIVE_DISPLAY"
  wait_for 20 "the display" "[ -e /tmp/.X11-unix/X${DRIVE_DISPLAY#:} ]"
  # tauri-driver starts the app with its own environment: no HEEM_CLIENT_FAKE,
  # and the app's data dir under XDG_DATA_HOME, so it starts unpaired.
  unset HEEM_CLIENT_FAKE HEEM_CLIENT_WALK
  if [ "${SCENARIO:-}" = sounds ]; then
    # A null sink of its own: only the app is pointed at it (PULSE_SINK for the
    # pulse plugin, PIPEWIRE_NODE for the pipewire one). The default sink is
    # never changed. The module is unloaded by `cleanup`, also after a failure.
    command -v pactl >/dev/null || { echo "SCENARIO=sounds needs pactl and parecord" >&2; exit 1; }
    SINK_MODULE="$(pactl load-module module-null-sink "sink_name=$SOUND_SINK" "sink_properties=device.description=$SOUND_SINK")"
    echo "null sink $SOUND_SINK is module $SINK_MODULE; the default sink stays: $(pactl get-default-sink)"
    XDG_DATA_HOME="$APP_HOME" PULSE_SINK="$SOUND_SINK" PIPEWIRE_NODE="$SOUND_SINK" \
      start tauri-driver "$TAURI_DRIVER" --native-driver "$WEBKIT_WEBDRIVER" --port "$DRIVER_PORT"
  else
    XDG_DATA_HOME="$APP_HOME" \
      start tauri-driver "$TAURI_DRIVER" --native-driver "$WEBKIT_WEBDRIVER" --port "$DRIVER_PORT"
  fi
  wait_for 20 "tauri-driver" "! port_free $DRIVER_PORT"
  drive_status=0
  if [ "${SCENARIO:-}" = reset ]; then
    # The reset and sign out proof; the server's process id goes to server.pid.
    echo "$SERVER_PID" >"$OUT/server.pid"
    DRIVER_URL="http://127.0.0.1:$DRIVER_PORT" APP_BINARY="$APP_BINARY" EVIDENCE="$EVIDENCE" \
      MAIL_DIR="$OUT/mail" EMAIL="$EMAIL" HTTPS_PORT="$HTTPS_PORT" ADMIN_FILE="$ADMIN_FILE" \
      REPO="$REPO" DB="$DB" DATA="$DATA" LOG="$LOG" SERVER_PID_FILE="$OUT/server.pid" APP_HOME="$APP_HOME" \
      bun scripts/reset-drive.ts 2>&1 | tee "$LOG/drive.log" || drive_status=$?
    cp "$EVIDENCE/drive-clauses.txt" "$EVIDENCE/summary.txt"
    echo "evidence: $EVIDENCE"
    exit "$drive_status"
  fi
  if [ "${SCENARIO:-}" = sounds ]; then
    # The sounds proof: the drive switches the sounds with their real switches,
    # restarts the app and the server, and records the null sink (the server's
    # new process id goes to server.pid). Judged from the recordings.
    echo "$SERVER_PID" >"$OUT/server.pid"
    DRIVER_URL="http://127.0.0.1:$DRIVER_PORT" APP_BINARY="$APP_BINARY" EVIDENCE="$EVIDENCE" \
      MAIL_DIR="$OUT/mail" EMAIL="$EMAIL" DEVICE_NAME="$DEVICE_NAME" HTTPS_PORT="$HTTPS_PORT" \
      ADMIN_FILE="$ADMIN_FILE" REPO="$REPO" DB="$DB" DATA="$DATA" LOG="$LOG" \
      SERVER_PID_FILE="$OUT/server.pid" TITLE_FILE="$TITLE_FILE" STUB_PORT="$STUB_PORT" SINK="$SOUND_SINK" \
      bun scripts/sounds-drive.ts 2>&1 | tee "$LOG/drive.log" || drive_status=$?
    say "summary"
    cat "$EVIDENCE/drive-clauses.txt" 2>/dev/null | tee "$EVIDENCE/summary.txt"
    echo "default sink after the run: $(pactl get-default-sink)"
    echo "evidence: $EVIDENCE"
    if [ "$drive_status" -ne 0 ] || grep -qE ': failed|^stopped' "$EVIDENCE/summary.txt"; then
      echo "the proof FAILED (drive exit $drive_status)" >&2
      exit 1
    fi
    exit 0
  fi
  if [ "${SCENARIO:-}" = feedback ]; then
    # The feedback proof: a bug report and a suggestion from the settings, then
    # one that waits while the drive cuts the server off (it writes the new
    # process id to server.pid).
    echo "$SERVER_PID" >"$OUT/server.pid"
    DRIVER_URL="http://127.0.0.1:$DRIVER_PORT" APP_BINARY="$APP_BINARY" EVIDENCE="$EVIDENCE" \
      MAIL_DIR="$OUT/mail" EMAIL="$EMAIL" DEVICE_NAME="$DEVICE_NAME" HTTPS_PORT="$HTTPS_PORT" DB="$DB" \
      REPO="$REPO" DATA="$DATA" LOG="$LOG" SERVER_PID_FILE="$OUT/server.pid" \
      bun scripts/feedback-drive.ts 2>&1 | tee "$LOG/drive.log" || drive_status=$?
    say "summary"
    cat "$EVIDENCE/drive-clauses.txt" 2>/dev/null | tee "$EVIDENCE/summary.txt"
    echo "evidence: $EVIDENCE"
    if [ "$drive_status" -ne 0 ] || grep -qE ': failed|^stopped' "$EVIDENCE/summary.txt"; then
      echo "the proof FAILED (drive exit $drive_status)" >&2
      exit 1
    fi
    exit 0
  fi
  if [ "${SCENARIO:-}" = lists-timers ]; then
    # The lists and timers proof: the drive cuts the server off and starts it
    # again on the same data (it writes the new process id to server.pid).
    echo "$SERVER_PID" >"$OUT/server.pid"
    DRIVER_URL="http://127.0.0.1:$DRIVER_PORT" APP_BINARY="$APP_BINARY" EVIDENCE="$EVIDENCE" \
      MAIL_DIR="$OUT/mail" EMAIL="$EMAIL" DEVICE_NAME="$DEVICE_NAME" HTTPS_PORT="$HTTPS_PORT" \
      ADMIN_FILE="$ADMIN_FILE" ADMIN_PERSON="$ADMIN_PERSON" ADMIN_CREDENTIAL="$ADMIN_CREDENTIAL" REPO="$REPO" DB="$DB" \
      DATA="$DATA" LOG="$LOG" SERVER_PID_FILE="$OUT/server.pid" APP_HOME="$APP_HOME" \
      bun scripts/lists-timers-drive.ts 2>&1 | tee "$LOG/drive.log" || drive_status=$?
    say "summary"
    cat "$EVIDENCE/drive-clauses.txt" 2>/dev/null | tee "$EVIDENCE/summary.txt"
    echo "evidence: $EVIDENCE"
    if [ "$drive_status" -ne 0 ] || grep -qE ': failed|^stopped' "$EVIDENCE/summary.txt"; then
      echo "the proof FAILED (drive exit $drive_status)" >&2
      exit 1
    fi
    exit 0
  fi
  DRIVER_URL="http://127.0.0.1:$DRIVER_PORT" APP_BINARY="$APP_BINARY" EVIDENCE="$EVIDENCE" \
    MAIL_DIR="$OUT/mail" EMAIL="$EMAIL" DEVICE_NAME="$DEVICE_NAME" HTTPS_PORT="$HTTPS_PORT" \
    ADMIN_FILE="$ADMIN_FILE" ADMIN_PERSON="$ADMIN_PERSON" ADMIN_CREDENTIAL="$ADMIN_CREDENTIAL" REPO="$REPO" DB="$DB" \
    bun scripts/desktop-screens-drive.ts 2>&1 | tee "$LOG/drive.log" || drive_status=$?
  say "server-side checks"
  clause "the desktop is a device of the server" "$([ "$(db "select count(*) from devices where device_name='$DEVICE_NAME'")" = 1 ] && echo ok || echo failed)"
  db -header -column "select * from notifications" | tee "$EVIDENCE/db-notifications.txt"
  {
    db -header -column "select * from notification_answers"
    db -header -column "select * from notification_snoozes"
  } | tee "$EVIDENCE/db-notification-acted.txt"
  DESKTOP_ID="$(db "select device_id from devices where device_name='$DEVICE_NAME'")"
  clause "the target notification is snoozed or settled, in the database" "$(notification_acted && echo ok || echo failed)"
  db -header -column "select person_id, media_type, byte_size from person_photos" | tee -a "$EVIDENCE/photo-upload.txt"
  clause "the server holds the person's photo" "$([ "$(db "select count(*) from person_photos where person_id='$ADMIN_PERSON'")" -ge 1 ] && echo ok || echo failed)"
  # The server's summoner notes the call in its decision log (a table).
  db -header -column "select decision_id, decided_at, from_state, to_state, reason_code from summoning_decisions where device_id='$DESKTOP_ID' order by decision_id" | tee "$EVIDENCE/server-call-decisions.txt"
  # The server logs no mute: the drive checks the server's ordered voice.state
  # mute updates as the page received them. The server's side of the call is
  # its two states, in order.
  CALL_ORDER="$(db "select group_concat(reason_code, ',') from (select reason_code from summoning_decisions where device_id='$DESKTOP_ID' and reason_code in ('call_started','call_ended') order by decision_id)")"
  clause "the server saw the call start and then end, in order (summoning decisions)" "$([ "$CALL_ORDER" = "call_started,call_ended" ] && echo ok || echo "got: $CALL_ORDER")"
  clause "Density changed for the desktop on the second device" "$(grep 'setting.changed {' "$EVIDENCE/second-device-setting.txt" 2>/dev/null | grep '"density"' | grep -q "$DESKTOP_ID" && echo ok || echo failed)"
  clause "the app runs without a fake core" "$(grep -qi 'fake' "$LOG/tauri-driver.log" 2>/dev/null && echo failed || echo ok)"
  say "summary"
  { cat "$EVIDENCE/drive-clauses.txt" 2>/dev/null; printf '%s\n' "${RESULTS[@]}"; } | tee "$EVIDENCE/summary.txt"
  echo "evidence: $EVIDENCE"
  if [ "$drive_status" -ne 0 ] || [ "$PROOF_FAILED" -ne 0 ]; then
    echo "the proof FAILED: the drive exited $drive_status, server checks failed: $PROOF_FAILED" >&2
    exit 1
  fi
  exit 0
fi

say "starting the desktop app (debug build, real core, microphone off)"
(
  cd apps/client
  # The app's data dir is under XDG_DATA_HOME, so it starts unpaired and
  # leaves the owner's own app data alone. No HEEM_CLIENT_FAKE, no WALK.
  env -u HEEM_CLIENT_FAKE -u HEEM_CLIENT_WALK XDG_DATA_HOME="$APP_HOME" \
    bun run tauri dev --no-watch >"$LOG/app.log" 2>&1 &
  echo $! >"$OUT/app.pid"
)
PIDS+=("$(cat "$OUT/app.pid")")
echo "waiting for the app window (the first build takes a while, see $LOG/app.log)"
wait_for 900 "the app to run" 'grep -qE "Running .*heem|target/debug/.*client" "$LOG/app.log" || [ -n "$(find "$APP_HOME" -type f 2>/dev/null | head -1)" ]' || true
sleep 15
shot 00-app-started

if [ -n "${NONINTERACTIVE:-}" ]; then
  say "NONINTERACTIVE: the app's start is checked; the clicks are skipped"
  clause "the app starts without a fake core" "$(grep -qi 'fake' "$LOG/app.log" && echo failed || echo ok)"
  clause "the photo upload" skipped-needs-pairing
  say "summary"
  printf '%s\n' "${RESULTS[@]}" | tee "$EVIDENCE/summary.txt"
  exit 0
fi

say "pairing the app"
manual "set-up: server address localhost:$HTTPS_PORT (trust it), Personal device, email $EMAIL, the code is in $OUT/mail/ (latest mail-N.txt), device name $DEVICE_NAME, then wait for the Overview"
wait_for 60 "the desktop to be a device of the server" "[ \"\$(db \"select count(*) from devices where device_name='$DEVICE_NAME'\")\" = 1 ]" || true
shot 01-paired
clause "the desktop pairs" "$([ "$(db "select count(*) from devices where device_name='$DEVICE_NAME'")" = 1 ] && echo ok || echo failed)"

# ---- Timer from a second device on Timeline
say "second device: a timer change by sync.push"
bun scripts/proof-second-device.ts "$HTTPS_PORT" "$ADMIN_FILE" timer "Proof timer" | tee "$EVIDENCE/second-device-timer.txt"
manual "open Timeline: the timer 'Proof timer' is listed"
shot 02-timeline-timer
clause "timer from a second device on Timeline" "$(grep -q 'accepted proof-change-' "$EVIDENCE/second-device-timer.txt" && echo 'pushed ok; Timeline screenshot 02 to check' || echo failed)"

# ---- Notification on Overview + card, answered from the row menu
say "notification: a typed turn makes the stub AI call notifications.send"
manual "open the folded chat (or Assistant) and type: send me a notification. Then open Overview (the notification row and its card)"
wait_for 60 "the notification row" "[ \"\$(db \"select count(*) from notifications\")\" -ge 1 ]" || true
shot 03-overview-notification
db -header -column "select * from notifications" | tee "$EVIDENCE/db-notifications.txt"
manual "in the row menu of the notification pick Acknowledge (or Snooze, or Settle)"
sleep 3
shot 04-notification-acted
{
  db -header -column "select * from notification_answers"
  db -header -column "select * from notification_snoozes"
} | tee "$EVIDENCE/db-notification-acted.txt"
grep -c 'acted' "$LOG/server.log" | sed 's/^/server log lines with "acted": /' | tee "$EVIDENCE/server-log-acted.txt" || true
clause "notification answered from the row menu" "$(notification_acted && echo ok || echo failed)"

# ---- Chat reply
manual "in Chat type: hello. The stub's text reply shows (the reply tags are not shown)"
shot 05-chat-reply
clause "chat reply" "screenshot 05 to check"

# ---- Photo
say "photo: PUT /people/$ADMIN_PERSON/photo with the admin credential"
status=$(curl -ks -o /dev/null -w '%{http_code}' -X PUT "https://localhost:$HTTPS_PORT/people/$ADMIN_PERSON/photo" \
  -H "Authorization: Bearer $ADMIN_CREDENTIAL" -H 'Content-Type: image/png' \
  --data-binary "@$REPO/apps/client/src-tauri/icons/icon.png")
echo "photo upload: HTTP $status" | tee "$EVIDENCE/photo-upload.txt"
db -header -column "select person_id, media_type, byte_size from person_photos" | tee -a "$EVIDENCE/photo-upload.txt"
manual "look at the person's ring (Overview or Assistant): the photo shows"
shot 06-photo-ring
clause "uploaded photo shows" "$([ "$status" = 200 ] || [ "$status" = 204 ] && echo 'uploaded ok; screenshot 06 to check' || echo "upload failed ($status)")"

# ---- Call, microphone off; the figure moves from a typed turn
say "call: start, mute, unmute, end (microphone off); the reply comes from a turn typed in the folded chat"
RECORDING="$EVIDENCE/call-figure.mp4"
ffmpeg -loglevel error -y -f x11grab -framerate 15 -i "$DISPLAY" -t 90 -pix_fmt yuv420p "$RECORDING" &
RECORD_PID=$!
PIDS+=("$RECORD_PID")
manual "press Call, then Mute, then Unmute. Fold open the chat, type: hello. The figure moves (the reply carries [[smile]] tags). Then press End"
shot 07-call-after
kill -INT "$RECORD_PID" 2>/dev/null || true
wait "$RECORD_PID" 2>/dev/null || true
grep -E 'call\.' "$LOG/server.log" | tee "$EVIDENCE/server-log-call.txt" || true
clause "call start/mute/unmute/end in the server log" "$(grep -q 'call\.' "$EVIDENCE/server-log-call.txt" && echo ok || echo 'no call.* lines (check the server log level)')"
clause "figure moves" "recording $RECORDING to check"

# ---- Setting reaches a second device
say "setting: follow the logs as the second device, then change Density in the app"
bun scripts/proof-second-device.ts "$HTTPS_PORT" "$ADMIN_FILE" follow 120 | tee "$EVIDENCE/second-device-setting.txt" &
FOLLOW_PID=$!
sleep 3
manual "open settings (Ctrl+,), change Density, Save. The second device prints the event within 120 s"
wait "$FOLLOW_PID" || true
clause "setting reaches a second device" "$(grep -q 'setting.changed {' "$EVIDENCE/second-device-setting.txt" && echo ok || echo failed)"

say "summary (the release clause is checked by scripts/check-release-fakes.sh)"
printf '%s\n' "${RESULTS[@]}" | tee "$EVIDENCE/summary.txt"
echo "evidence: $EVIDENCE"
