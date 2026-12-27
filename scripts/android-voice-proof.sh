#!/usr/bin/env bash
# The Android voice proof, on a real heem-server and the real app in an emulator:
#   A. a recorded wake clip fed into the emulator's microphone, with the app
#      open, starts a request (summoning_decisions: wake_word_heard -> request_heard);
#   B. the request makes the (stub) AI call `notifications.send`, and the
#      notification shows in the Android notification shade;
#   C. recovery: the server restarts, the app reconnects by itself, and the clip
#      starts a request again. Reported as "recovery: ok|failed", apart from A+B.
#   D. optional, with IDLE_CHECK=1: after C the phone idles with the screen off for
#      IDLE_SECONDS (120), keeping the same connection, and the clip then starts a
#      request. Reported as "idle: ok|failed|skipped".
# Evidence (logs, database rows, screenshots) goes to $EVIDENCE.
#
# SCENARIO=phone-screens runs the proof of "Shared screens on the phone" instead
# (see the `phone-screens-proof` recipe): after pairing, the shared screens are
# walked by uiautomator taps, and the voice parts A, B and C are skipped. Every
# step records a clause (ok, failed, or "not there" when the screen it needs is
# not in the APK, as in a baseline build of develop) and goes on. Shots and
# clauses go to target/android-phone-proof/${PROOF_LABEL:-branch}/evidence. A
# run of the same label first moves the earlier folder aside (nothing is deleted).
#
# SCENARIO=phone-feedback runs the phone proof of "Report a bug from the apps":
# a bug report and a suggestion filed from the settings, then a bug filed in
# airplane mode that waits over a restart of the app and goes out once. Run it
# with PROOF_LABEL=feedback.
#
# SCENARIO=vibration runs the phone half of "Sounds and vibration": vibration at
# its default (off), then "On", "Off" and "Off in a conversation", each chosen by
# the settings row of the app, each followed by a notification from the
# assistant; then a spoken request (the wake clip), where the assistant starts to
# listen and a notification arrives in the conversation. The phone's vibrator
# service (dumpsys vibrator_manager) and the app's HeemVibration log line must
# agree. It also checks the notification sound of the new channel (Android's
# event log and its player) and the listening tone. APK=<a release APK> runs the
# same on a release build. Port 11434 taken by an Ollama of the machine: run it
# as `unshare -rn bash -c 'ip link set lo up; exec scripts/android-voice-proof.sh'`.
# Without KVM: ANDROID_I_WANT_MY_TCG=yes EMULATOR_ARGS="-accel off -no-audio"
# BOOT_TIMEOUT=2700 (very slow). EMULATOR_PORT=<even port> picks the port;
# ATTACH_SERIAL=emulator-<port> uses an emulator that is already booted and that
# the caller started (it is left running). Evidence: <label folder>/evidence.
#
# SCENARIO=service-restart proves the phone's one relay: the screens are swiped
# away and opened again on the same connection; then the process is killed,
# Android makes the voice service again without the screens, it connects by
# itself and does not listen; the screens opened after that use its connection,
# and it hears the wake clip. Needs a debug APK (it kills the process through run-as).
#
# SCENARIO=alarms proves the phone's alarms and its microphone: a timer rings on
# a phone that is on silent and locked, and Stop and Snooze work; it rings with
# airplane mode on, with the process gone, and after a restart of the phone that
# nobody unlocked; a stop on another device ends it. The microphone is open only
# while the app is, and a second notification sounds while the first is still in
# the shade. It needs no AI, so an Ollama of the machine may run. It restarts
# the emulator's Android.
#
# Needs: the AVD `heem-phone`, the voice models, bun, adb, sqlite3 and cargo. The
# debug x86_64 APK is built from this checkout, unless APK=<path> names one.
# The proof has its own emulator (a free port, its own serial) and touches no
# other emulator, adb device or process: an emulator that is already running is
# left alone, and only the one this script started is killed. See the
# `android-voice-proof` recipe in the justfile.
set -euo pipefail

REPO="$(cd "$(dirname "$0")/.." && pwd)"
SCENARIO="${SCENARIO:-}"
if [ "$SCENARIO" = vibration ]; then PROOF_LABEL="${PROOF_LABEL:-vibration}"; fi
if [ "$SCENARIO" = phone-screens ] || [ "$SCENARIO" = vibration ] || [ "$SCENARIO" = phone-feedback ]; then
  PROOF_BASE="${PROOF_DIR:-$REPO/target/android-phone-proof}"
  mkdir -p "$PROOF_BASE"
  OUT="$PROOF_BASE/${PROOF_LABEL:-branch}"
  if [ -e "$OUT" ]; then mv "$OUT" "$OUT.$(date +%Y%m%d-%H%M%S)"; fi
  mkdir -p "$OUT"
else
  PROOF_BASE="${PROOF_DIR:-$REPO/target/android-voice-proof}"
  mkdir -p "$PROOF_BASE"
  OUT="$(mktemp -d "$PROOF_BASE/run.XXXXXX")" # this run's own folder; nothing is deleted
fi
EVIDENCE="${EVIDENCE:-$OUT/evidence}"
MODELS="${HEEM_VOICE_MODELS:-$HOME/.cache/heem-voice-models}"
AVD="${AVD:-heem-phone}"
WAKE_CLIP="${WAKE_CLIP:-$MODELS/sherpa-onnx-moonshine-tiny-en-int8/test_wavs/0.wav}"
APK_BUILT="$REPO/apps/client/src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk"
APK="${APK:-}"
EMAIL="admin@example.org"
DEVICE_NAME="proof-phone"
HTTPS_PORT=8443
MAIL_PORT=2525
STUB_PORT=11434 # Ollama's default address, which the server uses without any setting
GRPC_PORT=8554

DATA="$OUT/data"
LOG="$OUT/logs"
DB="$DATA/heem.db"
PLAY_CLIP="$OUT/play-clip"
PIDS=()
SERIAL=""

# Every adb call of the proof goes to the proof's own emulator.
adb() { command adb -s "$SERIAL" "$@"; }

port_free() { ! (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null; }

# An even console port (the emulator also takes the next one for adb) that
# nothing listens on and that adb does not know as a device.
pick_emulator_port() {
  local known port
  known="$(command adb devices | cut -f1)"
  for port in $(seq 5554 2 5584); do
    if port_free "$port" && port_free "$((port + 1))" && ! grep -qx "emulator-$port" <<<"$known"; then
      echo "$port"
      return 0
    fi
  done
  return 1
}

say() { printf '\n== %s\n' "$*"; }
shot() { adb exec-out screencap -p >"$EVIDENCE/$1.png"; }
tap() { adb shell input tap "$1" "$2"; }
type_text() { adb shell input text "$1"; }
db() { sqlite3 "$DB" "$@"; }
strip_ansi() { sed 's/\x1b\[[0-9;]*m//g' "$@"; }

cleanup() {
  # A run that stops while the phone is cut off must not leave it offline.
  if [ -n "$SERIAL" ]; then adb shell cmd connectivity airplane-mode disable >/dev/null 2>&1 || true; fi
  if [ -n "${KEEP_RUNNING:-}" ]; then
    say "KEEP_RUNNING is set: the emulator, the server and the helpers stay up"
    return
  fi
  say "stopping the emulator, the server and the helpers this run started"
  if [ -n "$SERIAL" ] && [ -z "${ATTACH_SERIAL:-}" ]; then adb emu kill >/dev/null 2>&1 || true; fi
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
  adb exec-out screencap -p >"$EVIDENCE/timeout-screen.png" 2>/dev/null || true
  return 1
}

if [ "$SCENARIO" != alarms ] && (exec 3<>"/dev/tcp/127.0.0.1/$STUB_PORT") 2>/dev/null; then
  echo "127.0.0.1:$STUB_PORT is taken (an Ollama of your own?). The server talks to Ollama" >&2
  echo "at that address, so the stub needs it. Stop that one, or run this script in a" >&2
  echo "network namespace of its own (for example: unshare -rn)." >&2
  exit 1
fi

mkdir -p "$LOG" "$EVIDENCE" "$DATA"
echo "this run's folder: $OUT"
chmod 700 "$DATA"
ln -s "$MODELS" "$DATA/models"

say "building the server"
(cd "$REPO" && cargo build -p heem-server)
if [ -z "$APK" ]; then
  say "building the APK from this checkout"
  (cd "$REPO/apps/client" && bun run tauri android build --apk --debug --target x86_64 --ci --config '{"version":"0.0.1-dev"}')
  APK="$APK_BUILT"
fi
[ -f "$APK" ] || { echo "no APK at $APK" >&2; exit 1; }
echo "APK: $APK"

say "starting the mail sink, the stub Ollama and the server"
cd "$REPO"
start mail-sink bun scripts/proof-mail-sink.ts "$MAIL_PORT" "$OUT/mail"
TITLE_FILE="$OUT/notification-title"
if [ "$SCENARIO" != phone-screens ] && [ "$SCENARIO" != vibration ] && [ "$SCENARIO" != phone-feedback ] &&
  [ "$SCENARIO" != alarms ]; then
  printf 'Heem proof' >"$TITLE_FILE"
  STUB_PORT="$STUB_PORT" STUB_TITLE_FILE="$TITLE_FILE" STUB_TOOL_ARGS="{\"device\":\"$DEVICE_NAME\",\"title\":\"Heem proof\",\"body\":\"Sent by the assistant\"}" \
    start stub-ollama bun scripts/stub-ollama.ts
fi
# The phone proof's Admin panel tile needs the built admin panel (`just admin-panel`);
# the server serves it when found.
if [ "$SCENARIO" = phone-screens ] && [ -z "${ADMIN_DIR:-}" ] && [ -f "$REPO/apps/web-admin/dist/index.html" ]; then
  ADMIN_DIR="$REPO/apps/web-admin/dist"
fi
start_server() { # the same data dir and ports every time; the log is kept per start
  SERVER_STARTS=$((SERVER_STARTS + 1))
  RUST_LOG=info \
    start "server-$SERVER_STARTS" target/debug/heem-server --data-dir "$DATA" --https-port "$HTTPS_PORT" --http-port 8080 \
    ${ADMIN_DIR:+--admin-dir "$ADMIN_DIR"}
  SERVER_PID="${PIDS[${#PIDS[@]} - 1]}"
  ln -sf "server-$SERVER_STARTS.log" "$LOG/server.log"
}
SERVER_STARTS=0
SERVER_PID=""
start_server
wait_for 60 "the server" 'grep -q "HTTPS on" "$LOG/server.log"'

say "first-run set-up over the connection (mail, admin, assistant, speech, wake phrase)"
ADMIN_FILE="$OUT/admin.json"
PROOF_ADMIN_FILE="$ADMIN_FILE" bun scripts/proof-setup.ts "$HTTPS_PORT" "$MAIL_PORT" "$OUT/mail" "$EMAIL"

if [ "$SCENARIO" = phone-screens ] || [ "$SCENARIO" = vibration ] || [ "$SCENARIO" = phone-feedback ]; then
  # The stub starts after set-up: the first typed turn makes the AI call
  # notifications.send to the admin's person, which the phone belongs to.
  ADMIN_PERSON="$(bun -e 'console.log(JSON.parse(require("fs").readFileSync(process.argv[1],"utf8")).person)' "$ADMIN_FILE")"
  printf 'Heem phone proof' >"$TITLE_FILE"
  STUB_PORT="$STUB_PORT" STUB_TITLE_FILE="$TITLE_FILE" STUB_REPLY='Hello from the stub.' \
    STUB_TOOL_ARGS="{\"person\":\"$ADMIN_PERSON\",\"title\":\"Heem phone proof\",\"body\":\"Sent by the assistant\"}" \
    start stub-ollama bun scripts/stub-ollama.ts
  wait_for 20 "the stub" 'grep -q listening "$LOG/stub-ollama.log"'
fi

# Other emulators or devices that were already there are only listed, never used.
command adb devices >"$EVIDENCE/adb-devices-before.txt" 2>&1 || true
if [ -n "${ATTACH_SERIAL:-}" ]; then
  SERIAL="$ATTACH_SERIAL"
  say "using the emulator $SERIAL, started by the caller (it is left running)"
else
  EMULATOR_PORT="${EMULATOR_PORT:-$(pick_emulator_port)}" || { echo "no free emulator port" >&2; exit 1; }
  SERIAL="emulator-$EMULATOR_PORT"
  say "booting the emulator $AVD as $SERIAL"
  # shellcheck disable=SC2086 # EMULATOR_ARGS is a list of flags
  start emulator emulator -avd "$AVD" -port "$EMULATOR_PORT" -no-window -no-snapshot -no-boot-anim -gpu swiftshader_indirect -grpc "$GRPC_PORT" ${EMULATOR_ARGS:-}
  command adb start-server >/dev/null
fi
wait_for "${BOOT_TIMEOUT:-900}" "the emulator to boot" '[ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d "\r")" = 1 ]'
adb shell input keyevent KEYCODE_WAKEUP
adb shell wm dismiss-keyguard || true
# A run that was killed hard may have left airplane mode on: pairing needs the network.
adb shell cmd connectivity airplane-mode disable >/dev/null 2>&1 || true

say "installing the app"
adb uninstall app.heem.client >/dev/null 2>&1 || true
adb install -g "$APK"
adb shell pm grant app.heem.client android.permission.RECORD_AUDIO
adb shell pm grant app.heem.client android.permission.POST_NOTIFICATIONS
adb logcat -c
adb shell am start -n app.heem.client/.MainActivity

# The emulator is slow: wait until a text is on the screen before each step.
on_screen() { # text, seconds
  wait_for "${2:-240}" "'$1' on the screen" "screen_has '$1'"
}
# One look at the screen; an "isn't responding" dialog of the system (the host is
# busy) is answered with Wait.
screen_has() {
  local dump wait_node b
  dump="$(adb exec-out uiautomator dump /dev/tty 2>/dev/null)" || return 1
  if grep -q "isn't responding" <<<"$dump"; then
    # The dialog moves: find its Wait button.
    wait_node="$(sed 's/<node /\n&/g' <<<"$dump" | grep ' text="Wait" ' | head -n 1)"
    b="$(sed -nE 's/.*bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]".*/\1 \2 \3 \4/p' <<<"$wait_node")"
    if [ -n "$b" ]; then
      read -r l t r bt <<<"$b"
      adb shell input tap $(((l + r) / 2)) $(((t + bt) / 2))
    fi
    return 1
  fi
  grep -q "$1" <<<"$dump"
}

# Tap a field and type into it; under load the emulator drops keys, so check the
# text arrived whole and otherwise clear the field and type again.
enter_text() { # x, y, text
  local try
  for try in 1 2 3 4; do
    if [ "$try" = 1 ]; then tap "$1" "$2"; fi # the field keeps its focus afterwards
    sleep 1
    adb shell input keycombination 113 29 || true # ctrl+a
    adb shell input keyevent 67 || true # delete
    type_text "$3"
    if on_screen "$3" 25 2>/dev/null; then return 0; fi
  done
  on_screen "$3" 30
}

app_pid() { adb shell pidof app.heem.client | tr -d '\r'; }
no_screens() { ! adb shell dumpsys activity activities | grep -q 'ActivityRecord.*app.heem.client/.MainActivity'; }
close_screens() { # the person swipes the app away in the recent apps
  local _
  # A swipe is sometimes lost on a busy host: swipe again.
  for _ in 1 2 3 4; do
    adb shell input keyevent KEYCODE_HOME
    sleep 2
    adb shell input keyevent KEYCODE_APP_SWITCH
    sleep 4
    adb shell input swipe 540 1200 540 100 150
    sleep 3
    adb shell input keyevent KEYCODE_HOME
    wait_for 8 "the screens to be gone" no_screens && return 0
  done
  return 1
}
nothing_runs() {
  [ -z "$(app_pid)" ] && ! adb shell dumpsys activity services app.heem.client | grep -q 'ServiceRecord.*VoiceService'
}
stays_stopped() { wait_for 20 "the app to stop" nothing_runs && sleep 15 && nothing_runs; }

say "pairing the app through its own screens"
on_screen "Get started"
if [ "$SCENARIO" = service-restart ]; then
  # Swiped away before the sign-in: nothing may stay behind.
  UNPAIRED=failed
  if close_screens && stays_stopped; then UNPAIRED=ok; fi
  adb shell am start -n app.heem.client/.MainActivity
  on_screen "Get started"
fi
# A tap is sometimes lost on a busy host: press again until the next page shows.
press_until() { # x, y, text of the next page
  local _
  for _ in 1 2 3 4 5 6; do
    tap "$1" "$2"
    on_screen "$3" 40 2>/dev/null && return 0
  done
  on_screen "$3" 30
}
press_until 540 1552 "Find your home server" # Get started
# The address is typed: a server that is found may be another one of this house.
press_until 540 1481 "Server address" # Type the address
sleep 2
enter_text 540 1405 "10.0.2.2:$HTTPS_PORT" # server address
press_until 540 1162 "Whose device is this" # Continue (the keyboard is up)
sleep 2
press_until 540 1697 "We will email you a code" # Continue: Personal is chosen
sleep 2
enter_text 540 1405 "$EMAIL" # email
shot pair-2-email
tap 540 1162 # Continue
wait_for 120 "the sign-in mail" '[ "$(ls "$OUT/mail" | wc -l)" -gt 1 ]'
code=$(grep -ho 'sign-in code: [0-9]*' "$OUT/mail/mail-$(ls "$OUT/mail" | wc -l).txt" | grep -o '[0-9]*$')
sleep 3
tap 200 1348 # first digit box
sleep 1
type_text "$code"
sleep 4
tap 540 1237 # Continue
sleep 10
enter_text 540 1298 "$DEVICE_NAME" # device name
tap 540 1270 # Continue
wait_for 60 "the phone to be a device of the server" '[ "$(db "select count(*) from devices where device_name=\"$DEVICE_NAME\"")" = 1 ]'
sleep 8
shot 01-paired
echo "paired: $(db "select device_name from devices where device_name='$DEVICE_NAME'")"

phone_id=$(db "select device_id from devices where device_name='$DEVICE_NAME'")

# ---- SCENARIO=phone-screens: the shared screens on the phone. Every step records a
# clause and goes on: ok, failed, or "not there" when the UI the step needs is not
# in this APK (a baseline build of develop lacks the tile, the row, the back handling).
UI_XML="$EVIDENCE/ui-current.xml"
CLAUSES="$EVIDENCE/clauses.txt"
SCREEN_H=2400

clause() { # name, result
  echo "$1: $2" >>"$CLAUSES"
  echo "[clause] $1: $2"
}

# Dump the screen's nodes to $UI_XML, one node per line (retried: uiautomator
# sometimes cannot get an idle state while the page animates).
ui_dump() {
  local try
  for try in 1 2 3; do
    if adb exec-out uiautomator dump /dev/tty 2>/dev/null | tr -d '\r' >"$UI_XML.raw" && grep -q '<hierarchy' "$UI_XML.raw"; then
      sed 's/<node /\n&/g' "$UI_XML.raw" >"$UI_XML"
      return 0
    fi
    sleep 1
  done
  return 1
}

# The nodes whose text or content-desc is <text>; a trailing * means "starts with",
# and a * at both ends "holds".
node_lines() {
  local text="$1" prefix='' suffix='' escaped
  text="${text//&/&amp;}"
  if [[ "$text" == '*'* ]]; then
    text="${text#\*}"
    prefix='[^"]*'
  fi
  if [[ "$text" == *'*' ]]; then
    text="${text%\*}"
    suffix='[^"]*'
  fi
  escaped="$(printf '%s' "$text" | sed 's#[][\.*^$/(){}+?|]#\\&#g')"
  grep -E " (text|content-desc)=\"$prefix$escaped$suffix\" " "$UI_XML" || true
}

line_bounds() { # a node line -> "left top right bottom"
  sed -nE 's/.*bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]".*/\1 \2 \3 \4/p' <<<"$1"
}

# The centre ("x y") of the last node that matches <text> and the pick:
# bar (in the bottom 15% of the screen), notbar (above it) or any. Empty when none.
node_centre() { # text, pick
  local pick="${2:-any}" line b left top right bottom found=''
  while IFS= read -r line; do
    b="$(line_bounds "$line")"
    [ -n "$b" ] || continue
    read -r left top right bottom <<<"$b"
    if [ "$left" -eq "$right" ] || [ "$top" -eq "$bottom" ]; then continue; fi
    case "$pick" in
      bar) if [ $(((top + bottom) / 2)) -lt $((SCREEN_H * 85 / 100)) ]; then continue; fi ;;
      notbar) if [ $(((top + bottom) / 2)) -ge $((SCREEN_H * 85 / 100)) ]; then continue; fi ;;
    esac
    found="$(((left + right) / 2)) $(((top + bottom) / 2))"
  done < <(node_lines "$1")
  printf '%s' "$found"
}

has_text() { # text [bar|notbar|any]: one look at the screen
  ui_dump || return 1
  [ -n "$(node_centre "$1" "${2:-any}")" ]
}

# Tap the centre of the node whose text or content-desc is <text> (waits up to
# TAP_WAIT seconds, default 6, for it). Fails with a message when it is absent.
# The default pick is notbar: the bar's own labels need the pick "bar".
tap_text() { # text [bar|notbar|any]
  local text="$1" pick="${2:-notbar}" point x y i
  for i in $(seq "${TAP_WAIT:-20}"); do
    if ui_dump; then
      point="$(node_centre "$text" "$pick")"
      if [ -n "$point" ]; then
        read -r x y <<<"$point"
        echo "tap '$text' at $x,$y"
        tap "$x" "$y"
        return 0
      fi
    fi
    sleep 1
  done
  echo "tap_text: '$text' ($pick) is not on the screen (see $EVIDENCE/ui-missing.xml)" >&2
  cp "$UI_XML" "$EVIDENCE/ui-missing.xml" 2>/dev/null || true
  return 1
}

# present_clause <name> <text> <pick> <result when it is absent>
present_clause() {
  # A look at the screen can fail while it animates: look again for a few seconds.
  if has_text "$2" "$3" || wait_for 8 "$2 on the screen" "has_text '$2' '$3'"; then clause "$1" ok; else clause "$1" "$4"; fi
}
# Press a tile of the All sheet; a lost tap leaves the sheet open, so press again.
tap_tile() { # text
  local try
  for try in 1 2 3; do
    tap_text "$1" any || return 1
    wait_for 12 "the All sheet to close" '! has_text "All areas" any' && return 0
  done
  return 1
}
# absent_clause <name> <text> <pick> <result when it is there>
absent_clause() {
  if has_text "$2" "$3"; then clause "$1" "$4"; else clause "$1" ok; fi
}

# After pairing, a new person's phone offers to teach the assistant their
# voice ("Step 6 of 6"). The proofs here do not enrol: "Not now".
skip_voice_step() {
  if has_text "Teach Heem your voice" any; then
    tap_text "Not now" any || return 1
    wait_for 30 "the voice step to close" '! has_text "Teach Heem your voice" any' || return 1
    sleep 3
  fi
}

top_activity() {
  local top
  top="$(adb shell dumpsys activity activities | tr -d '\r' | grep -E 'topResumedActivity|mResumedActivity' | head -n 1 || true)"
  echo "$top" >>"$EVIDENCE/top-activity.txt"
  printf '%s' "$top"
}
front_has() { [[ "$(top_activity)" == *"$1"* ]]; }
ensure_app() {
  if ! front_has app.heem.client; then
    adb shell am start -n app.heem.client/.MainActivity
    sleep 8
  fi
  # Settings has no bar: leave it with back (Settings asks about unsaved changes).
  if has_text "Settings groups" any; then
    adb shell input keyevent 4
    sleep 3
  fi
}
# The single text field of the Chat screen: "left top right bottom", or empty.
edit_bounds() {
  local line
  ui_dump || return 0
  line="$(grep 'class="android.widget.EditText"' "$UI_XML" | tail -n 1 || true)"
  [ -n "$line" ] && line_bounds "$line"
  return 0
}
scroll_top() {
  local i
  for i in 1 2 3 4 5; do
    adb shell input swipe 540 $((SCREEN_H * 30 / 100)) 540 $((SCREEN_H * 75 / 100)) 250
  done
  sleep 1
}
# 0 when <text> is found above the bar, scrolling the page down up to 5 times.
text_scrolling() {
  local i
  for i in 1 2 3 4 5; do
    if has_text "$1" "${2:-notbar}"; then return 0; fi
    adb shell input swipe 540 $((SCREEN_H * 70 / 100)) 540 $((SCREEN_H * 30 / 100)) 300
    sleep 1
  done
  has_text "$1" "${2:-notbar}"
}
# Tap All and wait until the sheet has settled (it animates in, slowly on a busy host).
open_all_sheet() {
  # A sheet left open by an earlier step would be closed by the tap: close it first.
  if has_text "All areas" any; then
    adb shell input keyevent 4
    sleep 2
  fi
  tap_text All bar || return 1
  wait_for 40 "the All sheet" 'has_text Lists any' || true
  sleep 2
}

phone_screens() {
  : >"$CLAUSES"
  SCREEN_H="$(adb shell wm size | tr -d '\r' | grep -oE '[0-9]+x[0-9]+$' | tail -n 1 | cut -dx -f2)"
  echo "screen height: $SCREEN_H" | tee "$EVIDENCE/screen-size.txt"
  adb shell input keyevent KEYCODE_WAKEUP

  say "01-opening: a new person's phone opens on its opening screen, with the bar"
  ensure_app
  sleep 3
  shot 01-opening
  ui_dump && cp "$UI_XML" "$EVIDENCE/ui-01-opening.xml"
  for label in Overview Timeline Chat All; do
    present_clause "01 bar label $label" "$label" bar failed
  done
  if has_text Assistant bar || has_text Heem bar; then clause "01 bar label Assistant (or its name)" ok; else clause "01 bar label Assistant (or its name)" failed; fi

  say "02-notification: a second device makes the assistant notify the admin's person"
  bun scripts/proof-second-device.ts "$HTTPS_PORT" "$ADMIN_FILE" notify "send me a notification" | tee "$EVIDENCE/second-device-notify.txt" || true
  wait_for 60 "the notification row" '[ "$(db "select count(*) from notifications")" -ge 1 ]' || true
  sleep 4
  shot 02-notification
  db -header -column "select * from notifications" | tee "$EVIDENCE/db-notifications.txt"
  adb shell dumpsys notification --noredact | awk '/NotificationRecord\(/{keep = ($0 ~ /pkg=app\.heem\.client/)} keep' >"$EVIDENCE/dumpsys-notification.txt" || true
  clause "02 notification row in the server" "$([ "$(db "select count(*) from notifications where title='Heem phone proof'")" -ge 1 ] && echo ok || echo failed)"
  clause "02 system notification of the app" "$(grep -qF 'Heem phone proof' "$EVIDENCE/dumpsys-notification.txt" && echo ok || echo failed)"
  present_clause "02 notification row on Overview" "Heem phone proof*" notbar failed

  say "03-timeline-timer: a timer from the second device shows on Timeline"
  bun scripts/proof-second-device.ts "$HTTPS_PORT" "$ADMIN_FILE" timer "Proof timer" 3600000 | tee "$EVIDENCE/second-device-timer.txt" || true
  if tap_text Timeline bar; then
    sleep 4
    shot 03-timeline-timer
    present_clause "03 Timeline lists the timer" "Proof timer*" notbar failed
  else
    shot 03-timeline-timer
    clause "03 Timeline lists the timer" failed
  fi

  say "04-timers: All -> Timers"
  if open_all_sheet && tap_tile Timers; then
    sleep 3
    wait_for 20 "the timer in the Timers area" 'has_text "Proof timer*" notbar' || true
    shot 04-timers
    present_clause "04 Timers area lists the timer" "Proof timer*" notbar failed
  else
    shot 04-timers
    clause "04 Timers area lists the timer" failed
  fi

  say "05-assistant: the Assistant area"
  if tap_text Assistant bar || tap_text Heem bar; then
    sleep 6
    shot 05-assistant
    clause "05 Assistant area" "opened; the shot shows if the figure is drawn (or the fallback)"
  else
    shot 05-assistant
    clause "05 Assistant area" failed
  fi

  say "06-chat-keyboard: Chat, the field focused, the keyboard up"
  if tap_text Chat bar; then
    sleep 3
    local bounds left top right bottom
    bounds="$(edit_bounds)"
    if [ -n "$bounds" ]; then
      read -r left top right bottom <<<"$bounds"
      tap $(((left + right) / 2)) $(((top + bottom) / 2))
      sleep 2
      type_text "hello%sphone"
      sleep 2
      shot 06-chat-keyboard
      adb shell dumpsys input_method | grep -E 'mInputShown' >"$EVIDENCE/ime-state.txt" || true
      clause "06 keyboard is up" "$(grep -q 'mInputShown=true' "$EVIDENCE/ime-state.txt" && echo ok || echo failed)"
      bounds="$(edit_bounds)"
      echo "field bounds with the keyboard up: ${bounds:-none}" | tee "$EVIDENCE/chat-field-bounds.txt"
      if [ -n "$bounds" ]; then
        read -r left top right bottom <<<"$bounds"
        # The keyboard covers about the lower 40%: the field must be above 65%.
        clause "06 chat field is visible above the keyboard" "$([ "$bottom" -lt $((SCREEN_H * 65 / 100)) ] && echo ok || echo "failed (field bottom $bottom of $SCREEN_H)")"
      else
        clause "06 chat field is visible above the keyboard" failed
      fi
      adb shell input keyevent 4 # the first back only hides the keyboard
      sleep 1
    else
      shot 06-chat-keyboard
      clause "06 chat field found" failed
    fi
  else
    shot 06-chat-keyboard
    clause "06 Chat area" failed
  fi

  say "07-all-sheet: the All sheet"
  ensure_app
  if open_all_sheet; then
    sleep 2
    shot 07-all-sheet
    for label in Lists Timers Clipboard Settings; do
      present_clause "07 sheet has $label" "$label" any failed
    done
    present_clause "07 sheet has the Admin panel tile" "Admin panel" any "not there"
  else
    shot 07-all-sheet
    clause "07 All sheet opens" failed
  fi

  say "08-back: the sheet, then the opening screen, then the app"
  ensure_app
  if open_all_sheet; then
    sleep 2
    adb shell input keyevent 4
    sleep 2
    shot 08a-back-sheet
    if front_has app.heem.client && ! has_text Clipboard any; then clause "08 back closes the All sheet" ok; else clause "08 back closes the All sheet" "not there"; fi
  else
    clause "08 back closes the All sheet" failed
  fi
  ensure_app
  if tap_text Chat bar; then
    sleep 3
    adb shell input keyevent 4
    sleep 2
    shot 08b-back-to-opening
    if front_has app.heem.client && [ -z "$(edit_bounds)" ]; then clause "08 back from Chat goes to the opening screen" ok; else clause "08 back from Chat goes to the opening screen" "not there"; fi
  else
    clause "08 back from Chat goes to the opening screen" failed
  fi
  ensure_app
  shot 08c-at-opening
  adb shell input keyevent 4
  sleep 3
  shot 08c-back-leaves
  if front_has app.heem.client; then clause "08 back at the opening screen leaves the app" "not there"; else clause "08 back at the opening screen leaves the app" ok; fi
  ensure_app

  say "09-settings: no Listening among the groups (it is a page under Voice), an Opens on row"
  if open_all_sheet && tap_tile Settings; then
    wait_for 60 "Settings to load" 'has_text "Settings groups" any' || true
    sleep 2
    shot 09-settings
    ui_dump && cp "$UI_XML" "$EVIDENCE/ui-09-settings.xml"
    scroll_top
    if text_scrolling "Opens on" any; then shot 09b-settings-opens-on; clause "09 Settings has the Opens on row" ok; else clause "09 Settings has the Opens on row" "not there"; fi
    scroll_top
    if text_scrolling Listening any; then clause "09 Settings has no Listening group" "not there"; else clause "09 Settings has no Listening group" ok; fi
    scroll_top
    if text_scrolling Voice any; then echo "info: a Voice group is shown" | tee -a "$EVIDENCE/settings-info.txt"; else echo "info: no Voice group is shown" | tee -a "$EVIDENCE/settings-info.txt"; fi
    scroll_top
  else
    shot 09-settings
    clause "09 Settings opens" failed
  fi

  say "10-opens-on: choose Timeline, restart, the app opens on Timeline"
  ensure_app
  if open_all_sheet && tap_tile Settings && wait_for 60 "Settings to load" 'has_text "Settings groups" any' && scroll_top && text_scrolling "Opens on" any; then
    # No tap on "Opens on" itself: the last node of that name is the choice
    # control, and its centre is the Assistant choice. That change brought up the
    # Save bar over the Timeline choice, so the tap on Timeline was lost.
    sleep 2
    shot 10a-opens-on-choices
    if tap_text Timeline any; then
      sleep 1
      TAP_WAIT=8 tap_text "Save*" any || echo "no Save button: the choice may save by itself"
      sleep 3
      shot 10b-opens-on-saved
      wait_for 20 "opening_screen saved" "[ \"\$(db \"select opening_screen from device_settings where device_id='$phone_id'\")\" = timeline ]" || true
      db -header -column "select device_id, opening_screen from device_settings" | tee "$EVIDENCE/db-opening-screen.txt"
      clause "10 opening_screen of the phone is timeline in the server" "$([ "$(db "select opening_screen from device_settings where device_id='$phone_id'")" = timeline ] && echo ok || echo failed)"
      adb shell am force-stop app.heem.client
      adb shell am start -n app.heem.client/.MainActivity
      sleep 12
      shot 10c-after-restart
      # Timeline lists the timer; Overview shows the notification row instead.
      # A look can fail while the screen settles: look again for a while.
      local opened_on=failed
      if wait_for 20 "Timeline after the restart" 'has_text "Proof timer*" notbar && ! has_text "Heem phone proof*" notbar'; then opened_on=ok; fi
      cp "$UI_XML" "$EVIDENCE/ui-10c-after-restart.xml" 2>/dev/null || true
      clause "10 the app opens on Timeline after a restart" "$opened_on"
    else
      clause "10 Timeline is a choice of Opens on" "not there"
    fi
  else
    shot 10a-opens-on-choices
    clause "10 Opens on row" "not there"
  fi

  say "11-quick-link: All -> Admin panel opens the admin panel signed in, in Chrome"
  ensure_app
  local devices_before chrome_seen=no label point x y
  devices_before="$(db "select count(*) from devices")"
  local try
  if open_all_sheet && tap_text "Admin panel" any; then
    # On a busy host the server can miss the app's 10 s limit: the tile shows the
    # error and a second press tries again (the first error is kept as a shot).
    for try in 1 2 3; do
      wait_for 45 "Chrome in the foreground" 'front_has com.android.chrome' && break
      shot "11-quick-link-try-$try"
      tap_text "Admin panel" any || break
    done
    if front_has com.android.chrome; then
      chrome_seen=yes
      # First-run screens of Chrome and the server's certificate warning (the
      # browser trusts the server's certificate once: decision 736).
      for _ in $(seq 14); do
        sleep 2
        if ui_dump; then
          for label in "Accept & continue" "Use without an account" "No thanks" "No, thanks" "Got it" "Advanced" "Proceed to*"; do
            point="$(node_centre "$label" any)"
            if [ -n "$point" ]; then
              read -r x y <<<"$point"
              echo "chrome: tap '$label' at $x,$y"
              tap "$x" "$y"
              sleep 3
              break
            fi
          done
        fi
        if [ "$(db "select count(*) from admin_links")" = 0 ] && [ "$(db "select count(*) from devices")" -gt "$devices_before" ]; then break; fi
      done
      sleep 8
      shot 11-quick-link
      db -header -column "select device_id, device_name from devices" | tee "$EVIDENCE/db-devices-after-link.txt"
      db -header -column "select admin_link_id, person_id, valid_until from admin_links" | tee "$EVIDENCE/db-admin-links.txt"
      clause "11 Chrome opened" ok
      clause "11 the one-time link is gone after it is used" "$([ "$(db "select count(*) from admin_links")" = 0 ] && echo ok || echo failed)"
      clause "11 a new device row for the browser" "$([ "$(db "select count(*) from devices")" -gt "$devices_before" ] && echo ok || echo failed)"
    else
      shot 11-quick-link
      clause "11 Chrome opened" failed
    fi
  else
    shot 11-quick-link
    clause "11 Admin panel tile" "not there"
  fi
  echo "chrome seen: $chrome_seen" >>"$EVIDENCE/top-activity.txt"
  adb shell input keyevent KEYCODE_HOME

  say "12-no-fakes: the release frontend holds no fakes"
  if [ -d "$REPO/apps/client/dist" ]; then
    # The dist is the checkout's; with a baseline APK it is not the baseline's.
    if "$REPO/scripts/check-release-fakes.sh" "$REPO/apps/client/dist" >"$EVIDENCE/check-release-fakes.txt" 2>&1; then clause "12 no fakes in apps/client/dist" ok; else clause "12 no fakes in apps/client/dist" failed; fi
  else
    clause "12 no fakes in apps/client/dist" "not there (no dist)"
  fi

  adb logcat -d >"$EVIDENCE/logcat-full.txt" || true
  strip_ansi "$LOG/server.log" >"$EVIDENCE/server.log" || true
}

# ---- SCENARIO=vibration: the phone half of "Sounds and vibration". The vibration
# setting is changed only by its row in the app's Settings. A notification is sent
# by the assistant (the stub AI, armed again for each one), and what the phone
# did is read two ways that must agree: the vibrator service's own record of the
# calls by app.heem.client, and the app's HeemVibration log line.
vibrator_calls() { # calls by the app that the vibrator service has on record
  adb shell dumpsys vibrator_manager | tr -d '\r' | grep -c 'app\.heem\.client' || true
}
vibration_log_lines() { # the app's own log line, once per call
  adb logcat -d -s HeemVibration | tr -d '\r' | grep -c 'vibrate notification' || true
}
# Send one notification from the assistant and wait until it is on the phone.
# The stub is armed by mark_counts, which every caller runs first.
send_notification() { # title
  clear_shade
  ensure_app
  mark_counts
  printf '%s' "$1" >"$TITLE_FILE"
  bun scripts/proof-second-device.ts "$HTTPS_PORT" "$ADMIN_FILE" notify "send me a notification" >>"$EVIDENCE/second-device-notify.txt" || true
  wait_for 240 "the notification '$1' on the phone" "adb shell dumpsys notification --noredact | grep -qF '$1'"
  sleep 8 # a vibration is made when the notification is posted: let it show up
}
# Open the app's Settings page (All -> Settings), its Sound group, and show the
# Vibration row.
open_vibration_row() {
  adb shell input keyevent KEYCODE_WAKEUP
  adb shell wm dismiss-keyguard || true
  ensure_app
  open_all_sheet && tap_tile Settings || return 1
  wait_for 90 "Settings to load" 'has_text "Settings groups" any' || return 1
  scroll_top
  tap_text Sound any || return 1 # the group; the page shows one group at a time
  wait_for 30 "the Sound group" 'has_text Vibration any' || return 1
}
# Tap the control of a row: the node that follows the row's label (the label
# itself is plain text and takes no tap).
tap_row_control() { # label
  local at line b left top right bottom
  ui_dump || return 1
  at="$(grep -n " text=\"$1\" " "$UI_XML" | head -n 1 | cut -d: -f1)"
  [ -n "$at" ] || return 1
  while IFS= read -r line; do
    b="$(line_bounds "$line")"
    [ -n "$b" ] || continue
    read -r left top right bottom <<<"$b"
    if [ "$left" -eq "$right" ] || [ "$top" -eq "$bottom" ]; then continue; fi
    echo "tap the control of '$1' at $(((left + right) / 2)),$(((top + bottom) / 2))"
    tap $(((left + right) / 2)) $(((top + bottom) / 2))
    return 0
  done < <(tail -n +"$((at + 1))" "$UI_XML")
  return 1
}
# Press Save in the bar of unsaved changes and wait until the bar is gone.
save_settings() {
  tap_text Save any || return 1
  wait_for 30 "the Save bar to go" '! has_text Save any' || return 1
}
# Choose <label> in the Vibration row's menu and save.
choose_vibration() { # label, name for the files
  open_vibration_row || return 1
  sleep 2
  shot "vibration-row-before-$2"
  tap_row_control Vibration || return 1 # opens the menu
  sleep 2
  ui_dump && cp "$UI_XML" "$EVIDENCE/ui-vibration-menu-$2.xml"
  shot "vibration-menu-$2"
  # The menu's choices come last in the dump: the row's own button may carry
  # the same word.
  tap_text "$1" any || return 1
  sleep 2
  save_settings || return 1
  shot "vibration-row-after-$2"
}
# Switch "Sounds of a conversation" on and save (it starts off).
conversation_sounds_on() {
  open_vibration_row || return 1
  sleep 2
  tap_text "Sounds of a conversation" any || return 1 # the last match is the switch
  sleep 2
  save_settings || return 1
  shot conversation-sounds-on
}
vibration_setting() { db "select coalesce(vibration,'') from device_settings where device_id='$phone_id'"; }
# Android's own record of each alert (the event log): the sound of a
# notification of the app was really played (beep=1).
alert_beeps() {
  adb logcat -b events -d | tr -d '\r' | grep -cE 'notification_alert: \[0\|app\.heem\.client\|1\|[0-9a-f]+\|[0-9]+,[01],1,' || true
}
# The system's player was handed the app's own sound file.
own_sound_plays() {
  adb logcat -d | tr -d '\r' | grep -cE 'RingtonePlayer: play uri=android\.resource://app\.heem\.client/' || true
}
# The listening tone: a player of the app for USAGE_ASSISTANCE_SONIFICATION.
tone_players() {
  adb shell dumpsys audio | tr -d '\r' | grep -cE 'new player .*package:app\.heem\.client .*usage=USAGE_ASSISTANCE_SONIFICATION' || true
}
vibration_lines() { # of one moment: notification or listening
  adb logcat -d -s HeemVibration | tr -d '\r' | grep -c "vibrate $1" || true
}
# Empty the shade. Android 16 groups an app's notifications by itself and
# silences one that joins a group, so a sound is only due in an empty shade.
clear_shade() {
  adb shell input keyevent KEYCODE_WAKEUP
  adb shell wm dismiss-keyguard || true
  adb shell cmd statusbar expand-notifications
  sleep 3
  TAP_WAIT=3 tap_text "Clear all" any 2>/dev/null || true
  sleep 2
  adb shell cmd statusbar collapse
  sleep 1
}
same_clause() { # name, value, expected
  clause "$1" "$([ "$2" = "$3" ] && echo ok || echo "failed ($2, expected $3)")"
}
# Marks where the counts stand; run again at the start of each attempt of a
# spoken request, so only the attempt that was heard is counted.
mark_counts() {
  calls_0="$(vibrator_calls)"
  notification_0="$(vibration_lines notification)"
  listening_0="$(vibration_lines listening)"
  tones_0="$(tone_players)"
  beeps_0="$(alert_beeps)"
  plays_0="$(own_sound_plays)"
  curl -s -X POST "http://127.0.0.1:$STUB_PORT/arm" >/dev/null || true
}
# A spoken request (the wake clip, screen off): the assistant starts to listen,
# and the stub AI sends a notification while the conversation runs.
spoken_request() { # label
  clear_shade
  ATTEMPT_START=mark_counts
  if play_clip_until_heard "$1" yes; then
    ATTEMPT_START=""
    wait_for 60 "the notification '$NOTIFICATION_TITLE' on the phone" "adb shell dumpsys notification --noredact | grep -qF '$NOTIFICATION_TITLE'" || return 1
    sleep 10
    db -header -column "select decision_id, from_state, to_state, reason_code from summoning_decisions where device_id='$phone_id' and decision_id>$BASELINE order by decision_id" | tee "$EVIDENCE/summoning-$1.txt"
    adb logcat -d -s HeemVibration >"$EVIDENCE/logcat-heemvibration-$1.txt"
    adb shell dumpsys vibrator_manager >"$EVIDENCE/dumpsys-vibrator-$1.txt"
    return 0
  fi
  ATTEMPT_START=""
  return 1
}
vibration_proof() {
  : >"$CLAUSES"
  local calls_0 notification_0 listening_0 tones_0 beeps_0 plays_0 aapt raw
  SCREEN_H="$(adb shell wm size | tr -d '\r' | grep -oE '[0-9]+x[0-9]+$' | tail -n 1 | cut -dx -f2)"
  adb shell input keyevent KEYCODE_WAKEUP
  # Android's notification cooldown lowers and mutes sounds for two minutes
  # after a boot and when several arrive close together: off for the proof.
  adb shell settings put system notification_cooldown_enabled 0
  adb shell cmd vibrator_manager list | tr -d '\r' | tee "$EVIDENCE/vibrator-list.txt"
  adb shell dumpsys vibrator_manager >"$EVIDENCE/dumpsys-vibrator-before.txt"
  clause "00 the phone has a vibrator" "$([ -n "$(grep -E '^[0-9]+' "$EVIDENCE/vibrator-list.txt")" ] && echo ok || echo failed)"
  # The two sounds in the APK are the shared WAVs, byte for byte: a release
  # build that shrinks resources would leave an empty file.
  aapt="$(ls "${ANDROID_HOME:-/nonexistent}"/build-tools/*/aapt2 2>/dev/null | tail -n 1 || true)"
  if [ -n "$aapt" ]; then
    "$aapt" dump resources "$APK" | grep -A2 -E 'resource 0x[0-9a-f]+ raw/(notification|listening)' | tee "$EVIDENCE/apk-raw-sounds.txt" || true
    for raw in notification listening; do
      file="$(grep -A2 "raw/$raw" "$EVIDENCE/apk-raw-sounds.txt" | grep -oE '\(file\) [^ ]+' | head -n 1 | cut -d' ' -f2 || true)"
      clause "00 $raw.wav in the APK is the shared sound" "$([ -n "$file" ] && unzip -p "$APK" "$file" | cmp -s - "$REPO/packages/assets/sounds/$raw.wav" && echo ok || echo "failed (${file:-not in the APK})")"
    done
  else
    clause "00 the sounds in the APK" "not checked (no aapt2)"
  fi
  skip_voice_step
  ensure_app
  sleep 3

  say "01 the default (off): a notification does not vibrate, and sounds through the channel"
  send_notification "Vibration proof default"
  shot 01-default-notification
  clause "01 the notification is on the phone" ok
  same_clause "01 default: no vibration by the app in dumpsys" "$(($(vibrator_calls) - calls_0))" 0
  same_clause "01 default: no HeemVibration line" "$(($(vibration_lines notification) - notification_0))" 0
  adb shell dumpsys notification --noredact | tr -d '\r' | grep -m1 "NotificationChannel{mId='notifications_sound'" | tee "$EVIDENCE/channel-notifications-sound.txt" || true
  clause "01 the channel has the app's own sound and no vibration" "$(grep -q "mSound=android.resource://app.heem.client/" "$EVIDENCE/channel-notifications-sound.txt" && grep -q 'mVibrationEnabled=false' "$EVIDENCE/channel-notifications-sound.txt" && echo ok || echo failed)"
  adb logcat -b events -d | grep notification_alert | grep app.heem.client >"$EVIDENCE/events-notification-alert-01.txt" || true
  adb logcat -d | grep RingtonePlayer >"$EVIDENCE/logcat-ringtoneplayer-01.txt" || true
  same_clause "01 Android played the sound of the notification (beep in the event log)" "$(($(alert_beeps) - beeps_0))" 1
  same_clause "01 the player was given the app's own sound file" "$(($(own_sound_plays) - plays_0))" 1

  say "02 On, by the row: a notification vibrates once"
  if choose_vibration On on; then
    wait_for 20 "vibration saved" '[ "$(vibration_setting)" = on ]' || true
    db -header -column "select device_id, vibration from device_settings" | tee "$EVIDENCE/db-vibration-on.txt"
    same_clause "02 the row saved on in the server" "$(vibration_setting)" on
    ensure_app
    send_notification "Vibration proof on"
    adb shell dumpsys vibrator_manager >"$EVIDENCE/dumpsys-vibrator-on.txt"
    adb logcat -d -s HeemVibration >"$EVIDENCE/logcat-heemvibration-on.txt"
    same_clause "02 On: one vibration by the app in dumpsys" "$(($(vibrator_calls) - calls_0))" 1
    same_clause "02 On: one HeemVibration line" "$(($(vibration_lines notification) - notification_0))" 1
  else
    clause "02 choose On in the row" failed
  fi

  say "03 Off, by the row: no vibration again"
  if choose_vibration Off off; then
    wait_for 20 "vibration saved" '[ "$(vibration_setting)" = off ]' || true
    same_clause "03 the row saved off in the server" "$(vibration_setting)" off
    ensure_app
    send_notification "Vibration proof off"
    same_clause "03 Off: no vibration by the app in dumpsys" "$(($(vibrator_calls) - calls_0))" 0
    same_clause "03 Off: no HeemVibration line" "$(($(vibration_lines notification) - notification_0))" 0
  else
    clause "03 choose Off in the row" failed
  fi

  say "04 Off in a conversation: a notification outside a conversation vibrates once"
  if choose_vibration "Off in a conversation" off-in-conversation; then
    wait_for 20 "vibration saved" '[ "$(vibration_setting)" = off_in_conversation ]' || true
    same_clause "04 the row saved off_in_conversation in the server" "$(vibration_setting)" off_in_conversation
    ensure_app
    send_notification "Vibration proof outside"
    same_clause "04 outside a conversation: one vibration by the app in dumpsys" "$(($(vibrator_calls) - calls_0))" 1
    same_clause "04 outside a conversation: one HeemVibration line" "$(($(vibration_lines notification) - notification_0))" 1

    say "05 Off in a conversation: nothing vibrates in a conversation"
    if spoken_request in-conversation; then
      clause "05 a spoken request was heard and its notification is on the phone (attempt $attempt)" ok
      same_clause "05 in a conversation: no vibration by the app in dumpsys" "$(($(vibrator_calls) - calls_0))" 0
      same_clause "05 in a conversation: no HeemVibration line for the notification" "$(($(vibration_lines notification) - notification_0))" 0
      same_clause "05 in a conversation: no HeemVibration line for listening" "$(($(vibration_lines listening) - listening_0))" 0
      same_clause "05 sounds of a conversation off: no listening tone" "$(($(tone_players) - tones_0))" 0
    else
      clause "05 a spoken request in a conversation" failed
    fi
  else
    clause "04 choose Off in a conversation in the row" failed
  fi

  say "06 On, and sounds of a conversation on: an assistant that starts to listen vibrates, and the tone plays"
  if choose_vibration On on-again && conversation_sounds_on; then
    wait_for 20 "the settings saved" '[ "$(vibration_setting)" = on ]' || true
    db -header -column "select device_id, vibration, conversation_sounds, other_sounds from device_settings" | tee "$EVIDENCE/db-listening.txt"
    same_clause "06 the row saved on in the server" "$(vibration_setting)" on
    same_clause "06 sounds of a conversation saved on in the server" "$(db "select conversation_sounds from device_settings where device_id='$phone_id'")" 1
    if spoken_request listening; then
      adb shell dumpsys audio | tr -d '\r' | grep -E 'package:app\.heem\.client' >"$EVIDENCE/dumpsys-audio-players.txt" || true
      adb logcat -d -s HeemListeningTone >"$EVIDENCE/logcat-heemlisteningtone.txt" || true
      clause "06 a spoken request was heard and its notification is on the phone (attempt $attempt)" ok
      same_clause "06 listening: one HeemVibration line" "$(($(vibration_lines listening) - listening_0))" 1
      same_clause "06 the notification in the conversation: one HeemVibration line" "$(($(vibration_lines notification) - notification_0))" 1
      same_clause "06 two vibrations by the app in dumpsys" "$(($(vibrator_calls) - calls_0))" 2
      same_clause "06 the listening tone: one player of the app" "$(($(tone_players) - tones_0))" 1
      clause "06 the listening tone did not fail" "$(grep -q 'did not play' "$EVIDENCE/logcat-heemlisteningtone.txt" && echo failed || echo ok)"
    else
      clause "06 a spoken request with On" failed
    fi
  else
    clause "06 choose On and sounds of a conversation" failed
  fi
  adb shell input keyevent KEYCODE_WAKEUP
  adb shell dumpsys vibrator_manager >"$EVIDENCE/dumpsys-vibrator-after.txt"
  adb logcat -b events -d | grep notification_alert | grep app.heem.client >"$EVIDENCE/events-notification-alert.txt" || true
  adb logcat -d -s HeemVibration >"$EVIDENCE/logcat-heemvibration.txt" || true
  adb logcat -d >"$EVIDENCE/logcat-full.txt" || true
  strip_ansi "$LOG/server.log" >"$EVIDENCE/server.log" || true
  cp "$LOG/stub-ollama.log" "$EVIDENCE/stub-ollama.log" || true
}

if [ "$SCENARIO" = phone-screens ]; then
  phone_screens
  say "summary"
  tee "$EVIDENCE/summary.txt" <"$CLAUSES"
  echo "evidence: $EVIDENCE"
  if grep -q ': failed' "$CLAUSES"; then
    echo "the phone proof has failed clauses" >&2
    exit 1
  fi
  exit 0
fi

# ---- SCENARIO=phone-feedback: "Report a bug from the apps" on the phone. A bug
# report and a suggestion are filed from the settings, and their rows are read
# from the server's database.
#
# A report notifies every admin, and the test person is one. The app's card
# (title "Feedback", text "Bug report from ..." or "Suggestion from ...") lies
# over the top of the screen for 8 seconds, and its title is also the name of
# the settings group: taps wait until no such card shows.
no_report_card() { # fails when the screen cannot be read
  ui_dump || return 1
  [ -z "$(node_centre '*Bug report from*' any)$(node_centre '*Suggestion from*' any)" ]
}
# The two rows of the group "Feedback", on one look at the screen. Only the rows
# have both: the page of one report has its own title alone. A touchable row may
# read as one button (title and second line together), so the mark is matched
# wherever it stands in a node.
feedback_rows() {
  ui_dump || return 1
  [ -n "$(node_centre 'Report a bug*' any)" ] && [ -n "$(node_centre 'Suggest a feature*' any)" ]
}
rows_with_mark() { feedback_rows && [ -n "$(node_centre '*Waiting to send*' any)" ]; }
rows_without_mark() { feedback_rows && [ -z "$(node_centre '*Waiting to send*' any)" ]; }

file_report() { # kind, row, label of the field, words (%s is a space), sent line
  local kind="$1" left top right bottom at
  if ! wait_for 60 "the report cards to go" no_report_card || ! tap_text "$2*" any || ! wait_for 30 "the page of $2" "has_text '$3*' any"; then
    clause "$2: the page" failed
    return 0
  fi
  shot "$kind-1-page"
  at="$(edit_bounds)"
  if [ -z "$at" ]; then
    clause "$2: the field" failed
    return 0
  fi
  read -r left top right bottom <<<"$at"
  tap $(((left + right) / 2)) $(((top + bottom) / 2))
  sleep 2
  type_text "$4"
  sleep 3
  shot "$kind-2-typed"
  tap_text Send any || true
  if wait_for 60 "the sent line" "has_text '$5' any"; then clause "$2: the sent line" ok; else clause "$2: the sent line" failed; fi
  shot "$kind-3-sent"
  local where="report_key in (select report_key from feedback_reports where report_kind='$kind')"
  db -header -column "select report_kind, words from feedback_reports where report_kind='$kind'; select fact_label, attachment_text from feedback_attachments where $where order by attachment_position" | tee "$EVIDENCE/db-$kind.txt"
  clause "$2: one report at home" "$([ "$(db "select count(*) from feedback_reports where report_kind='$kind'")" = 1 ] && echo ok || echo failed)"
  clause "$2: android and Phone" "$([ "$(db "select count(distinct attachment_text) from feedback_attachments where $where and attachment_kind='fact' and attachment_text in ('android','Phone')")" = 2 ] && echo ok || echo failed)"
  # A note, not a condition: the app keeps only its errors and warnings, so a
  # healthy phone may have logged nothing.
  clause "$2: [app] log lines" "noted: $(db "select count(*) from feedback_attachments where $where and attachment_kind='log_line' and attachment_text like '[app] %'")"
}

bug_count() { db "select count(*) from feedback_reports where report_kind='bug_report'"; }
feedback_group() { # from the app's first screen to the group "Feedback"
  skip_voice_step || true
  open_all_sheet && tap_tile Settings && wait_for 90 "Settings to load" 'has_text "Settings groups" any' && scroll_top && wait_for 60 "the report cards to go" no_report_card && tap_text Feedback any && wait_for 30 "the Feedback group" feedback_rows
}

# Cut off with airplane mode: a bug waits, also after the app is stopped, and
# reaches home once.
waiting_report() {
  local before left top right bottom at seen=no
  before="$(bug_count)"
  adb shell cmd connectivity airplane-mode enable
  sleep 10
  if wait_for 60 "the report cards to go" no_report_card && tap_text "Report a bug*" any && wait_for 30 "the page" "has_text 'What went wrong?*' any" && at="$(edit_bounds)" && [ -n "$at" ]; then
    read -r left top right bottom <<<"$at"
    tap $(((left + right) / 2)) $(((top + bottom) / 2))
    sleep 2
    type_text "No%sconnection%son%sthe%strain."
    sleep 3
    tap_text Send any || true
  fi
  if wait_for 60 "the waiting row" rows_with_mark; then
    seen=yes
    clause "cut off: Waiting to send" ok
  else
    clause "cut off: Waiting to send" failed
  fi
  shot waiting-1-row
  adb shell am force-stop app.heem.client
  ensure_app
  if feedback_group && wait_for 60 "the waiting row" rows_with_mark; then
    seen=yes
    clause "app restarted: still waiting" ok
  else
    clause "app restarted: still waiting" failed
  fi
  shot waiting-2-restarted
  clause "cut off: home has no new report" "$([ "$(bug_count)" = "$before" ] && echo ok || echo failed)"
  adb shell cmd connectivity airplane-mode disable
  # A mark that was never seen cannot go.
  if [ "$seen" = no ]; then
    clause "home back: the mark goes" "failed (the mark was never seen)"
  elif wait_for 180 "the mark to go" rows_without_mark; then
    clause "home back: the mark goes" ok
  else
    clause "home back: the mark goes" failed
  fi
  shot waiting-3-sent
  sleep 5
  clause "home back: exactly one new report" "$([ "$(bug_count)" = "$((before + 1))" ] && echo ok || echo failed)"
}

phone_feedback() {
  : >"$CLAUSES"
  SCREEN_H="$(adb shell wm size | tr -d '\r' | grep -oE '[0-9]+x[0-9]+$' | tail -n 1 | cut -dx -f2)"
  adb shell input keyevent KEYCODE_WAKEUP
  ensure_app
  if ! feedback_group; then
    shot rows
    clause "Settings has the Feedback group" failed
    return 0
  fi
  shot rows
  clause "Settings has the Feedback group" ok
  file_report bug_report "Report a bug" "What went wrong?" "The%stimer%sstays%ssilent." "Bug report sent. An admin looks at it first."
  file_report suggestion "Suggest a feature" "What would you like?" "A%sdarker%snight%stheme." "Suggestion sent. An admin looks at it first."
  waiting_report
  adb logcat -d >"$EVIDENCE/logcat-full.txt" || true
  strip_ansi "$LOG/server.log" >"$EVIDENCE/server.log" || true
}

if [ "$SCENARIO" = phone-feedback ]; then
  phone_feedback
  say "summary"
  tee "$EVIDENCE/summary.txt" <"$CLAUSES"
  echo "evidence: $EVIDENCE"
  if grep -q ': failed' "$CLAUSES"; then
    echo "the phone feedback proof has failed clauses" >&2
    exit 1
  fi
  exit 0
fi

BASELINE=0
# A request_heard of this attempt, after a wake_word_heard of this attempt:
# both newer than the highest decision the phone had before the clip.
fresh_heard_sql() {
  echo "select count(*) from summoning_decisions r where r.device_id='$phone_id' and r.reason_code='request_heard' and r.decision_id>$BASELINE and exists (select 1 from summoning_decisions w where w.device_id=r.device_id and w.reason_code='wake_word_heard' and w.decision_id>$BASELINE and w.decision_id<r.decision_id)"
}
heard() { [ "$(db "$(fresh_heard_sql)")" -ge 1 ]; }

# The emulator's virtual microphone is moody: a microphone that the app opened
# while the keyboard was in use (and sometimes any other) delivers only zeros,
# and the clip is lost. A fresh start of the paired app, which signs in with its
# kept credential, gets a live microphone most of the time. So the proof starts
# the app and plays the clip, and starts over when no
# request was heard (at most 4 times, and says how many it needed).
#
# play_clip_until_heard <label> <restart the app: yes|no>
# yes: restart it in every attempt (the main stage); no: never, so a recovery
# attempt cannot hide a failed in-process recovery behind a restart.
# sets heard_it and attempt; returns 0 when a fresh request was heard.
play_clip_until_heard() {
  local label="$1" restart_app="$2"
  for attempt in 1 2 3 4; do
    ${ATTEMPT_START:-:}
    if [ "$restart_app" = yes ]; then
      say "$label attempt $attempt: restarting the paired app, then the wake clip"
      adb shell input keyevent KEYCODE_WAKEUP
      adb shell am force-stop app.heem.client
      adb shell am start -n app.heem.client/.MainActivity
      sleep 20
    else
      say "$label attempt $attempt: the same process, its app in front, then the wake clip"
    fi
    # A phone hears the wake word while the app is open only (decision 2351):
    # the proof's person has no recorded voice for the other two switches.
    adb shell input keyevent KEYCODE_WAKEUP
    adb shell wm dismiss-keyguard || true
    adb shell am start -n app.heem.client/.MainActivity
    sleep 5
    BASELINE="$(db "select coalesce(max(decision_id),0) from summoning_decisions")"
    rm -f "$PLAY_CLIP"
    NOTIFICATION_TITLE="Heem proof $label attempt $attempt $(date +%s)"
    printf '%s' "$NOTIFICATION_TITLE" >"$TITLE_FILE"
    bun scripts/emulator-inject-audio.ts "$WAKE_CLIP" "$GRPC_PORT" "$PLAY_CLIP" >"$LOG/microphone-$label-$attempt.log" 2>&1 &
    injector=$!
    sleep 2
    heard_it=no
    if ! kill -0 "$injector" 2>/dev/null; then
      echo "the microphone injector failed (see $LOG/microphone-$label-$attempt.log)" >&2
    else
      touch "$PLAY_CLIP"
      if ! wait_for 30 "the clip to be played" '[ ! -e "$PLAY_CLIP" ]'; then
        echo "the injector did not play the clip in $label attempt $attempt" >&2
      elif wait_for 20 "wake_word_heard then request_heard for the phone, after decision $BASELINE" heard; then
        heard_it=yes
      fi
    fi
    if kill -0 "$injector" 2>/dev/null; then
      kill -TERM "$injector" 2>/dev/null || true # a proper end hands the microphone back
    fi
    injector_status=0
    wait "$injector" 2>/dev/null || injector_status=$?
    # The injector ends its request on SIGTERM and exits by the final gRPC
    # status: that status must be 0 whether it ended by itself or was stopped.
    if [ "$injector_status" -ne 0 ]; then
      echo "the microphone injector exited with $injector_status in $label attempt $attempt" >&2
      heard_it=no
    fi
    [ "$heard_it" = yes ] && return 0
  done
  return 1
}

if [ "$SCENARIO" = vibration ]; then
  vibration_proof
  say "summary"
  tee "$EVIDENCE/summary.txt" <"$CLAUSES"
  echo "evidence: $EVIDENCE"
  if grep -q ': failed' "$CLAUSES"; then
    echo "the vibration proof has failed clauses" >&2
    exit 1
  fi
  exit 0
fi

# ---- SCENARIO=service-restart: one relay, with and without the screens. The
# client ports on the server's HTTPS port tell which connections there are.
client_ports() { ss -Htn state established "( sport = :$HTTPS_PORT )" | awk '{print $4}' | sort | paste -sd' '; }
one_connection() { [ "$(client_ports | wc -w)" -eq 1 ]; }
screens_show() { screen_has "Overview"; }
ongoing_says() { # the start of a title
  adb shell dumpsys notification --noredact \
    | awk '/NotificationRecord\(/{keep = ($0 ~ /pkg=app\.heem\.client/)} keep' >"$EVIDENCE/notifications-now.txt"
  grep 'android.title=' "$EVIDENCE/notifications-now.txt" | grep -qF "($1"
}
shade_shot() { # name, [open: leave the shade open]
  adb shell input keyevent KEYCODE_WAKEUP
  adb shell wm dismiss-keyguard || true
  adb shell cmd statusbar expand-notifications
  sleep 3
  shot "$1"
  [ "${2:-}" = open ] || adb shell cmd statusbar collapse
}
same_connection() { # clause name, process id, client ports
  echo "$1: process $(app_pid) (was $2), connections $(client_ports) (was $3)" | tee -a "$EVIDENCE/connections.txt"
  if [ "$(app_pid)" = "$2" ] && [ "$(client_ports)" = "$3" ]; then clause "$1" ok; else clause "$1" failed; fi
}
service_restart_proof() {
  local pid ports old_pid
  clause "closing the app before the sign-in stops everything" "$UNPAIRED"
  skip_voice_step || true
  wait_for 60 "one connection" one_connection || return 1
  pid="$(app_pid)"
  ports="$(client_ports)"

  close_screens || { clause "the screens close" failed; return 1; }
  sleep 5
  same_connection "closing the screens keeps the process and its connection" "$pid" "$ports"
  adb shell am start -n app.heem.client/.MainActivity
  if wait_for 60 "the screens again" screens_show; then clause "the screens open again" ok; else clause "the screens open again" failed; fi
  sleep 5
  same_connection "screens opened again use the same connection" "$pid" "$ports"
  shot 02-opened-again

  close_screens || return 1
  old_pid="$pid"
  adb logcat -c
  adb shell run-as app.heem.client kill -9 "$old_pid"
  wait_for 30 "the old connection to end" '[ "$(client_ports)" != "$ports" ]' || true
  if wait_for 120 "a new process with a connection" '[ -n "$(app_pid)" ] && [ "$(app_pid)" != "'"$old_pid"'" ] && one_connection' && no_screens; then
    clause "the service comes back without the screens and connects" ok
  else
    clause "the service comes back without the screens and connects" failed
  fi
  adb shell dumpsys activity services app.heem.client >"$EVIDENCE/service-after-restart.txt"
  adb logcat -d | grep -E 'HeemVoice|ActivityManager.*heem|ForegroundService' >"$EVIDENCE/logcat-restart.txt" || true
  pid="$(app_pid)"
  ports="$(client_ports)"
  echo "after the restart: process $pid, connections $ports" | tee -a "$EVIDENCE/connections.txt"

  if wait_for 30 "the closed microphone" 'ongoing_says "Connected, not listening"'; then
    clause "the restarted service does not listen without the screens" ok
  else
    clause "the restarted service does not listen without the screens" failed
  fi
  adb shell input keyevent KEYCODE_WAKEUP
  adb shell wm dismiss-keyguard || true
  adb shell am start -n app.heem.client/.MainActivity
  if wait_for 60 "the screens on the running relay" screens_show; then clause "the screens open on the running relay" ok; else clause "the screens open on the running relay" failed; fi
  sleep 5
  same_connection "the screens use the connection of the service" "$pid" "$ports"
  shot 03-opened-after-restart
  if play_clip_until_heard restarted no; then
    clause "the restarted process hears the wake word with the app open" ok
  else
    clause "the restarted process hears the wake word with the app open" failed
  fi

  # The recorder dies: Android's audio server is away for 30 seconds, which
  # needs an emulator image with root. A shorter absence is repaired inside
  # Android. The app stays open, or the microphone is not in use.
  adb root >/dev/null
  adb wait-for-device
  adb logcat -c
  adb shell setprop ctl.stop audioserver
  sleep 30
  adb shell setprop ctl.start audioserver
  if wait_for 60 "the microphone to work again" 'adb logcat -d -s HeemVoice >"$EVIDENCE/logcat-microphone-fails.txt" && grep -q "trying again in" "$EVIDENCE/logcat-microphone-fails.txt" && grep -q "the microphone works again" "$EVIDENCE/logcat-microphone-fails.txt"'; then
    clause "a microphone that fails is opened again" ok
  else
    clause "a microphone that fails is opened again" failed
  fi
  # Android gives the app silence instead of an error, as during a call.
  adb shell cmd appops set --uid app.heem.client RECORD_AUDIO deny
  if wait_for 60 "the notification to say that the microphone hears nothing" 'ongoing_says "The microphone is not available"'; then
    clause "silence from Android is said" ok
  else
    clause "silence from Android is said" failed
  fi
  shade_shot 04-microphone-silent
  adb shell cmd appops set --uid app.heem.client RECORD_AUDIO foreground
  if wait_for 60 "Listening after the silence" 'ongoing_says "Listening"'; then
    clause "after the silence it listens again" ok
  else
    clause "after the silence it listens again" failed
  fi
  same_connection "a failing microphone keeps the connection" "$pid" "$ports"

  # The permission is taken away: Android ends the process, and makes the
  # service again, which holds the connection without a microphone.
  close_screens || return 1
  adb logcat -c
  old_pid="$pid"
  adb shell pm revoke app.heem.client android.permission.RECORD_AUDIO
  if wait_for 120 "the service without a microphone" '[ -n "$(app_pid)" ] && [ "$(app_pid)" != "'"$old_pid"'" ] && ongoing_says "Connected, not listening" && one_connection' && no_screens; then
    clause "without a microphone the service says so and keeps a connection" ok
  else
    clause "without a microphone the service says so and keeps a connection" failed
  fi
  adb logcat -d | grep -E 'HeemVoice|ActivityManager.*heem' >"$EVIDENCE/logcat-refused.txt" || true
  pid="$(app_pid)"
  ports="$(client_ports)"
  adb shell pm grant app.heem.client android.permission.RECORD_AUDIO
  shade_shot 05-microphone-refused open
  if tap_text "Connected, not listening" any && wait_for 60 "the screens by the notification" screens_show && wait_for 30 "Listening again" 'ongoing_says "Listening"'; then
    clause "a tap opens the app, which listens again" ok
  else
    clause "a tap opens the app, which listens again" failed
  fi
  adb shell cmd statusbar collapse
  same_connection "listening again keeps the connection" "$pid" "$ports"

  # The relay cannot start without the screens: the device's store cannot be
  # opened. The service stops, and its notification outlives the process.
  close_screens || return 1
  local store=/data/data/app.heem.client/device.sqlite
  adb shell chmod 000 "$store"
  adb shell kill -9 "$(app_pid)"
  if wait_for 60 "the notification of a service that stopped" 'ongoing_says "Heem stopped listening" && nothing_runs'; then
    clause "a service that cannot start says so after its process is gone" ok
  else
    clause "a service that cannot start says so after its process is gone" failed
  fi
  adb shell chmod 600 "$store"
  shade_shot 06-service-stopped open
  if tap_text "Heem stopped listening. Tap to open." any && wait_for 60 "the screens after the stop" screens_show && wait_for 30 "Listening after the stop" 'ongoing_says "Listening"' && wait_for 30 "one connection" one_connection; then
    clause "a tap brings it back" ok
  else
    clause "a tap brings it back" failed
  fi
  adb shell cmd statusbar collapse

  # An admin removes the phone while its screens are closed.
  close_screens || return 1
  bun scripts/proof-second-device.ts "$HTTPS_PORT" "$ADMIN_FILE" revoke "$phone_id"
  if stays_stopped; then clause "a phone removed with its screens closed stops" ok; else clause "a phone removed with its screens closed stops" failed; fi
  adb logcat -d >"$EVIDENCE/logcat-full.txt" || true
}
if [ "$SCENARIO" = service-restart ]; then
  service_restart_proof || clause "the run went to its end" failed
  say "summary"
  tee "$EVIDENCE/summary.txt" <"$CLAUSES"
  echo "evidence: $EVIDENCE"
  if grep -q ': failed' "$CLAUSES"; then exit 1; fi
  exit 0
fi

# ---- SCENARIO=alarms: what rings, and when the microphone is open.
second_device() { bun scripts/proof-second-device.ts "$HTTPS_PORT" "$ADMIN_FILE" "$@"; }
phone_timer() { # label, seconds: rings on the phone
  second_device timer "$1" "$(($2 * 1000))" "$phone_id" | tee -a "$EVIDENCE/timers.txt" >/dev/null
}
# Android plays the app's alarm sound now, and does not mute it.
alarm_players() {
  adb shell dumpsys audio | tr -d '\r' | grep -E 'AudioPlaybackConfiguration .*usage=USAGE_ALARM' || true
}
alarm_sounds() { alarm_players | grep -q 'state:started' && ! alarm_players | grep 'state:started' | grep -qE 'mutedState:[^ ]*(opControlAudio|appOps|streamMute|streamVolume)'; }
rings() { adb shell dumpsys activity services app.heem.client | grep -q 'ServiceRecord.*AlarmService'; }
quiet() { ! rings; }
alarm_screen() { [[ "$(top_activity)" == *AlarmActivity* ]]; }
waits_on_the_phone() { adb shell dumpsys alarm | grep -q 'app.heem.client/.alarm.AlarmReceiver'; }
# (Not with grep -q: with pipefail, adb's broken pipe would count as "closed".)
recorder_open() { [ -n "$(adb shell dumpsys audio | tr -d '\r' | grep 'pack:app.heem.client.*silenced:false')" ]; }
check() { # clause name, seconds, condition
  if wait_for "$2" "$1" "$3"; then clause "$1" ok; else clause "$1" failed; fi
}
press() { # Stop or Snooze: on the alarm screen, or on the notification
  if alarm_screen; then
    tap_text "$1" any
    return
  fi
  # uiautomator does not see a card over another app, but it sees the shade.
  adb shell cmd statusbar expand-notifications
  sleep 2
  tap_text "$1" any
  adb shell cmd statusbar collapse
}
lock_phone() { adb shell input keyevent KEYCODE_SLEEP; sleep 2; }
unlock_phone() { adb shell input keyevent KEYCODE_WAKEUP; adb shell wm dismiss-keyguard || true; sleep 2; }
ringer() { adb shell cmd audio set-ringer-mode "$1"; }

alarms_proof() {
  : >"$CLAUSES"
  check "the microphone is open while the app is" 30 recorder_open
  adb shell input keyevent KEYCODE_HOME
  check "it closes when the app does" 15 '! recorder_open'
  check "the ongoing notification says so" 10 'ongoing_says "Connected, not listening"'

  ringer SILENT
  lock_phone
  phone_timer "Pasta" 15
  check "a timer waits as an alarm of the system" 10 waits_on_the_phone
  check "it rings on a phone that is silent and locked" 40 'rings && alarm_sounds'
  check "over the lock screen" 10 alarm_screen
  sleep 2
  shot alarm-1-locked
  press Snooze
  check "Snooze ends the ring" 10 quiet
  check "and it waits again" 5 waits_on_the_phone
  phone_timer "Rice" 8
  check "the next one rings" 30 'rings && alarm_sounds'
  press Stop
  check "Stop ends the ring" 10 quiet

  phone_timer "Tea" 10
  check "it rings again" 40 rings
  local tea due
  tea="$(grep -oE 'timer [0-9a-f-]{36}' "$EVIDENCE/timers.txt" | tail -n 1 | cut -d' ' -f2)"
  wait_for 10 "the server to hear of the ring" '[ -n "$(db "select due_at from timer_device_rings where timer_id='"'$tea'"'")" ]' || true
  due="$(db "select due_at from timer_device_rings where timer_id='$tea'")"
  second_device stop "$tea" "$due" >/dev/null || true
  check "a stop on another device ends it here" 15 quiet

  unlock_phone
  phone_timer "In use" 10
  check "it rings while the phone is in use" 40 'rings && alarm_sounds'
  sleep 2
  shot alarm-2-in-use
  press Stop
  check "the notification's Stop ends it" 10 quiet
  ringer NORMAL

  # The two reminders come a minute apart, and the first one stays in the shade.
  # The phone's own cooldown is off: it would count the many alarms before.
  adb shell settings put system notification_cooldown_enabled 0
  adb logcat -b events -c
  local now
  now="$(date +%s%3N)"
  second_device reminder "First" $((now + 60000)) >/dev/null
  second_device reminder "Second" $((now + 120000)) >/dev/null

  phone_timer "Bus" 25
  sleep 5
  adb shell cmd connectivity airplane-mode enable
  adb shell run-as app.heem.client kill -9 "$(app_pid)"
  check "it rings without a connection, after the process was killed" 40 'rings && alarm_sounds'
  press Stop
  check "and stops there" 10 quiet
  adb shell cmd connectivity airplane-mode disable
  check "both reminders sound" 150 '[ "$(alert_beeps)" -ge 2 ]'
  adb logcat -b events -d | grep notification_alert >"$EVIDENCE/notification-alerts.txt" || true
  adb shell dumpsys notification --noredact >"$EVIDENCE/notifications-after-reminders.txt"

  # A restart that nobody unlocks: the store of the app cannot be read yet.
  adb shell locksettings set-pin 1234 >/dev/null
  phone_timer "Restart" 100
  sleep 5
  adb reboot
  sleep 10
  wait_for 120 "Android to be back" '[ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d "\r")" = 1 ]' || true
  check "it rings after a restart, before the first unlock" 120 \
    'adb shell dumpsys user | grep -q RUNNING_LOCKED && rings && alarm_sounds'
  shot alarm-3-before-unlock
  press Stop
  check "and stops there too" 10 quiet
  adb shell locksettings clear --old 1234 >/dev/null || true
}
if [ "$SCENARIO" = alarms ]; then
  alarms_proof || clause "the run went to its end" failed
  say "summary"
  tee "$EVIDENCE/summary.txt" <"$CLAUSES"
  echo "evidence: $EVIDENCE"
  if grep -q ': failed' "$CLAUSES"; then exit 1; fi
  exit 0
fi

play_clip_until_heard main yes || {
  echo "no fresh wake_word_heard -> request_heard in 4 attempts" >&2
  exit 1
}
echo "the wake clip started a request in attempt $attempt" | tee "$EVIDENCE/attempts.txt"
sleep 5

say "evidence"
db -header -column "select decision_id, from_state, to_state, reason_code, reason_text from summoning_decisions where device_id='$phone_id' order by decision_id" \
  | tee "$EVIDENCE/summoning_decisions.txt"
heard # the fresh wake_word_heard -> request_heard of the last attempt is in the table
strip_ansi "$LOG/server.log" >"$EVIDENCE/server.log"
cp "$LOG/stub-ollama.log" "$EVIDENCE/stub-ollama.log"

say "the notification (B)"
# Only the records of the app's own package count (the dumpsys has all apps').
app_notifications() {
  adb shell dumpsys notification --noredact | awk '/NotificationRecord\(/{keep = ($0 ~ /pkg=app\.heem\.client/)} keep'
}
# Not `app_notifications | grep -q`: grep -q ends early, the pipe breaks, and
# pipefail then reports failure although the notification is there.
# Only this attempt's own title counts, not one an earlier attempt posted.
wait_for 30 "the notification '$NOTIFICATION_TITLE' of app.heem.client on the phone" "app_notifications >\"$EVIDENCE/dumpsys-notification.txt\" && grep -qF '$NOTIFICATION_TITLE' \"$EVIDENCE/dumpsys-notification.txt\""
app_notifications >"$EVIDENCE/dumpsys-notification.txt"
grep -qF "$NOTIFICATION_TITLE" "$EVIDENCE/dumpsys-notification.txt"
adb shell input keyevent KEYCODE_WAKEUP
sleep 2
adb shell cmd statusbar expand-notifications
sleep 3
shot 02-notification-shade
adb shell cmd statusbar collapse
adb logcat -d | grep -E 'HeemVoice|app\.heem\.client|NotificationService.*heem' | grep -v 's_gl' | tail -n 200 >"$EVIDENCE/logcat.txt" || true
strip_ansi "$LOG/server.log" >"$EVIDENCE/server.log"
echo "main: ok"

# C. Recovery: the server restarts (same data dir, same ports, same namespace),
# the app's relay reconnects to the stored server by itself (1 s doubling to
# 30 s) and starts a new voice session, and the wake clip is heard again with the
# screen off. Reported apart from the main result, and it needs no fresh start of
# the app: that is what it proves. A failure here does not hide the result above;
# the script's exit code covers both.
established_connections() {
  ss -Htn state established "( sport = :$HTTPS_PORT )" | wc -l
}
# The voice service's ongoing notification must carry <title> (the notification
# is dumped to $EVIDENCE/notification-<name>.txt) and the opened shade is
# photographed to $EVIDENCE/<name>.png. The screen is woken for the photo and
# put to sleep again, as the stage needs it off.
# check_ongoing_title <name> <title>
check_ongoing_title() {
  local name="$1" title="$2"
  app_notifications >"$EVIDENCE/notification-$name.txt"
  if ! grep 'android.title=' "$EVIDENCE/notification-$name.txt" | grep -qF "$title"; then
    echo "the ongoing notification of the voice service does not read '$title' (see $EVIDENCE/notification-$name.txt)" >&2
    return 1
  fi
  adb shell input keyevent KEYCODE_WAKEUP
  sleep 2
  adb shell cmd statusbar expand-notifications
  sleep 3
  adb exec-out screencap -p >"$EVIDENCE/$name.png"
  adb shell cmd statusbar collapse
  adb shell input keyevent KEYCODE_SLEEP
  sleep 3
}
recovery_stage() {
  command -v ss >/dev/null || { echo "ss is missing: cannot see the device connect again" >&2; return 1; }
  adb shell input keyevent KEYCODE_SLEEP
  sleep 3
  say "recovery: restarting the server"
  kill -TERM "$SERVER_PID" 2>/dev/null || true
  wait_for 30 "the server to stop" '! kill -0 "$SERVER_PID"' || kill -9 "$SERVER_PID" 2>/dev/null || true
  # The server stays down until the phone has had no connection for 20 s: the
  # ongoing notification must then say it is trying again.
  local stopped_at=$SECONDS
  sleep $((20 - (SECONDS - stopped_at)))
  check_ongoing_title reconnecting "No connection to the server. Trying again…" || return 1
  # The server log has no line for a device that connects: its connection on the
  # server's own port is what shows the device is back.
  start_server
  wait_for 60 "the restarted server" 'grep -q "HTTPS on" "$LOG/server.log"' || return 1
  wait_for 120 "the device to connect to the restarted server" '[ "$(established_connections)" -ge 1 ]' || return 1
  sleep 5 # the voice session starts on the new connection
  echo "the device is back: $(established_connections) connection(s)" | tee "$EVIDENCE/recovery-connected.txt"
  check_ongoing_title connected "Connected, not listening" || return 1
  play_clip_until_heard recovery no || {
    echo "no fresh wake_word_heard -> request_heard after the server restart" >&2
    return 1
  }
  echo "after the restart the wake clip started a request in attempt $attempt" | tee "$EVIDENCE/recovery-attempts.txt"
}
RECOVERY=failed
if recovery_stage; then RECOVERY=ok; fi
strip_ansi "$LOG/server.log" >"$EVIDENCE/server-after-restart.log" || true
db -header -column "select decision_id, from_state, to_state, reason_code, reason_text from summoning_decisions where device_id='$phone_id' order by decision_id" \
  | tee "$EVIDENCE/summoning_decisions-after-recovery.txt"

# D. Idle (optional: IDLE_CHECK=1, after recovery). The paired phone sits with the
# screen off for IDLE_SECONDS (default 120), the server up and no clip. The same
# TCP connection must stay up (the same client port on the server's HTTPS port at
# the start, the middle and the end), the server log must get no new line, the app's
# own log (HeemVoice, apart from the emulator's microphone watchdog) no new line,
# and then the wake clip must start a fresh request.
idle_snapshot() { # label
  { echo "== $1 $(date +%T)"; ss -tnp state established "( sport = :$HTTPS_PORT )"; } >>"$EVIDENCE/idle-connections.txt"
}
idle_client_ports() { # the client side of every established connection
  ss -Htn state established "( sport = :$HTTPS_PORT )" | awk '{print $4}' | sort
}
idle_app_log() {
  adb logcat -d -s HeemVoice | grep -v 'only zeros' | grep -v '^---' || true
}
idle_stage() {
  local seconds="${IDLE_SECONDS:-120}" half
  half=$((seconds / 2))
  adb shell input keyevent KEYCODE_SLEEP
  sleep 20 # the last request is spoken and finished
  adb shell dumpsys power | grep 'mWakefulness=' | tee "$EVIDENCE/screen-state-idle.txt"
  grep -q 'mWakefulness=Asleep' "$EVIDENCE/screen-state-idle.txt" || { echo "the screen is not off in the idle stage" >&2; return 1; }
  : >"$EVIDENCE/idle-connections.txt"
  local server_lines app_log ports_start ports_half ports_end
  server_lines="$(wc -l <"$LOG/server.log")"
  app_log="$(idle_app_log)"
  ports_start="$(idle_client_ports)"
  idle_snapshot "start (0 s)"
  sleep "$half"
  ports_half="$(idle_client_ports)"
  idle_snapshot "middle ($half s)"
  sleep "$((seconds - half))"
  ports_end="$(idle_client_ports)"
  idle_snapshot "end ($seconds s)"
  {
    echo "client ports at 0 s:   $(echo $ports_start)"
    echo "client ports at $half s:  $(echo $ports_half)"
    echo "client ports at $seconds s: $(echo $ports_end)"
  } | tee "$EVIDENCE/idle-ports.txt"
  [ -n "$ports_start" ] && [ "$(wc -l <<<"$ports_start")" -eq 1 ] || { echo "idle: not exactly one connection at the start" >&2; return 1; }
  [ "$ports_start" = "$ports_half" ] && [ "$ports_start" = "$ports_end" ] || { echo "idle: the connection changed" >&2; return 1; }
  [ "$(wc -l <"$LOG/server.log")" = "$server_lines" ] || { echo "idle: the server log got new lines" >&2; return 1; }
  [ "$(idle_app_log)" = "$app_log" ] || { echo "idle: the app's log got new lines" >&2; return 1; }
  echo "idle: same connection, no new server or app log line in $seconds s" | tee "$EVIDENCE/idle-ok.txt"
  play_clip_until_heard idle no || {
    echo "no fresh wake_word_heard -> request_heard after the idle time" >&2
    return 1
  }
  echo "after the idle time the wake clip started a request in attempt $attempt" | tee "$EVIDENCE/idle-attempts.txt"
  idle_app_log >"$EVIDENCE/idle-app-log.txt"
  strip_ansi "$LOG/server.log" >"$EVIDENCE/server-after-idle.log" || true
}
IDLE=skipped
if [ -n "${IDLE_CHECK:-}" ]; then
  IDLE=failed
  if [ "$RECOVERY" = ok ] && idle_stage; then IDLE=ok; fi
  db -header -column "select decision_id, from_state, to_state, reason_code, reason_text from summoning_decisions where device_id='$phone_id' order by decision_id" \
    | tee "$EVIDENCE/summoning_decisions-after-idle.txt"
fi

adb logcat -d >"$EVIDENCE/logcat-full.txt" || true

say "done: evidence in $EVIDENCE"
echo "main: ok"
echo "recovery: $RECOVERY"
echo "idle: $IDLE"
[ "$RECOVERY" = ok ] && [ "$IDLE" != failed ]
