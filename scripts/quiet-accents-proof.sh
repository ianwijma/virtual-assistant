#!/usr/bin/env bash
# The tools of the proof of "Quiet states in the apps" and "Accents of the
# household and a device" on the Android emulator, against a real heem-server.
# One command per step, so a person (or an agent) walks the steps and looks at
# every picture. The steps for the quiet states are in the body of pull request
# 716 ("How to prove it on another machine"); for the accents: Settings, Look,
# Accent on the phone, and `accent household <name>` as the admin.
#
# EMU_GPU=swangle_indirect is needed for the colour ring of "Make your own":
# with the default renderer the emulator stops when the ring is drawn.
#
#   RUN=<name> scripts/quiet-accents-proof.sh <command> [arguments]
#
# RUN names the run's folder under $PROOF_BASE (data, mail, logs, shots), so a
# run with a fresh database is a new RUN.
#
#   mail-start            the sink that catches the sign-in mails
#   server-start          the server, on this run's data folder (again: same data)
#   server-stop           stop the server (home cannot be reached)
#   setup                 first-run set-up: mail, first admin, household
#   emu-start <avd>       boot the emulator, pinned to $EMU_CORES, and wait for it
#   emu-stop              stop the emulator
#   install               install the APK and start the app
#   app-stop | app-start  close the app, open it again
#   shot <name>           a picture of the screen in shots/<name>.png
#   texts                 every text on the screen with its centre
#   has <text>            0 when the text is on the screen (a trailing * : starts with)
#   wait <text> [seconds] wait for the text
#   tap-text <text>       touch the last node with that text
#   tap <x> <y>           touch a point
#   swipe <x1> <y1> <x2> <y2>
#   type <text>           type into the focused field
#   field <text> [n]      touch the n-th text field (default 1) and type into it
#   key <keycode>         a key event (4 is back)
#   code                  the sign-in code of the newest mail
#   db <sql>              a query on the server's database
#   approve <device-name> approve the waiting device of that name (household tablet)
#   accent <...>          scripts/proof-accent.ts on this run's server
#   down                  stop everything this run started
#
# Needs: bun, adb, the emulator, sqlite3, a built target/debug/heem-server and
# the debug APK (see `just android-bindings` for the build line).
set -euo pipefail

REPO="$(cd "$(dirname "$0")/.." && pwd)"
PROOF_BASE="${PROOF_BASE:-/workspace/build-cache/ian/visual-evidence/quiet-accents}"
RUN="${RUN:?set RUN=<name of the run>}"
OUT="$PROOF_BASE/$RUN"
DATA="$OUT/data"
LOG="$OUT/logs"
SHOTS="$OUT/shots"
MAIL="$OUT/mail"
PIDS="$OUT/pids"
DB="$DATA/heem.db"
ADMIN_FILE="$OUT/admin.json"
UI_XML="$OUT/ui-current.xml"
APK="${APK:-$REPO/apps/client/src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk}"
MODELS="${HEEM_VOICE_MODELS:-$HOME/.cache/heem-voice-models}"
EMAIL="${EMAIL:-admin@example.org}"
HTTPS_PORT="${HTTPS_PORT:-8443}"
HTTP_PORT="${HTTP_PORT:-8080}"
MAIL_PORT="${MAIL_PORT:-2525}"
EMULATOR_PORT="${EMULATOR_PORT:-5554}"
SERIAL="emulator-$EMULATOR_PORT"
# The emulator draws in software and takes every core it is given.
EMU_CORES="${EMU_CORES:-16-23}"

mkdir -p "$DATA" "$LOG" "$SHOTS" "$MAIL" "$PIDS"
chmod 700 "$DATA"

adb() { command adb -s "$SERIAL" "$@"; }
port_free() { ! (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null; }

background() { # name, command...: runs detached, its pid in $PIDS/<name>
  local name="$1"
  shift
  setsid nohup "$@" >>"$LOG/$name.log" 2>&1 </dev/null &
  echo "$!" >"$PIDS/$name"
}
stop() { # name
  local pid
  [ -f "$PIDS/$1" ] || return 0
  pid="$(cat "$PIDS/$1")"
  kill "$pid" 2>/dev/null || true
  for _ in $(seq 20); do
    kill -0 "$pid" 2>/dev/null || break
    sleep 0.5
  done
  kill -9 "$pid" 2>/dev/null || true
  rm -f "$PIDS/$1"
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
# The centre ("x y") of the last node with a size whose text or content-desc is
# <text>; a trailing * means "starts with".
node_centre() {
  local text="$1" suffix='' escaped line b left top right bottom found=''
  text="${text//&/&amp;}"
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
server_up() { grep -q "HTTPS on" "$LOG/server.log"; }
booted() { [ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ]; }

command="${1:?a command}"
shift
case "$command" in
  mail-start)
    port_free "$MAIL_PORT" || { echo "port $MAIL_PORT is taken" >&2; exit 1; }
    cd "$REPO"
    background mail-sink bun scripts/proof-mail-sink.ts "$MAIL_PORT" "$MAIL"
    ;;
  server-start)
    port_free "$HTTPS_PORT" || { echo "port $HTTPS_PORT is taken" >&2; exit 1; }
    [ -e "$DATA/models" ] || ln -s "$MODELS" "$DATA/models"
    cd "$REPO"
    starts="$(find "$LOG" -name 'server-*.log' | wc -l)"
    name="server-$((starts + 1))"
    : >"$LOG/$name.log"
    ln -sf "$name.log" "$LOG/server.log"
    RUST_LOG=info background "$name" target/debug/heem-server --data-dir "$DATA" --https-port "$HTTPS_PORT" --http-port "$HTTP_PORT"
    mv "$PIDS/$name" "$PIDS/server"
    wait_for 90 "the server" server_up
    echo "server up at $(date +%T) ($name)"
    ;;
  server-stop)
    stop server
    echo "server stopped at $(date +%T)"
    ;;
  setup)
    cd "$REPO"
    PROOF_FIGURE="${PROOF_FIGURE:-axolotl}" PROOF_ADMIN_FILE="$ADMIN_FILE" bun scripts/proof-setup.ts "$HTTPS_PORT" "$MAIL_PORT" "$MAIL" "$EMAIL"
    ;;
  emu-start)
    avd="${1:?the AVD}"
    port_free "$EMULATOR_PORT" || { echo "emulator port $EMULATOR_PORT is taken" >&2; exit 1; }
    # KEEP_DEVICE=1 boots the device as it was left (the app stays paired).
    wipe=(-wipe-data)
    if [ -n "${KEEP_DEVICE:-}" ]; then wipe=(); fi
    background emulator taskset -c "$EMU_CORES" emulator -avd "$avd" -port "$EMULATOR_PORT" -no-window -no-snapshot "${wipe[@]}" -no-boot-anim -no-audio -gpu "${EMU_GPU:-swiftshader_indirect}"
    command adb start-server >/dev/null
    wait_for 900 "the emulator to boot" booted
    adb shell input keyevent KEYCODE_WAKEUP
    adb shell wm dismiss-keyguard || true
    adb shell settings put global hide_error_dialogs 1 || true
    adb shell cmd wifi connect-network AndroidWifi open || true
    wait_for 120 "the device to reach the host" adb shell ping -c1 -W2 10.0.2.2
    adb shell wm size
    ;;
  emu-stop)
    adb emu kill >/dev/null 2>&1 || true
    sleep 5
    stop emulator
    ;;
  install)
    [ -f "$APK" ] || { echo "no APK at $APK" >&2; exit 1; }
    adb uninstall app.heem.client >/dev/null 2>&1 || true
    adb install -g "$APK"
    adb shell pm grant app.heem.client android.permission.RECORD_AUDIO
    adb shell pm grant app.heem.client android.permission.POST_NOTIFICATIONS
    adb logcat -c
    # NO_START=1 leaves the app closed, so `device-owner` can come before its first launch.
    if [ -z "${NO_START:-}" ]; then adb shell am start -n app.heem.client/.MainActivity; fi
    ;;
  app-stop)
    adb shell am force-stop app.heem.client
    ;;
  app-start)
    adb shell am start -n app.heem.client/.MainActivity
    ;;
  shot)
    adb exec-out screencap -p >"$SHOTS/${1:?a name}.png"
    echo "$SHOTS/$1.png (device time $(adb shell date +%T | tr -d '\r'))"
    ;;
  texts)
    ui_dump
    while IFS= read -r line; do
      b="$(line_bounds "$line")"
      [ -n "$b" ] || continue
      read -r left top right bottom <<<"$b"
      if [ "$left" -eq "$right" ] || [ "$top" -eq "$bottom" ]; then continue; fi
      label="$(sed -nE 's/.* text="([^"]*)".* content-desc="([^"]*)".*/\1|\2/p' <<<"$line")"
      [ "$label" = "|" ] && continue
      class="$(sed -nE 's/.* class="android\.[a-z]+\.([A-Za-z]+)".*/\1/p' <<<"$line")"
      echo "$(((left + right) / 2)),$(((top + bottom) / 2)) [$class] $label"
    done <"$UI_XML"
    ;;
  has)
    has_text "${1:?a text}"
    ;;
  wait)
    wait_for "${2:-120}" "'$1' on the screen" has_text "$1"
    ;;
  tap-text)
    text="${1:?a text}"
    for _ in $(seq "${TAP_WAIT:-20}"); do
      if ui_dump; then
        point="$(node_centre "$text")"
        if [ -n "$point" ]; then
          read -r x y <<<"$point"
          echo "tap '$text' at $x,$y"
          adb shell input tap "$x" "$y"
          exit 0
        fi
      fi
      sleep 1
    done
    echo "'$text' is not on the screen" >&2
    exit 1
    ;;
  tap)
    adb shell input tap "$1" "$2"
    ;;
  swipe)
    adb shell input swipe "$1" "$2" "$3" "$4" "${5:-300}"
    ;;
  type)
    adb shell input text "${1:?a text}"
    ;;
  field)
    text="${1:?a text}"
    nth="${2:-1}"
    ui_dump
    line="$(grep 'class="android.widget.EditText"' "$UI_XML" | sed -n "${nth}p")"
    b="$(line_bounds "$line")"
    [ -n "$b" ] || { echo "no text field $nth on the screen" >&2; exit 1; }
    read -r left top right bottom <<<"$b"
    adb shell input tap $(((left + right) / 2)) $(((top + bottom) / 2))
    sleep 1
    adb shell input keycombination 113 29 || true
    adb shell input keyevent 67 || true
    adb shell input text "$text"
    ;;
  key)
    adb shell input keyevent "${1:?a keycode}"
    ;;
  code)
    newest="$(find "$MAIL" -name 'mail-*.txt' | sort -V | tail -n 1)"
    grep -ho 'sign-in code: [0-9]*' "$newest" | grep -o '[0-9]*$'
    ;;
  admin-code)
    # The code an admin confirms with on a household tablet.
    newest="$(find "$MAIL" -name 'mail-*.txt' | sort -V | tail -n 1)"
    grep -ho 'confirmation code: [0-9]*' "$newest" | grep -o '[0-9]*$' | head -n 1
    ;;
  mails)
    find "$MAIL" -name 'mail-*.txt' | wc -l
    ;;
  device-owner)
    # Makes the app the device owner (kiosk), before its first launch.
    for _ in 1 2 3 4 5; do
      adb shell dpm set-device-owner --user 0 app.heem.client/.kiosk.KioskAdminReceiver || true
      if adb shell dumpsys device_policy | grep -A2 'Device Owner:' | grep -q 'app.heem.client'; then break; fi
      sleep 15
    done
    adb shell dumpsys device_policy | grep -A2 'Device Owner:' | grep -o 'package=.*' | head -n 1
    ;;
  page-eval)
    # A JavaScript expression in the app's page (see scripts/proof-webview-eval.ts).
    adb forward "tcp:${INSPECT_PORT:-9333}" "localabstract:webview_devtools_remote_$(adb shell pidof app.heem.client | tr -d '\r')" >/dev/null
    cd "$REPO"
    bun scripts/proof-webview-eval.ts "${INSPECT_PORT:-9333}" "${1:?an expression}"
    ;;
  pair-household)
    # From the first-run screen to a household device of that name, approved by the admin.
    name="${1:?the device name}"
    "$0" wait "Get started" 180
    "$0" tap-text "Get started"
    "$0" wait "Server address" 60
    "$0" field "10.0.2.2:$HTTPS_PORT"
    sleep 2
    "$0" tap-text Continue
    "$0" wait "Whose device is this*" 60
    "$0" tap-text Household
    sleep 1
    "$0" tap-text Continue
    "$0" wait "We will email you a code*" 60
    "$0" field "$EMAIL"
    sleep 2
    before="$("$0" mails)"
    "$0" tap-text Continue
    for _ in $(seq 60); do
      [ "$("$0" mails)" -gt "$before" ] && break
      sleep 1
    done
    sleep 3
    "$0" field "$("$0" code)" >/dev/null
    sleep 4
    "$0" tap-text Continue
    "$0" wait "Name this device*" 60
    "$0" field "$name"
    sleep 2
    cd "$REPO"
    approval="approve-$(date +%s)"
    background "$approval" bun scripts/proof-tablet.ts "$HTTPS_PORT" "$ADMIN_FILE" approve "$name"
    sleep 2
    "$0" tap-text Continue
    wait_for 90 "the device to be approved" grep -q approved "$LOG/$approval.log"
    rm -f "$PIDS/$approval"
    sqlite3 "$DB" "select device_id from devices where device_name='$name'"
    ;;
  airplane)
    # on | off: the device loses or gets back every network.
    case "${1:?on or off}" in
      on) adb shell cmd connectivity airplane-mode enable ;;
      off) adb shell cmd connectivity airplane-mode disable ;;
    esac
    ;;
  pid)
    adb shell pidof app.heem.client | tr -d '\r'
    ;;
  device-db)
    # A query on the app's own database (a debug build lets run-as read it).
    adb shell "run-as app.heem.client sh -c 'find . -name device.sqlite'" | tr -d '\r' >"$OUT/device-db-path"
    path="$(head -n 1 "$OUT/device-db-path")"
    [ -n "$path" ] || { echo "no device.sqlite on the device"; exit 0; }
    for part in "" -wal -shm; do
      adb exec-out "run-as app.heem.client cat '$path$part'" >"$OUT/device.sqlite$part" 2>/dev/null || true
    done
    sqlite3 -header -column "$OUT/device.sqlite" "$@"
    ;;
  app-files)
    # Every file the app keeps on the device.
    adb shell "run-as app.heem.client sh -c 'find . -type f | sort'" | tr -d '\r'
    ;;
  db)
    sqlite3 -header -column "$DB" "$@"
    ;;
  approve)
    cd "$REPO"
    bun scripts/proof-tablet.ts "$HTTPS_PORT" "$ADMIN_FILE" approve "${1:?the device name}"
    ;;
  accent)
    cd "$REPO"
    bun scripts/proof-accent.ts "$HTTPS_PORT" "$ADMIN_FILE" "$@"
    ;;
  down)
    adb emu kill >/dev/null 2>&1 || true
    for file in "$PIDS"/*; do
      [ -e "$file" ] && stop "$(basename "$file")"
    done
    ;;
  *)
    echo "unknown command $command" >&2
    exit 1
    ;;
esac
