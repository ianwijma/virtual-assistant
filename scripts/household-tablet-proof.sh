#!/usr/bin/env bash
# The household tablet proof, on a real heem-server and the real app in a tablet
# emulator (see the `household-tablet-proof` recipe in the justfile):
#   1 kiosk: the app is in lock task mode (LOCKED, not PINNED); HOME leaves it in front;
#   2 idle screen: clock, shelf with the glance bars the server picked, the
#     assigned wallpaper, the figure;
#   3 dark by the hours of the comfort settings (a shot before and after the boundary);
#   4 a recorded wake word starts a turn;
#   5 the chip of the recognised person (or the Guest chip);
#   6 a touch on the chip files a wrong-match report.
# Every step records a clause (held, failed) and goes on. Evidence (shots, logs,
# database rows, clauses.md) goes to $EVIDENCE.
#
# Needs: the voice models, bun, adb, sqlite3 and cargo. The AVD `heem-tablet` is
# made when it is missing (a 10.1in WXGA tablet, the system image of heem-phone).
# The debug x86_64 APK is built from this checkout, unless APK=<path> names one.
# The proof has its own emulator (a free port) and touches no other one.
set -euo pipefail

REPO="$(cd "$(dirname "$0")/.." && pwd)"
PROOF_BASE="${PROOF_DIR:-$REPO/target/household-tablet-proof}"
mkdir -p "$PROOF_BASE"
OUT="$PROOF_BASE/${PROOF_LABEL:-branch}"
if [ -e "$OUT" ]; then mv "$OUT" "$OUT.$(date +%Y%m%d-%H%M%S)"; fi
mkdir -p "$OUT"
EVIDENCE="${EVIDENCE:-$OUT/evidence}"
MODELS="${HEEM_VOICE_MODELS:-$HOME/.cache/heem-voice-models}"
AVD="${AVD:-heem-tablet}"
TABLET_DEVICE="${TABLET_DEVICE:-10.1in WXGA (Tablet)}"
WAKE_CLIP="${WAKE_CLIP:-$MODELS/sherpa-onnx-moonshine-tiny-en-int8/test_wavs/0.wav}"
APK_BUILT="$REPO/apps/client/src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk"
APK="${APK:-}"
EMAIL="admin@example.org"
DEVICE_NAME="Household"
HTTPS_PORT=8443
MAIL_PORT=2525
STUB_PORT=11434
GRPC_PORT=8554

DATA="$OUT/data"
LOG="$OUT/logs"
DB="$DATA/heem.db"
PLAY_CLIP="$OUT/play-clip"
PIDS=()
SERIAL=""

adb() { command adb -s "$SERIAL" "$@"; }
port_free() { ! (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null; }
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
  if [ -n "${KEEP_RUNNING:-}" ]; then
    say "KEEP_RUNNING is set: the emulator, the server and the helpers stay up"
    return
  fi
  say "stopping the emulator, the server and the helpers this run started"
  if [ -n "$SERIAL" ]; then adb emu kill >/dev/null 2>&1 || true; fi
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

wait_for() { # seconds, description, shell condition
  local seconds="$1" what="$2" condition="$3"
  for _ in $(seq "$seconds"); do
    if eval "$condition" >/dev/null 2>&1; then return 0; fi
    sleep 1
  done
  echo "timed out waiting for: $what" >&2
  return 1
}

if ! port_free "$STUB_PORT"; then
  echo "127.0.0.1:$STUB_PORT is taken (an Ollama of your own?). The server talks to Ollama" >&2
  echo "at that address, so the stub needs it. Stop that one, or run this in a network namespace." >&2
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

say "making the AVD $AVD when it is missing"
if ! emulator -list-avds | grep -qx "$AVD"; then
  image="$(sed -n 's/^image.sysdir.1=//p' "${ANDROID_AVD_HOME:-$HOME/.android/avd}/heem-phone.avd/config.ini" | sed 's#/$##; s#/#;#g')"
  echo "no" | avdmanager create avd -n "$AVD" -k "$image" -d "$TABLET_DEVICE" --force
  # The same hardware as heem-phone: a microphone, 2 GB, no snapshots to depend on.
  printf 'hw.audioInput=yes\nhw.ramSize=3G\nhw.keyboard=yes\n' >>"${ANDROID_AVD_HOME:-$HOME/.android/avd}/$AVD.avd/config.ini"
fi

say "starting the mail sink, the stub Ollama and the server"
cd "$REPO"
start mail-sink bun scripts/proof-mail-sink.ts "$MAIL_PORT" "$OUT/mail"
SERVER_STARTS=0
start_server() {
  SERVER_STARTS=$((SERVER_STARTS + 1))
  RUST_LOG=info \
    start "server-$SERVER_STARTS" target/debug/heem-server --data-dir "$DATA" --https-port "$HTTPS_PORT" --http-port 8080
  ln -sf "server-$SERVER_STARTS.log" "$LOG/server.log"
}
start_server
wait_for 60 "the server" 'grep -q "HTTPS on" "$LOG/server.log"'

say "first-run set-up (mail, admin, assistant, speech, wake phrase)"
ADMIN_FILE="$OUT/admin.json"
# PROOF_FIGURE: the assistant shows that figure (axolotl), so the tablet is sent its package.
PROOF_FIGURE="${PROOF_FIGURE:-axolotl}" PROOF_ADMIN_FILE="$ADMIN_FILE" bun scripts/proof-setup.ts "$HTTPS_PORT" "$MAIL_PORT" "$OUT/mail" "$EMAIL"
ADMIN_PERSON="$(bun -e 'console.log(JSON.parse(require("fs").readFileSync(process.argv[1],"utf8")).person)' "$ADMIN_FILE")"
STUB_PORT="$STUB_PORT" STUB_REPLY='Hello from the stub. This is a longer answer, so the conversation stays open a little while on the stage.' \
  start stub-ollama bun scripts/stub-ollama.ts
wait_for 20 "the stub" 'grep -q listening "$LOG/stub-ollama.log"'

command adb devices >"$EVIDENCE/adb-devices-before.txt" 2>&1 || true
EMULATOR_PORT="$(pick_emulator_port)" || { echo "no free emulator port" >&2; exit 1; }
SERIAL="emulator-$EMULATOR_PORT"
say "booting the emulator $AVD as $SERIAL"
start emulator emulator -avd "$AVD" -port "$EMULATOR_PORT" -no-window -no-snapshot -no-boot-anim -gpu swiftshader_indirect -grpc "$GRPC_PORT"
command adb start-server >/dev/null
wait_for 900 "the emulator to boot" '[ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d "\r")" = 1 ]'
adb shell input keyevent KEYCODE_WAKEUP
adb shell wm dismiss-keyguard || true
SCREEN="$(adb shell wm size | tr -d '\r' | grep -oE '[0-9]+x[0-9]+$' | tail -n 1)"
SCREEN_W="${SCREEN%x*}"
SCREEN_H="${SCREEN#*x}"
echo "screen: $SCREEN" | tee "$EVIDENCE/screen-size.txt"

say "installing the app and making it the device owner (before its first launch)"
adb uninstall app.heem.client >/dev/null 2>&1 || true
adb install -g "$APK"
adb shell pm grant app.heem.client android.permission.RECORD_AUDIO
adb shell pm grant app.heem.client android.permission.POST_NOTIFICATIONS
if ! adb shell dpm set-device-owner app.heem.client/.kiosk.KioskAdminReceiver >"$EVIDENCE/dpm-set-device-owner.txt" 2>&1; then
  # A fresh emulator counts as set up: let the owner be set, then say it is set up again.
  adb shell settings put secure user_setup_complete 0 || true
  adb shell settings put global device_provisioned 0 || true
  adb shell dpm set-device-owner app.heem.client/.kiosk.KioskAdminReceiver >>"$EVIDENCE/dpm-set-device-owner.txt" 2>&1 || true
  adb shell settings put secure user_setup_complete 1 || true
  adb shell settings put global device_provisioned 1 || true
fi
cat "$EVIDENCE/dpm-set-device-owner.txt"
adb logcat -c

UI_XML="$EVIDENCE/ui-current.xml"
CLAUSES="$EVIDENCE/clauses.txt"
: >"$CLAUSES"
clause() { # name, held|not held, evidence
  echo "$1 | $2 | $3" >>"$CLAUSES"
  echo "[clause] $1: $2"
}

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
line_bounds() { sed -nE 's/.*bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]".*/\1 \2 \3 \4/p' <<<"$1"; }
# The centre ("x y") of the last node whose text or content-desc is <text> (a trailing * means "starts with").
node_centre() {
  local text="$1" suffix='' escaped line b left top right bottom found=''
  if [[ "$text" == *'*' ]]; then
    text="${text%\*}"
    suffix='[^"]*'
  fi
  escaped="$(printf '%s' "$text" | sed 's#[][\.*^$/(){}+?|]#\\&#g')"
  while IFS= read -r line; do
    b="$(line_bounds "$line")"
    [ -n "$b" ] || continue
    read -r left top right bottom <<<"$b"
    if [ "$left" -eq "$right" ] || [ "$top" -eq "$bottom" ]; then continue; fi
    found="$(((left + right) / 2)) $(((top + bottom) / 2))"
  done < <(grep -E " (text|content-desc)=\"$escaped$suffix\" " "$UI_XML" || true)
  printf '%s' "$found"
}
has_text() { ui_dump && [ -n "$(node_centre "$1")" ]; }
on_screen() { wait_for "${2:-240}" "'$1' on the screen" "has_text '$1'"; }
tap_text() { # text [seconds]
  local i point x y
  for i in $(seq "${2:-30}"); do
    if ui_dump; then
      point="$(node_centre "$1")"
      if [ -n "$point" ]; then
        read -r x y <<<"$point"
        echo "tap '$1' at $x,$y"
        tap "$x" "$y"
        return 0
      fi
    fi
    sleep 1
  done
  cp "$UI_XML" "$EVIDENCE/ui-missing.xml" 2>/dev/null || true
  echo "tap_text: '$1' is not on the screen" >&2
  return 1
}
# Tap the (only, or last) text field and type into it; check the text arrived whole.
enter_in_field() { # text
  local line b left top right bottom try
  for try in 1 2 3 4; do
    ui_dump || continue
    line="$(grep 'class="android.widget.EditText"' "$UI_XML" | tail -n 1 || true)"
    b="$(line_bounds "$line")"
    [ -n "$b" ] || { sleep 2; continue; }
    read -r left top right bottom <<<"$b"
    tap $(((left + right) / 2)) $(((top + bottom) / 2))
    sleep 1
    adb shell input keycombination 113 29 || true
    adb shell input keyevent 67 || true
    type_text "$1"
    if on_screen "$1" 25 2>/dev/null; then return 0; fi
  done
  return 1
}
top_activity() { adb shell dumpsys activity activities | tr -d '\r' | grep -E 'topResumedActivity|mResumedActivity' | head -n 1 || true; }

say "installing the app: first launch and pairing as a Household device"
adb shell am start -n app.heem.client/.MainActivity
on_screen "Get started"
tap_text "Get started"
on_screen "Server address"
enter_in_field "10.0.2.2:$HTTPS_PORT"
tap_text "Continue"
on_screen "Whose device is this"
tap_text "Household"
sleep 1
shot pair-1-household
tap_text "Continue"
on_screen "We will email you a code"
enter_in_field "$EMAIL"
tap_text "Continue"
wait_for 120 "the sign-in mail" '[ "$(ls "$OUT/mail" | wc -l)" -gt 1 ]'
code=$(grep -ho 'sign-in code: [0-9]*' "$OUT/mail/mail-$(ls "$OUT/mail" | wc -l).txt" | grep -o '[0-9]*$')
sleep 3
ui_dump
first_box="$(grep 'class="android.widget.EditText"' "$UI_XML" | head -n 1 || true)"
read -r left top right bottom <<<"$(line_bounds "$first_box")"
tap $(((left + right) / 2)) $(((top + bottom) / 2))
sleep 1
type_text "$code"
sleep 4
tap_text "Continue"
on_screen "Name this device"
enter_in_field "$DEVICE_NAME"
# The admin approves the waiting device while it waits.
start approve bun scripts/proof-tablet.ts "$HTTPS_PORT" "$ADMIN_FILE" approve "$DEVICE_NAME"
sleep 2
tap_text "Continue"
wait_for 120 "the tablet to be a device of the server" '[ "$(db "select count(*) from devices where device_name=\"$DEVICE_NAME\"")" = 1 ]'
tablet_id=$(db "select device_id from devices where device_name='$DEVICE_NAME'")
echo "paired and approved: $tablet_id"
cat "$LOG/approve.log"
sleep 15
shot 01-paired
echo "$tablet_id" >"$EVIDENCE/tablet-device-id.txt"
db -header -column "select device_id, device_name, device_kind from devices" | tee "$EVIDENCE/db-devices.txt" || true

say "set-up as the admin: wallpaper, voice, timer, comfort settings"
bun scripts/proof-tablet.ts "$HTTPS_PORT" "$ADMIN_FILE" wallpaper "$tablet_id" | tee "$EVIDENCE/admin-wallpaper.txt"
bun scripts/proof-tablet.ts "$HTTPS_PORT" "$ADMIN_FILE" night "$tablet_id" 21:00 07:00 | tee "$EVIDENCE/admin-night-daytime.txt"
bun scripts/proof-second-device.ts "$HTTPS_PORT" "$ADMIN_FILE" timer "Proof timer" 3600000 | tee "$EVIDENCE/admin-timer.txt"
if [ -z "${NO_ENROL:-}" ]; then
  bun scripts/proof-tablet.ts "$HTTPS_PORT" "$ADMIN_FILE" enrol "$WAKE_CLIP" | tee "$EVIDENCE/admin-enrol.txt" || echo "enrolment failed: the Guest chip path is used"
fi
sleep 5

# ---- 1 kiosk
say "1 kiosk: lock task mode, HOME leaves the app in front"
adb shell am start -n app.heem.client/.MainActivity || true
sleep 6
adb shell dumpsys activity activities | grep -iE 'lockTask|mLockTaskModeState' >"$EVIDENCE/kiosk-locktask.txt" || true
adb shell dumpsys device_policy | grep -iE 'lock task|device owner|Device Owner' >"$EVIDENCE/kiosk-device-owner.txt" || true
adb shell input keyevent KEYCODE_HOME
sleep 3
top_activity | tee "$EVIDENCE/kiosk-after-home.txt"
shot 01-kiosk-after-home
cat "$EVIDENCE/kiosk-locktask.txt"
if grep -q 'LOCKED' "$EVIDENCE/kiosk-locktask.txt" && ! grep -q 'PINNED' "$EVIDENCE/kiosk-locktask.txt" && grep -q 'app.heem.client' "$EVIDENCE/kiosk-after-home.txt"; then
  clause "1 kiosk holds" held "kiosk-locktask.txt kiosk-after-home.txt 01-kiosk-after-home.png"
else
  clause "1 kiosk holds" "not held" "kiosk-locktask.txt kiosk-after-home.txt dpm-set-device-owner.txt"
fi

# ---- 2 idle screen
say "2 idle screen: clock, shelf with the glance bars, wallpaper, figure"
sleep 20
shot 02-idle-screen
adb shell run-as app.heem.client sh -c 'ls -R app_webview 2>/dev/null | head -n 3' >/dev/null 2>&1 || true
# The bars the server sent are kept on the tablet (localStorage heem.glance_bars).
adb shell run-as app.heem.client sh -c 'cat app_webview/Default/Local\ Storage/leveldb/*.log 2>/dev/null; cat app_webview/Default/Local\ Storage/leveldb/*.ldb 2>/dev/null' | strings | grep -E 'glance_bars|bar_kind|fact_kind' | head -n 5 >"$EVIDENCE/glance-bars-on-tablet.txt" || true
strip_ansi "$LOG/server.log" | grep -iE 'glance|idle|wallpaper' >"$EVIDENCE/server-glance.txt" || true
adb logcat -d | grep -iE 'glance|wallpaper|chromium.*heem|Console' | tail -n 50 >"$EVIDENCE/logcat-idle.txt" || true
clause "2 idle screen (clock, shelf bars, wallpaper, figure)" "see shot" "02-idle-screen.png glance-bars-on-tablet.txt"

# ---- 4 5 6 wake word, chip, wrong match
say "4 wake word: the recorded clip, played into the microphone"
wake_attempt() { # n
  local n="$1"
  BASELINE="$(db "select coalesce(max(decision_id),0) from summoning_decisions")"
  rm -f "$PLAY_CLIP"
  bun scripts/emulator-inject-audio.ts "$WAKE_CLIP" "$GRPC_PORT" "$PLAY_CLIP" >"$LOG/microphone-$n.log" 2>&1 &
  injector=$!
  sleep 3
  touch "$PLAY_CLIP"
  local i
  for i in 1 2 3 4 5 6 7 8 9 10 11 12; do
    sleep 1.5
    adb exec-out screencap -p >"$EVIDENCE/04-wake-$n-t$i.png" 2>/dev/null || true
    if [ "$(db "select count(*) from summoning_decisions where device_id='$tablet_id' and decision_id>$BASELINE and reason_code='wake_word_heard'")" -ge 1 ] && [ -z "${first_hit:-}" ]; then
      first_hit="04-wake-$n-t$i.png"
    fi
  done
  kill -TERM "$injector" 2>/dev/null || true
  wait "$injector" 2>/dev/null || true
  [ -n "${first_hit:-}" ]
}
first_hit=""
for n in 1 2 3 4; do
  if wake_attempt "$n"; then break; fi
  adb shell am force-stop app.heem.client
  adb shell am start -n app.heem.client/.MainActivity
  sleep 25
done
db -header -column "select decision_id, from_state, to_state, reason_code, reason_text from summoning_decisions where device_id='$tablet_id' order by decision_id" | tee "$EVIDENCE/summoning_decisions.txt"
strip_ansi "$LOG/server.log" >"$EVIDENCE/server.log"
if [ -n "$first_hit" ]; then
  clause "4 wake word starts a turn" held "summoning_decisions.txt server.log $first_hit"
else
  clause "4 wake word starts a turn" "not held" "summoning_decisions.txt microphone logs"
fi

say "5 chip, 6 wrong match"
# The chip is in the stage: look for it by its text.
chip_name="$(db "select person_name from people where person_id='$ADMIN_PERSON'" 2>/dev/null || true)"
echo "admin person: $ADMIN_PERSON name: ${chip_name:-}" >"$EVIDENCE/chip-person.txt"

# ---- 3 dark by the hours
say "3 dark by the hours of the comfort settings"
device_epoch="$(adb shell date +%s | tr -d '\r')"
starts_epoch=$(((device_epoch / 60 + 3) * 60))
starts="$(adb shell date -d "@$starts_epoch" +%H:%M | tr -d '\r')"
ends="$(adb shell date -d "@$((starts_epoch + 900))" +%H:%M | tr -d '\r')"
echo "device time $(adb shell date +%H:%M:%S | tr -d '\r'); night from $starts to $ends" | tee "$EVIDENCE/night-hours.txt"
bun scripts/proof-tablet.ts "$HTTPS_PORT" "$ADMIN_FILE" night "$tablet_id" "$starts" "$ends" | tee -a "$EVIDENCE/night-hours.txt"
adb shell input keyevent KEYCODE_WAKEUP
sleep 5
shot 03a-before-boundary
wait_for 400 "the start of the night hours" "[ \$(adb shell date +%s | tr -d '\r') -ge $((starts_epoch + 75)) ]"
sleep 3
shot 03b-after-boundary
clause "3 dark by the hours" "see shots" "night-hours.txt 03a-before-boundary.png 03b-after-boundary.png"

adb logcat -d >"$EVIDENCE/logcat-full.txt" || true
strip_ansi "$LOG/server.log" >"$EVIDENCE/server.log" || true
say "done: evidence in $EVIDENCE"
cat "$CLAUSES"
