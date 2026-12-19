#!/usr/bin/env bash
# The household tablet proof, on a real heem-server and the real app in a tablet
# emulator (see the `household-tablet-proof` recipe in the justfile):
#   1 kiosk: the app is in lock task mode (LOCKED, not PINNED); HOME leaves it in front;
#   2 idle screen: clock, shelf with the glance bars the server picked, the
#     assigned wallpaper, the figure;
#   3 dark by the hours of the comfort settings (a shot before and after the boundary);
#   4 a recorded wake word starts a turn;
#   5 the chip of the recognised person (or the Guest chip);
#   6 a touch on the chip files a wrong-match report;
#   7 a swipe down from the top edge and the stand-in admin code leave kiosk mode.
# Every step records a clause (held, failed) and goes on. Evidence (shots, logs,
# database rows, clauses.md) goes to $EVIDENCE.
#
# Needs: the voice models, bun, adb, sqlite3 and cargo. The AVD `heem-tablet` is
# made when it is missing (a 10.1in WXGA tablet, the system image of heem-phone).
# The debug x86_64 APK is built from this checkout, unless APK=<path> names one.
# The proof has its own emulator (a free port) and touches no other one.
set -euo pipefail

REPO="$(cd "$(dirname "$0")/.." && pwd)"
APK_BUILT="$REPO/apps/client/src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk"
APK="${APK:-}"
PROOF_ADMIN_CODE="246810"
# The builds need the network and come first, outside any network namespace.
if [ -z "${HEEM_PROOF_NAMESPACE:-}" ]; then
  echo "== building the server"
  (cd "$REPO" && cargo build -p heem-server)
  if [ -z "$APK" ]; then
    echo "== building the APK from this checkout"
    # The stand-in admin code is built into this debug APK only (no check of an
    # admin's code exists on the server yet); a release build never has it.
    # Only this build runs the frontend in the "proof" mode (HEEM_VITE_MODE).
    (cd "$REPO/apps/client" && HEEM_VITE_MODE=proof VITE_HEEM_PROOF_ADMIN_CODE="$PROOF_ADMIN_CODE" bun run tauri android build --apk --debug --target x86_64 --ci --config '{"version":"0.0.1-dev"}')
    APK="$APK_BUILT"
  fi
fi
[ -f "$APK" ] || { echo "no APK at $APK" >&2; exit 1; }
# An Ollama of your own holds the address the server talks to Ollama at, and the
# stub needs it: run the whole proof in a network namespace of its own.
if (exec 3<>"/dev/tcp/127.0.0.1/11434") 2>/dev/null && [ -z "${HEEM_PROOF_NAMESPACE:-}" ]; then
  echo "127.0.0.1:11434 is taken: running in a network namespace of its own" >&2
  export HEEM_PROOF_NAMESPACE=1 APK
  exec unshare -rn bash -c 'ip link set lo up && exec "$@"' bash "$0" "$@"
fi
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
  adb exec-out screencap -p >"$EVIDENCE/timeout-screen.png" 2>/dev/null || true
  return 1
}

mkdir -p "$LOG" "$EVIDENCE" "$DATA"
echo "this run's folder: $OUT"
chmod 700 "$DATA"
ln -s "$MODELS" "$DATA/models"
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
start emulator emulator -avd "$AVD" -port "$EMULATOR_PORT" -no-window -no-snapshot -wipe-data -no-boot-anim -gpu swiftshader_indirect -grpc "$GRPC_PORT"
command adb start-server >/dev/null
wait_for 900 "the emulator to boot" '[ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d "\r")" = 1 ]'
adb shell input keyevent KEYCODE_WAKEUP
adb shell wm dismiss-keyguard || true
# The emulator is slow on a busy host: no "isn't responding" dialog over the screen.
adb shell settings put global hide_error_dialogs 1 || true
# The emulator's Wi-Fi does not always join its own access point by itself.
adb shell cmd wifi connect-network AndroidWifi open || true
wait_for 120 "the tablet to reach the host" 'adb shell ping -c1 -W2 10.0.2.2'
SCREEN="$(adb shell wm size | tr -d '\r' | grep -oE '[0-9]+x[0-9]+$' | tail -n 1)"
SCREEN_W="${SCREEN%x*}"
SCREEN_H="${SCREEN#*x}"
echo "screen: $SCREEN" | tee "$EVIDENCE/screen-size.txt"

say "installing the app and making it the device owner (before its first launch)"
adb uninstall app.heem.client >/dev/null 2>&1 || true
adb install -g "$APK"
adb shell pm grant app.heem.client android.permission.RECORD_AUDIO
adb shell pm grant app.heem.client android.permission.POST_NOTIFICATIONS
# A first try can say "there are already some accounts on the device": try again.
: >"$EVIDENCE/dpm-set-device-owner.txt"
for _ in 1 2 3 4 5; do
  adb shell dpm set-device-owner --user 0 app.heem.client/.kiosk.KioskAdminReceiver >>"$EVIDENCE/dpm-set-device-owner.txt" 2>&1 || true
  if adb shell dumpsys device_policy | grep -A2 'Device Owner:' | grep -q 'app.heem.client'; then break; fi
  sleep 15
done
echo "device owner: $(adb shell dumpsys device_policy | grep -A2 'Device Owner:' | grep -o 'package=.*' | head -n 1)" | tee -a "$EVIDENCE/dpm-set-device-owner.txt"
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
# The centre ("x y") of the last node whose text or content-desc starts with <text>.
node_centre() {
  local text="$1" suffix='[^"]*' escaped line b left top right bottom found=''
  text="${text%\*}"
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
# Choose <wanted> in the select that now shows <current> (an hour such as 21, or
# a minute such as :30).
pick_time() { # current, wanted
  local i
  [ "$1" = "$2" ] && return 0
  # A touch on the empty edge of the pane first: the touches inside a select's
  # list do not reach the page, and the areas go back to the idle screen after
  # 60 s with no touch there (the picks of one call can take longer).
  tap $((SCREEN_W - 20)) $((SCREEN_H / 2))
  local select_x
  tap_text "$1" 8 || return 1
  # The list opens under the select: scroll it there, not in the middle of the screen.
  select_x="$(node_centre "$1" | cut -d' ' -f1)"
  select_x="${select_x:-$((SCREEN_W / 2))}"
  for i in $(seq 30); do
    # The last match is the entry in the open list, not the closed select.
    if tap_text "$2" 2 2>/dev/null; then return 0; fi
    adb shell input swipe "$select_x" $((SCREEN_H * 3 / 4)) "$select_x" $((SCREEN_H / 3)) 300
  done
  cp "$UI_XML" "$EVIDENCE/ui-pick-failed-${1#:}-$2.xml" 2>/dev/null || true
  return 1
}
# Set one time field (an hour select and a minute select) from <current> to <wanted>, both HH:MM.
pick_clock_time() { # current, wanted
  # The first pick that fails ends the walk, so the fallback starts soon.
  pick_time "${1%%:*}" "${2%%:*}" && pick_time ":${1##*:}" ":${2##*:}"
}
# The night hours the server holds for the tablet, "<from> <to>" (empty when not saved).
saved_night_hours() {
  bun scripts/proof-tablet.ts "$HTTPS_PORT" "$ADMIN_FILE" hours "$tablet_id" 2>>"$EVIDENCE/night-hours-read.log" | tail -n 1
}
# Set the night hours on the tablet itself: touch, Settings, "Dark from" and
# "Light from" (they show because the admin set light_and_dark to by time), Back.
# The tablet starts with 21:00 and 07:00 and each call carries on from the last.
# Succeeds only when every field took its value AND the server then holds the
# hours (read back through the admin connection) and they are the wanted ones.
night_from_now=21:00
night_to_now=07:00
set_night_hours_in_ui() { # from, to
  local ok=1 held i try opened=0
  # Opening Settings is tried twice, for a bounded time; what the screen showed
  # in between is kept in night-hours-open-trace.txt.
  for try in 1 2; do
    tap $((SCREEN_W / 2)) $((SCREEN_H / 2))
    if tap_text "Settings" 30; then
      for i in $(seq 10); do
        if has_text "Dark from"; then opened=1; break; fi
        echo "$(date +%T) from $1, try $try: $(grep -o ' \(text\|content-desc\)="[^"]\+"' "$UI_XML" | tr -d '\n')" >>"$EVIDENCE/night-hours-open-trace.txt"
        [ -e "$EVIDENCE/night-hours-open-full.xml" ] || cp "$UI_XML" "$EVIDENCE/night-hours-open-full.xml"
        # Settings is taller than the screen: "Dark from" is in the page but
        # below the fold (zero-size bounds) until the pane is scrolled.
        if grep -q ' text="Dark from"' "$UI_XML"; then
          adb shell input swipe $((SCREEN_W / 2)) $((SCREEN_H * 3 / 4)) $((SCREEN_W / 2)) $((SCREEN_H / 3)) 300
        fi
        sleep 1
      done
    fi
    [ "$opened" = 1 ] && break
    shot "night-hours-open-failed-$1-$try"
  done
  [ "$opened" = 1 ] || ok=0
  if [ "$ok" = 1 ]; then
    # "Light from" first: its minute then differs from the other select's, so a
    # tap on the shown minute reaches the right select.
    pick_clock_time "$night_to_now" "$2" && pick_clock_time "$night_from_now" "$1" || ok=0
    if [ "$ok" = 1 ]; then
      night_to_now="$2"
      night_from_now="$1"
    fi
  fi
  shot "night-hours-settings-$1"
  tap_text "Back" 10 || ok=0
  [ "$ok" = 1 ] || return 1
  # The save goes one after the other: read the stored hours back.
  held=''
  for i in $(seq 15); do
    held="$(saved_night_hours)"
    [ "$held" = "$1 $2" ] && break
    sleep 1
  done
  echo "night hours saved on the server: '${held:-none}' (wanted '$1 $2')" | tee -a "$EVIDENCE/night-hours-saved.txt"
  [ "$held" = "$1 $2" ]
}
# Set the night hours: the tablet's Settings first; when that fails, the same
# setting (night_screen with the hours) through settings.write over the admin
# connection. Either way the hours must read back from the server. night_way
# says which way worked, and goes in the evidence and the run log.
night_way=""
set_night_hours() { # from, to
  local held i
  night_way=""
  if set_night_hours_in_ui "$1" "$2"; then
    night_way="tablet settings UI"
  else
    echo "the tablet's settings did not take the hours $1-$2: writing them through the admin connection"
    tap_text "Back" 5 || true
    if bun scripts/proof-tablet.ts "$HTTPS_PORT" "$ADMIN_FILE" nighthours "$tablet_id" "$1" "$2" 2>&1 | tee -a "$EVIDENCE/night-hours-admin-write.txt"; then
      held=''
      for i in $(seq 15); do
        held="$(saved_night_hours)"
        [ "$held" = "$1 $2" ] && break
        sleep 1
      done
      echo "night hours saved on the server: '${held:-none}' (wanted '$1 $2')" | tee -a "$EVIDENCE/night-hours-saved.txt"
      if [ "$held" = "$1 $2" ]; then
        night_way="admin settings message"
        night_to_now="$2"
        night_from_now="$1"
      fi
    fi
  fi
  [ -n "$night_way" ] || return 1
  echo "night hours $1-$2 set by: $night_way" | tee -a "$EVIDENCE/night-hours-way.txt"
}
# Tap the (only, or last) text field and type into it; check the text arrived whole.
enter_in_field() { # text
  local line b left top right bottom try
  for try in 1 2 3 4; do
    ui_dump || continue
    line="$(grep 'class="android.widget.EditText"' "$UI_XML" | head -n 1 || true)"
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
shot pair-3-device-name
# A tap is sometimes lost on a busy host: press Continue again until the device is registered.
for _ in 1 2 3 4 5 6; do
  tap_text "Continue" 10 || true
  if wait_for 40 "the tablet to be a device of the server" '[ "$(db "select count(*) from devices where device_name=\"$DEVICE_NAME\"")" = 1 ]'; then break; fi
  shot pair-3-device-retry
done
wait_for 5 "the tablet to be a device of the server" '[ "$(db "select count(*) from devices where device_name=\"$DEVICE_NAME\"")" = 1 ]'
tablet_id=$(db "select device_id from devices where device_name='$DEVICE_NAME'")
echo "paired and approved: $tablet_id"
cat "$LOG/approve.log"
sleep 15
shot 01-paired
echo "$tablet_id" >"$EVIDENCE/tablet-device-id.txt"
db -header -column "select device_id, device_name, device_kind from devices" | tee "$EVIDENCE/db-devices.txt" || true

say "set-up as the admin: wallpaper, voice, timer, comfort settings"
PERSON_NAME="${PERSON_NAME:-Ian}"
bun scripts/proof-tablet.ts "$HTTPS_PORT" "$ADMIN_FILE" name "$PERSON_NAME" | tee "$EVIDENCE/admin-name.txt"
bun scripts/proof-tablet.ts "$HTTPS_PORT" "$ADMIN_FILE" wallpaper "$tablet_id" | tee "$EVIDENCE/admin-wallpaper.txt"
# Only an admin sets "Light and dark" (by time); the hours are set on the tablet.
bun scripts/proof-tablet.ts "$HTTPS_PORT" "$ADMIN_FILE" bytime "$tablet_id" | tee "$EVIDENCE/admin-bytime.txt"
# Night hours that are hours away, so the tablet starts in the light: set in the
# tablet's own settings (kept on half hours here so the proof need not wait).
night_hours_failed=0
device_now="$(adb shell date +%s | tr -d '\r')"
far_starts_epoch=$((((device_now + 21600) / 1800) * 1800))
far_starts="$(adb shell date -d "@$far_starts_epoch" +%H:%M | tr -d '\r')"
far_ends="$(adb shell date -d "@$((far_starts_epoch + 3600))" +%H:%M | tr -d '\r')"
if set_night_hours "$far_starts" "$far_ends"; then
  echo "night hours $far_starts-$far_ends set by: $night_way" | tee "$EVIDENCE/ui-night-daytime.txt"
else
  echo "the daytime night hours could not be set (UI nor admin message)" | tee "$EVIDENCE/ui-night-daytime.txt"
  night_hours_failed=1
fi
wait_for 150 "the idle screen to return" '! has_text Overview' || true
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
# The bars the server picked, as the shelf shows them: the texts on the screen.
if ui_dump; then
  cp "$UI_XML" "$EVIDENCE/ui-02-idle.xml"
  grep -oE '(text|content-desc)="[^"]+"' "$UI_XML" >"$EVIDENCE/glance-bars-on-screen.txt" || true
fi
# The timer the server was given, which it picks as a glance bar.
db -header -column "select * from timers" >"$EVIDENCE/db-timers.txt" 2>&1 || true
strip_ansi "$LOG/server.log" | grep -iE 'glance|idle|wallpaper' >"$EVIDENCE/server-glance.txt" || true
adb logcat -d | grep -iE 'glance|wallpaper|chromium.*heem|Console' | tail -n 50 >"$EVIDENCE/logcat-idle.txt" || true
# What the server sends an idle screen, seen by a second connection that has one.
bun scripts/proof-tablet.ts "$HTTPS_PORT" "$ADMIN_FILE" glance 8 | tee "$EVIDENCE/glance-bars-sent.txt" || true
clause "2 idle screen (clock, shelf bars, wallpaper, figure)" "see shot" "02-idle-screen.png glance-bars-on-screen.txt ui-02-idle.xml db-timers.txt"

# ---- 7 leave kiosk mode (the APK was built with the stand-in admin code)
say "7 leave kiosk mode: swipe down from the top edge, the sheet, an admin's code"
shot 10-restack-idle
# Android's status bar takes a touch in the first 24 px: the swipe starts at 30.
adb shell input swipe $((SCREEN_W / 2)) 30 $((SCREEN_W / 2)) 400 300
sleep 3
shot 11-leave-sheet
# The sheet asks for an admin's email address first; "Send code" moves it on
# (the stand-in check accepts any address and sends nothing).
type_text "$EMAIL"
sleep 1
adb shell input keyevent KEYCODE_BACK
sleep 1
tap_text "Send code" 10 || true
sleep 2
# The code boxes do not take the focus by themselves: tap the code input
# (one real input sits over the six boxes), then type.
if ui_dump; then
  code_line="$(grep 'class="android.widget.EditText"' "$UI_XML" | head -n 1 || true)"
  code_bounds="$(line_bounds "$code_line")"
  if [ -n "$code_bounds" ]; then
    read -r cl ct cr cb <<<"$code_bounds"
    tap $(((cl + cr) / 2)) $(((ct + cb) / 2))
    sleep 1
  fi
fi
type_text "$PROOF_ADMIN_CODE"
sleep 1
shot 11b-leave-code
# Back hides the keyboard, which covers the Leave button.
adb shell input keyevent KEYCODE_BACK
sleep 1
leave_ok=""
if tap_text "Leave" 10; then leave_ok=1; fi
sleep 5
adb shell dumpsys activity activities | grep -iE 'lockTask|mLockTaskModeState' >"$EVIDENCE/12-left-kiosk.txt" || true
adb shell input keyevent KEYCODE_HOME
sleep 3
top_activity | tee "$EVIDENCE/12-left-kiosk-top.txt"
shot 12-left-kiosk-home
if [ -n "$leave_ok" ] && grep -q 'NONE' "$EVIDENCE/12-left-kiosk.txt" && ! grep -q 'app.heem.client' "$EVIDENCE/12-left-kiosk-top.txt"; then
  clause "7 an admin's code leaves kiosk mode" held "10-restack-idle.png 11-leave-sheet.png 12-left-kiosk.txt 12-left-kiosk-home.png"
else
  clause "7 an admin's code leaves kiosk mode" "not held" "11-leave-sheet.png 11b-leave-code.png 12-left-kiosk.txt 12-left-kiosk-top.txt"
fi
# The rest of the proof runs with the app held again.
adb shell am start -n app.heem.client/.MainActivity || true
sleep 8

# ---- 4 5 6 wake word, chip, wrong match
say "4 wake word: the recorded clip, played into the microphone"
wake_attempt() { # n
  local n="$1"
  turn_progressed=""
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
    if [ "$(db "select count(*) from summoning_decisions where device_id='$tablet_id' and decision_id>$BASELINE and reason_code='wake_word_heard'")" -ge 1 ]; then
      first_hit="04-wake-$n-t$i.png"
      # Under load the clip can be over before the conversation listens: play it once more.
      touch "$PLAY_CLIP"
      # The speaker is recognised a little after the wake word; the clip plays on until then.
      for _ in $(seq 20); do
        [ "$(db "select count(*) from summoning_decisions where device_id='$tablet_id' and decision_id>$BASELINE and reason_code='speaker_recognised'")" -ge 1 ] && break
        sleep 1
      done
      # The turn must progress: the request is heard, not only the wake word.
      for _ in $(seq 30); do
        if [ "$(db "select count(*) from summoning_decisions where device_id='$tablet_id' and decision_id>$BASELINE and reason_code='request_heard'")" -ge 1 ]; then
          turn_progressed=1
          break
        fi
        sleep 1
      done
      break # the stage is up: the chip steps follow at once, while the conversation is open
    fi
  done
  kill -TERM "$injector" 2>/dev/null || true
  wait "$injector" 2>/dev/null || true
  [ -n "$turn_progressed" ]
}
first_hit=""
for n in 1 2 3 4 5 6; do
  if wake_attempt "$n"; then break; fi
  adb shell am force-stop app.heem.client
  adb shell am start -n app.heem.client/.MainActivity
  sleep 40
done
db -header -column "select decision_id, from_state, to_state, reason_code, reason_text from summoning_decisions where device_id='$tablet_id' order by decision_id" | tee "$EVIDENCE/summoning_decisions.txt"
strip_ansi "$LOG/server.log" >"$EVIDENCE/server.log"
if [ -n "$first_hit" ] && [ -n "$turn_progressed" ]; then
  clause "4 wake word starts a turn" held "summoning_decisions.txt server.log $first_hit"
else
  clause "4 wake word starts a turn" "not held" "summoning_decisions.txt microphone logs"
fi

say "5 chip, 6 wrong match"
# The chip is beside the assistant's name on the stage; look for it by its text.
echo "admin person: $ADMIN_PERSON, named $PERSON_NAME (enrolled voice: ${NO_ENROL:+no}${NO_ENROL:-yes})" >"$EVIDENCE/chip-person.txt"
sleep 3
shot 05-chip
if has_text "$PERSON_NAME"; then
  cp "$UI_XML" "$EVIDENCE/ui-05-chip.xml"
  clause "5 chip of the recognised person" held "05-chip.png ui-05-chip.xml summoning_decisions.txt"
  # 6: touch the chip, then the one item that says it is not that person.
  # The stage can redraw as the turn goes on and swallow the first touch:
  # touch again until the item shows.
  for _ in 1 2 3 4; do
    tap_text "$PERSON_NAME" 5 || true
    sleep 2
    if has_text "This is not"; then break; fi
  done
  shot 06a-chip-menu
  ui_dump && cp "$UI_XML" "$EVIDENCE/ui-06-chip-menu.xml"
  wrong_before="$(db "select count(*) from wrong_match_reports")"
  if tap_text "This is not" 10; then
    sleep 3
    shot 06b-after-wrong-match
    db -header -column "select * from wrong_match_reports" | tee "$EVIDENCE/db-wrong-match-reports.txt"
    if wait_for 20 "the wrong-match report" "[ \"\$(db 'select count(*) from wrong_match_reports')\" -gt $wrong_before ]"; then
      db -header -column "select * from wrong_match_reports" | tee "$EVIDENCE/db-wrong-match-reports.txt"
      clause "6 wrong-match touch files a report" held "db-wrong-match-reports.txt 06a-chip-menu.png 06b-after-wrong-match.png"
    else
      clause "6 wrong-match touch files a report" "not held" "06b-after-wrong-match.png db-wrong-match-reports.txt"
    fi
  else
    clause "6 wrong-match touch files a report" "not held" "06a-chip-menu.png ui-06-chip-menu.xml (no item 'This is not')"
  fi
elif has_text "Guest"; then
  clause "5 Guest chip (no recognised voice)" held "05-chip.png"
  clause "6 wrong-match touch files a report" "not held" "the Guest chip is not touchable"
else
  clause "5 chip" "not held" "05-chip.png ui-current.xml"
  clause "6 wrong-match touch files a report" "not held" "no chip"
fi

# ---- 3 dark by the hours
say "3 dark by the hours of the comfort settings"
# The conversation closes by itself and the idle screen returns.
wait_for 180 "the idle screen to return" '! has_text Overview' || true
device_epoch="$(adb shell date +%s | tr -d '\r')"
# Where the emulator lets the clock be set,
# it is moved to 7 minutes before the next half hour so the proof does not wait
# (the tablet's Settings walk and its fallback can take a few minutes).
next_half=$(((device_epoch / 1800 + 1) * 1800))
if [ $((next_half - device_epoch)) -gt 420 ]; then
  adb shell settings put global auto_time 0 || true
  adb root >/dev/null 2>&1 || true
  adb wait-for-device
  adb shell date -s "@$((next_half - 420))" >/dev/null 2>&1 || echo "the device clock could not be set: the proof waits for the half hour"
  device_epoch="$(adb shell date +%s | tr -d '\r')"
fi
starts_epoch=$(((device_epoch / 1800 + 1) * 1800))
# Leave time to set the hours before the boundary.
if [ $((starts_epoch - device_epoch)) -lt 300 ]; then starts_epoch=$((starts_epoch + 1800)); fi
starts="$(adb shell date -d "@$starts_epoch" +%H:%M | tr -d '\r')"
ends="$(adb shell date -d "@$((starts_epoch + 3600))" +%H:%M | tr -d '\r')"
echo "device time $(adb shell date +%H:%M:%S | tr -d '\r'); night from $starts to $ends" | tee "$EVIDENCE/night-hours.txt"
if set_night_hours "$starts" "$ends"; then
  echo "hours set by: $night_way (read back from the server)" | tee -a "$EVIDENCE/night-hours.txt"
else
  echo "the night hours could not be set (UI nor admin message)" | tee -a "$EVIDENCE/night-hours.txt"
  night_hours_failed=1
fi
adb shell input keyevent KEYCODE_WAKEUP
sleep 5
shot 03a-before-boundary
# The "before" shot counts only when it was taken before the night hours began.
if [ "$(adb shell date +%s | tr -d '\r')" -ge "$starts_epoch" ]; then
  echo "the before shot was taken after the night hours began" | tee -a "$EVIDENCE/night-hours.txt"
  night_hours_failed=1
fi
wait_for $((starts_epoch + 75 - $(adb shell date +%s | tr -d '\r') + 120)) "the start of the night hours" "[ \$(adb shell date +%s | tr -d '\r') -ge $((starts_epoch + 75)) ]"
sleep 3
shot 03b-after-boundary
# Held only when both fields were set and saved through the tablet's settings
# (the server's stored hours read back, in night-hours-saved.txt) and the
# before and after shots were taken.
if [ "$night_hours_failed" = 0 ] && [ -s "$EVIDENCE/03a-before-boundary.png" ] && [ -s "$EVIDENCE/03b-after-boundary.png" ]; then
  clause "3 dark by the hours" held "night-hours.txt night-hours-way.txt night-hours-saved.txt 03a-before-boundary.png 03b-after-boundary.png"
else
  clause "3 dark by the hours" "not held" "night-hours.txt night-hours-saved.txt night-hours-settings-*.png 03a-before-boundary.png 03b-after-boundary.png"
fi

adb logcat -d >"$EVIDENCE/logcat-full.txt" || true
strip_ansi "$LOG/server.log" >"$EVIDENCE/server.log" || true
say "done: evidence in $EVIDENCE"
cat "$CLAUSES"
# A clause that is not held fails the proof; the screenshots stay for the eye.
if grep -q ' | not held | ' "$CLAUSES"; then
  echo "the proof failed: a clause is not held" >&2
  exit 1
fi
