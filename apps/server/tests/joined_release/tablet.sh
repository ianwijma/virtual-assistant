# shellcheck shell=bash
# shellcheck disable=SC2154 # REPO, EVIDENCE and the rest come from run.sh.
# The tablet part of the joined release run, sourced by run.sh:
#   point 3: a wallpaper assigned to the household tablet shows;
#   point 4: the idle tablet shows the next alarm on its glance bars.
# The real debug APK runs in an emulator. A running emulator is used only when
# ANDROID_SERIAL names it, and is left running. Otherwise the script starts one
# of its own on a free port, from the AVD heem-joined-release, and stops only
# that one. It wipes that AVD alone, and only when the script made it. The app is
# uninstalled first, so it pairs as a new household device. No device owner:
# Android may ask to pin the app, and the run says "No thanks". A failed step
# leaves a screenshot and the UI dump in the evidence folder.
#
# Needs, besides run.sh's: adb, ffmpeg, od, and cargo and the Android SDK when
# APK=<path> names no APK (then it is built from this checkout). Without
# ANDROID_SERIAL also emulator; a missing AVD also needs avdmanager and the AVD
# heem-phone, whose image it takes.
#
# run.sh runs tablet_run in an `||` list, where `set -e` does not act: every
# step that matters checks its own result here.

TABLET_AVD="heem-joined-release"
TABLET_AVD_DEVICE="${TABLET_DEVICE:-10.1in WXGA (Tablet)}"
TABLET_NAME="joined-tablet"
TABLET_APK="${APK:-}"
TABLET_SERIAL=""
TABLET_ID=""
TABLET_OWN="" # set when this run started the emulator
TABLET_PID=""  # the process of that emulator
TABLET_WHY="" # why the last step failed
TABLET_IDLE_WHY="" # why the screen did not count as idle
TABLET_FAILS=0
TABLET_AVD_HOME="${ANDROID_AVD_HOME:-$HOME/.android/avd}"
# Written into an AVD this script made.
TABLET_AVD_MARK="$TABLET_AVD_HOME/$TABLET_AVD.avd/made-by-joined-release"

tadb() { command adb -s "$TABLET_SERIAL" "$@"; }

tablet_running_emulators() {
  command adb start-server >/dev/null 2>&1
  command adb devices 2>/dev/null | awk '$1 ~ /^emulator-/ { print $1 }'
}

# Names what is missing and exits; builds the APK when none is given.
tablet_check() {
  local tool lacking=()
  for tool in adb ffmpeg od; do
    command -v "$tool" >/dev/null || lacking+=("$tool")
  done
  if [ -n "$TABLET_APK" ]; then
    [ -f "$TABLET_APK" ] || lacking+=("the APK at $TABLET_APK")
  else
    command -v cargo >/dev/null || lacking+=("cargo")
    [ -n "${ANDROID_HOME:-}" ] || lacking+=("ANDROID_HOME (the Android SDK, to build the APK)")
  fi
  if [ -n "${ANDROID_SERIAL:-}" ]; then
    if command -v adb >/dev/null && ! tablet_running_emulators | grep -qx "$ANDROID_SERIAL"; then
      lacking+=("a running emulator $ANDROID_SERIAL (ANDROID_SERIAL; unset it to start one)")
    fi
  elif ! command -v emulator >/dev/null; then
    lacking+=("emulator")
  elif tablet_avd_exists; then
    [ -f "$TABLET_AVD_MARK" ] ||
      lacking+=("the name $TABLET_AVD: an AVD this script did not make has it")
  else
    command -v avdmanager >/dev/null || lacking+=("avdmanager (to make the AVD $TABLET_AVD)")
    [ -f "$TABLET_AVD_HOME/heem-phone.avd/config.ini" ] ||
      lacking+=("the AVD heem-phone (its system image makes $TABLET_AVD)")
  fi
  if [ "${#lacking[@]}" -gt 0 ]; then
    printf 'missing: %s\n' "${lacking[@]}" >&2
    exit 1
  fi
  if [ -z "$TABLET_APK" ]; then
    say "building the APK from this checkout"
    (cd "$REPO/apps/client" && bun run tauri android build --apk --debug --target x86_64 --ci \
      --config '{"version":"0.0.1-dev"}') || exit 1
    TABLET_APK="$REPO/apps/client/src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk"
    [ -f "$TABLET_APK" ] || { echo "missing: the built APK at $TABLET_APK" >&2; exit 1; }
  fi
}

tablet_avd_exists() {
  [ -e "$TABLET_AVD_HOME/$TABLET_AVD.avd" ] || [ -e "$TABLET_AVD_HOME/$TABLET_AVD.ini" ] ||
    emulator -list-avds | grep -qx "$TABLET_AVD"
}

# The AVD of the emulator on the chosen serial.
tablet_avd_name() { tadb emu avd name 2>/dev/null | head -n 1 | tr -d '\r'; }

# Called by run.sh's clean-up: only an emulator this run started is stopped.
tablet_cleanup() {
  [ -n "$TABLET_OWN" ] && kill -0 "$TABLET_PID" 2>/dev/null || return 0
  [ "$(tablet_avd_name)" = "$TABLET_AVD" ] && tadb emu kill >/dev/null 2>&1
  return 0
}

# Records why a step failed, with a screenshot and the UI dump of that moment.
tablet_why() {
  TABLET_WHY="$*"
  if [ -n "$TABLET_SERIAL" ]; then
    local name kept=()
    TABLET_FAILS=$((TABLET_FAILS + 1))
    name="tablet-failed-$TABLET_FAILS"
    if tablet_shot "$name"; then kept+=("$name.png"); else rm -f "$EVIDENCE/$name.png"; fi
    if tablet_dump && cp "$RUN/tablet-ui.xml" "$EVIDENCE/$name-ui.xml"; then
      kept+=("$name-ui.xml")
    fi
    if [ "${#kept[@]}" -gt 0 ]; then
      TABLET_WHY+=" (saved: ${kept[*]})"
    else
      TABLET_WHY+=" (no screenshot or UI dump could be taken)"
    fi
  fi
  echo "tablet: $TABLET_WHY" >&2
  return 1
}

# ---- The screen

tablet_shot() { # name
  tadb shell input keyevent KEYCODE_WAKEUP >/dev/null 2>&1
  tadb exec-out screencap -p >"$EVIDENCE/$1.png" 2>/dev/null && [ -s "$EVIDENCE/$1.png" ]
}

# The nodes of the screen, one a line, in $RUN/tablet-ui.xml.
tablet_dump() {
  local try
  for try in 1 2 3; do
    if tadb exec-out uiautomator dump /dev/tty 2>/dev/null | tr -d '\r' >"$RUN/tablet-ui.raw" &&
      grep -q '<hierarchy' "$RUN/tablet-ui.raw"; then
      sed 's/<node /\n&/g' "$RUN/tablet-ui.raw" >"$RUN/tablet-ui.xml"
      return 0
    fi
    sleep 1
  done
  : >"$RUN/tablet-ui.xml"
  return 1
}

# "left top right bottom" of a node's line.
tablet_bounds() {
  sed -nE 's/.*bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]".*/\1 \2 \3 \4/p' <<<"$1"
}

# The centre ("x y") of the last visible node whose text or content-desc starts
# with <text> (no characters a pattern reads). A second argument goes to grep.
tablet_centre() {
  local line left top right bottom found=""
  while IFS= read -r line; do
    read -r left top right bottom <<<"$(tablet_bounds "$line")"
    [ -n "$bottom" ] || continue
    if [ "$left" -eq "$right" ] || [ "$top" -eq "$bottom" ]; then continue; fi
    found="$(((left + right) / 2)) $(((top + bottom) / 2))"
  done < <(grep -E ${2:+"$2"} " (text|content-desc)=\"$1[^\"]*\"" "$RUN/tablet-ui.xml")
  printf '%s' "$found"
}

tablet_has() { tablet_dump && [ -n "$(tablet_centre "$1")" ]; }

tablet_tap() { # text [tries]
  local x y try
  for try in $(seq "${2:-30}"); do
    if tablet_dump; then
      read -r x y <<<"$(tablet_centre "$1")"
      if [ -n "$y" ]; then
        tadb shell input tap "$x" "$y"
        return 0
      fi
    fi
    sleep 1
  done
  return 1
}

tablet_on() { # text [seconds]
  wait_for "${2:-240}" "'$1' on the tablet" tablet_has "$1" ||
    tablet_why "'$1' did not show on the tablet"
}

# Type into the first text field and see that the text arrived.
tablet_enter() { # text
  local line left top right bottom try
  for try in 1 2 3 4; do
    tablet_dump || continue
    line="$(grep -m 1 'class="android.widget.EditText"' "$RUN/tablet-ui.xml")"
    read -r left top right bottom <<<"$(tablet_bounds "$line")"
    [ -n "$bottom" ] || { sleep 2; continue; }
    tadb shell input tap $(((left + right) / 2)) $(((top + bottom) / 2))
    sleep 1
    tadb shell input keycombination 113 29 # ctrl+a
    tadb shell input keyevent 67           # delete
    tadb shell input text "$1"
    if wait_for 25 "'$1' in the field" tablet_has "$1"; then return 0; fi
  done
  tablet_why "'$1' could not be typed on the tablet"
}

# The idle screen is up: its touch layer is there and no area is. Android's
# question whether to pin the app is answered when it shows; it may not.
tablet_idle() {
  local x y
  tadb shell input keyevent KEYCODE_WAKEUP >/dev/null 2>&1
  # The pin dialog is a window of the system's own: the plain dump leaves it out,
  # and it dims the screen under it. So every window is asked for it first.
  if tadb exec-out uiautomator dump --windows /dev/tty 2>/dev/null | tr -d '\r' |
    sed 's/<node /\n&/g' >"$RUN/tablet-ui.xml"; then
    read -r x y <<<"$(tablet_centre "No thanks" -i)"
    if [ -n "$y" ]; then
      tadb shell input tap "$x" "$y"
      TABLET_IDLE_WHY="Android's pin dialog did not close on 'No thanks'"
      return 1
    fi
  fi
  tablet_dump || { TABLET_IDLE_WHY="the UI could not be dumped"; return 1; }
  read -r x y <<<"$(tablet_centre "No thanks" -i)"
  if [ -n "$y" ]; then
    tadb shell input tap "$x" "$y"
    TABLET_IDLE_WHY="Android's pin dialog did not close on 'No thanks'"
    return 1
  fi
  if ! grep -qiE ' (text|content-desc)="[^"]*Show the areas' "$RUN/tablet-ui.xml"; then
    TABLET_IDLE_WHY="no 'Show the areas' in the UI dump"
    return 1
  fi
  if grep -qE ' (text|content-desc)="Overview' "$RUN/tablet-ui.xml"; then
    TABLET_IDLE_WHY="an area is open, not the idle screen"
    return 1
  fi
  TABLET_IDLE_WHY=""
}

# ---- The emulator, the app and the pairing

tablet_booted() { [ "$(tadb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ]; }

# Booted, or the emulator this run started has ended.
tablet_boot_over() {
  { [ -n "$TABLET_OWN" ] && ! kill -0 "$TABLET_PID" 2>/dev/null; } || tablet_booted
}

# An even port that nothing listens on and adb does not know.
tablet_free_port() {
  local port known
  known="$(tablet_running_emulators)"
  for port in $(seq 5554 2 5584); do
    if port_free "$port" && port_free "$((port + 1))" && ! grep -qx "emulator-$port" <<<"$known"; then
      echo "$port"
      return 0
    fi
  done
  return 1
}

tablet_start_own() {
  local port image
  if ! tablet_avd_exists; then
    say "making the AVD $TABLET_AVD"
    image="$(sed -n 's/^image.sysdir.1=//p' "$TABLET_AVD_HOME/heem-phone.avd/config.ini" |
      sed 's#/$##; s#/#;#g')"
    echo no | avdmanager create avd -n "$TABLET_AVD" -k "$image" -d "$TABLET_AVD_DEVICE" &&
      : >"$TABLET_AVD_MARK" ||
      { tablet_why "the AVD $TABLET_AVD could not be made"; return 1; }
    printf 'hw.audioInput=yes\nhw.ramSize=3G\nhw.keyboard=yes\n' >>"$TABLET_AVD_HOME/$TABLET_AVD.avd/config.ini"
  fi
  # Asked again: -wipe-data must only ever meet an AVD of this script.
  [ -f "$TABLET_AVD_MARK" ] ||
    { tablet_why "the AVD $TABLET_AVD was not made by this script"; return 1; }
  port="$(tablet_free_port)" || { tablet_why "no free emulator port"; return 1; }
  say "booting the emulator $TABLET_AVD as emulator-$port"
  start emulator emulator -avd "$TABLET_AVD" -port "$port" -no-window -no-snapshot -wipe-data \
    -no-boot-anim -gpu swiftshader_indirect
  TABLET_PID="${PIDS[-1]}"
  TABLET_SERIAL="emulator-$port"
  TABLET_OWN=1
}

tablet_emulator() {
  if [ -n "${ANDROID_SERIAL:-}" ]; then
    TABLET_SERIAL="$ANDROID_SERIAL"
    say "using the running emulator $TABLET_SERIAL (ANDROID_SERIAL)"
  else
    tablet_start_own || return 1
  fi
  wait_for 900 "the emulator to boot" tablet_boot_over
  # An emulator of our own that ended, or another AVD on its port: not ours, so
  # nothing more is sent to that serial.
  if [ -n "$TABLET_OWN" ] &&
    { ! kill -0 "$TABLET_PID" 2>/dev/null || { tablet_booted && [ "$(tablet_avd_name)" != "$TABLET_AVD" ]; }; }; then
    local serial="$TABLET_SERIAL"
    TABLET_SERIAL="" TABLET_OWN=""
    tablet_why "the emulator $TABLET_AVD did not start as $serial (emulator.log)"
    return 1
  fi
  tablet_booted || { tablet_why "the emulator $TABLET_SERIAL did not boot"; return 1; }
  if [ -n "$TABLET_OWN" ]; then
    tadb shell settings put global hide_error_dialogs 1
    tadb shell svc power stayon true
    # The emulator's Wi-Fi does not always join its own access point by itself.
    tadb shell cmd wifi connect-network AndroidWifi open
  fi
  tadb shell input keyevent KEYCODE_WAKEUP
  tadb shell wm dismiss-keyguard
  wait_for 120 "the tablet to reach this machine" tadb shell ping -c1 -W2 10.0.2.2 ||
    { tablet_why "$TABLET_SERIAL does not reach 10.0.2.2"; return 1; }
  # The app offers "Household" only from a shorter side of 600 dp.
  local size density short
  size="$(tadb shell wm size | tr -d '\r' | grep -oE '[0-9]+x[0-9]+$' | tail -n 1)"
  density="$(tadb shell wm density | tr -d '\r' | grep -oE '[0-9]+$' | tail -n 1)"
  [ -n "$size" ] && [ -n "$density" ] ||
    { tablet_why "the screen of $TABLET_SERIAL could not be read"; return 1; }
  short="${size%x*}"
  [ "${size#*x}" -ge "$short" ] || short="${size#*x}"
  [ $((short * 160 / density)) -ge 600 ] ||
    tablet_why "$TABLET_SERIAL is not a tablet ($size at $density dpi)"
}

tablet_mails() { find "$RUN/mail" -name 'mail-*' | wc -l; }
tablet_mail_came() { [ "$(tablet_mails)" -gt "$1" ]; }

tablet_device_id() {
  bun -e '
    const { Database } = require("bun:sqlite");
    const db = new Database(process.argv[1], { readonly: true });
    const row = db.query("select device_id from devices where device_name = ? and device_kind = ?")
      .get(process.argv[2], "household");
    if (row) console.log(row.device_id); else process.exit(1);
  ' "$DATA/heem.db" "$TABLET_NAME" 2>/dev/null
}

tablet_pair() {
  local mails code line left top right bottom try
  say "installing the app and pairing it as a household device"
  tadb uninstall app.heem.client >/dev/null 2>&1
  tadb install -g "$TABLET_APK" || { tablet_why "the APK could not be installed"; return 1; }
  tadb logcat -c
  tadb shell am start -n app.heem.client/.MainActivity
  tablet_on "Get started" || return 1
  tablet_tap "Get started" || { tablet_why "'Get started' could not be touched"; return 1; }
  tablet_on "Find your home server" || return 1
  # The field shows at once only when the search for servers cannot run.
  tablet_has "Server address" || tablet_tap "Type the address" 10
  tablet_on "Server address" 30 || return 1
  tablet_enter "10.0.2.2:$HTTPS_PORT" || return 1
  tablet_tap "Continue" || { tablet_why "no 'Continue' after the address"; return 1; }
  tablet_on "Whose device is this" || return 1
  tablet_tap "Household" || { tablet_why "'Household' could not be touched"; return 1; }
  sleep 1
  tablet_tap "Continue" || { tablet_why "no 'Continue' after 'Household'"; return 1; }
  tablet_on "We will email you a code" || return 1
  tablet_enter "$EMAIL" || return 1
  mails="$(tablet_mails)"
  tablet_tap "Continue" || { tablet_why "no 'Continue' after the email address"; return 1; }
  wait_for 120 "the sign-in mail" tablet_mail_came "$mails" ||
    { tablet_why "no sign-in mail came for the tablet"; return 1; }
  code="$(grep -ho 'sign-in code: [0-9]*' "$RUN/mail/mail-$(tablet_mails).txt" | grep -o '[0-9]*$')"
  [ -n "$code" ] || { tablet_why "the sign-in mail has no code"; return 1; }
  sleep 3
  tablet_dump
  line="$(grep -m 1 'class="android.widget.EditText"' "$RUN/tablet-ui.xml")"
  read -r left top right bottom <<<"$(tablet_bounds "$line")"
  [ -n "$bottom" ] || { tablet_why "no field for the code"; return 1; }
  tadb shell input tap $(((left + right) / 2)) $(((top + bottom) / 2))
  sleep 1
  tadb shell input text "$code"
  sleep 4
  # The code may continue by itself on its last digit.
  tablet_has "Name this device" || tablet_tap "Continue" 10
  tablet_on "Name this device" || return 1
  tablet_enter "$TABLET_NAME" || return 1
  # A household device waits until an admin approves it.
  start tablet-approve bun scripts/proof-tablet.ts "$HTTPS_PORT" "$ADMIN_FILE" approve "$TABLET_NAME"
  # A tap is sometimes lost on a busy host: press Continue until the server has it.
  TABLET_ID=""
  for try in 1 2 3 4 5 6; do
    tablet_tap "Continue" 10
    if wait_for 30 "the tablet to be approved" tablet_device_id; then
      TABLET_ID="$(tablet_device_id)"
      break
    fi
  done
  [ -n "$TABLET_ID" ] ||
    { tablet_why "the tablet did not become an approved household device (tablet-approve.log)"; return 1; }
  echo "paired and approved: $TABLET_ID"
  wait_for 150 "the idle screen" tablet_idle ||
    tablet_why "step 'idle screen after pairing' failed: $TABLET_IDLE_WHY"
}

# Night hours hours away, so the run does not meet a dark idle screen, which
# hides both the wallpaper and the shelf.
tablet_day() {
  local now from to
  now="$(tadb shell date +%s | tr -d '\r')"
  from="$(tadb shell date -d "@$((now + 21600))" +%H:%M | tr -d '\r')"
  to="$(tadb shell date -d "@$((now + 25200))" +%H:%M | tr -d '\r')"
  bun scripts/proof-tablet.ts "$HTTPS_PORT" "$ADMIN_FILE" nighthours "$TABLET_ID" "$from" "$to" ||
    tablet_why "the night hours could not be set"
}

# ---- Point 3: the wallpaper

# "red green blue" of the screenshot where the sun of proof-tablet.ts's picture
# (1280x800, centred at 78% and 30%) falls when the picture covers the screen.
tablet_sun_pixel() { # png
  local width height x y
  read -r width height <<<"$(od -An -tu4 --endian=big -j16 -N8 "$1")"
  [ -n "$height" ] || return 1
  read -r x y <<<"$(awk -v w="$width" -v h="$height" 'BEGIN {
    s = w / 1280; if (h / 800 > s) s = h / 800
    printf "%d %d", w / 2 + (0.78 * 1280 - 640) * s, h / 2 + (0.30 * 800 - 400) * s }')"
  [ "$x" -ge 0 ] && [ "$x" -lt "$width" ] && [ "$y" -ge 0 ] && [ "$y" -lt "$height" ] || return 1
  ffmpeg -v error -i "$1" -vf "format=rgb24,crop=1:1:$x:$y" -frames:v 1 -f rawvideo - |
    od -An -tu1 | awk 'NF == 3 { print $1, $2, $3 }'
}

tablet_is_sun() { # "red green blue"
  local red green blue
  read -r red green blue <<<"$1"
  [ -n "$blue" ] && [ $((red - blue)) -gt 100 ]
}

tablet_wallpaper() {
  local before after="" end
  wait_for 60 "the idle screen" tablet_idle ||
    { tablet_why "step 'idle screen before the wallpaper' failed: $TABLET_IDLE_WHY"; return 1; }
  sleep 15
  tablet_shot point-3-before || { tablet_why "no screenshot before"; return 1; }
  before="$(tablet_sun_pixel "$EVIDENCE/point-3-before.png")"
  [ -n "$before" ] || { tablet_why "the pixel of the sun could not be read (a portrait screen?)"; return 1; }
  if tablet_is_sun "$before"; then
    tablet_why "the pixel was sun-like before any wallpaper: $before"
    return 1
  fi
  bun scripts/proof-tablet.ts "$HTTPS_PORT" "$ADMIN_FILE" wallpaper "$TABLET_ID" ||
    { tablet_why "the wallpaper could not be assigned"; return 1; }
  end=$((SECONDS + 120))
  while [ "$SECONDS" -lt "$end" ]; do
    sleep 5
    tablet_idle || continue
    tablet_shot point-3-after || continue
    after="$(tablet_sun_pixel "$EVIDENCE/point-3-after.png")"
    if tablet_is_sun "$after"; then
      point_result 3 PASS "the sun of the assigned picture shows: rgb $before before, $after after (point-3-before.png, point-3-after.png)"
      return 0
    fi
  done
  tablet_why "no sun after 120 s: rgb $before before, ${after:-not read} after${TABLET_IDLE_WHY:+; $TABLET_IDLE_WHY}"
}

# ---- Point 4: the alarm on the glance bars

# "due-in-seconds" of the alarm the stand-in sets, as the server holds it.
tablet_alarm_due() {
  bun -e '
    const { Database } = require("bun:sqlite");
    const db = new Database(process.argv[1], { readonly: true });
    const row = db.query("select next_due_at from timers where timer_kind = ? and label = ? order by created_at desc")
      .get("alarm", "Joined alarm");
    if (row?.next_due_at) console.log(Math.floor(row.next_due_at / 1000)); else process.exit(1);
  ' "$DATA/heem.db" 2>/dev/null
}

# The idle screen holds the label and the time, each in a node of its own or both
# in one.
tablet_shows_alarm() { # HH:MM
  tablet_idle || return 1
  grep -qE ' (text|content-desc)="[^"]*Joined alarm' "$RUN/tablet-ui.xml" &&
    grep -qE " (text|content-desc)=\"($1|[^\"]*Joined alarm[^\"]*$1[^\"]*)\"" "$RUN/tablet-ui.xml"
}

tablet_alarm() {
  local due at
  bun scripts/proof-second-device.ts "$HTTPS_PORT" "$ADMIN_FILE" notify "set the joined alarm" ||
    { tablet_why "the turn that sets the alarm could not be typed"; return 1; }
  wait_for 60 "the alarm on the server" tablet_alarm_due ||
    { tablet_why "the server holds no 'Joined alarm' (stub-openrouter.log, server.log)"; return 1; }
  due="$(tablet_alarm_due)"
  # As the glance bar writes it: 24 hours, in the tablet's time zone.
  at="$(tadb shell date -d "@$due" +%H:%M | tr -d '\r')"
  [[ "$at" =~ ^[0-9]{2}:[0-9]{2}$ ]] ||
    { tablet_why "the tablet could not write the alarm's time"; return 1; }
  if wait_for 150 "the alarm on the idle screen" tablet_shows_alarm "$at"; then
    tablet_shot point-4 || { tablet_why "no screenshot of the glance bars"; return 1; }
    cp "$RUN/tablet-ui.xml" "$EVIDENCE/point-4-ui.xml"
    point_result 4 PASS "the idle screen shows 'Joined alarm' at $at (point-4.png)"
    return 0
  fi
  tablet_shot point-4
  cp "$RUN/tablet-ui.xml" "$EVIDENCE/point-4-ui.xml"
  tablet_why "the idle screen did not show 'Joined alarm' at $at (point-4.png, point-4-ui.xml)${TABLET_IDLE_WHY:+; $TABLET_IDLE_WHY}"
}

tablet_run() {
  local failed=0
  point_result 3 FAIL "the tablet run did not reach it"
  point_result 4 FAIL "the tablet run did not reach it"
  if tablet_emulator && tablet_pair && tablet_day; then
    tablet_wallpaper || { failed=1; point_result 3 FAIL "$TABLET_WHY"; }
    tablet_alarm || { failed=1; point_result 4 FAIL "$TABLET_WHY"; }
  else
    failed=1
    point_result 3 FAIL "$TABLET_WHY"
    point_result 4 FAIL "$TABLET_WHY"
  fi
  if [ -n "$TABLET_SERIAL" ]; then
    tadb logcat -d >"$EVIDENCE/logcat-tablet.txt" 2>&1
  fi
  return "$failed"
}
