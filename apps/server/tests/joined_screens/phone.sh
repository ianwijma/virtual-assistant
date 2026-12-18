#!/usr/bin/env bash
# The phone's part of the joined run, sourced by run.sh: the emulator (AVD
# heem-phone), the debug APK, pairing through the app's own set-up at
# 10.0.2.2:<port>, and uiautomator looks at the screen. The helpers are copied
# from scripts/android-voice-proof.sh (the phone-screens scenario); the taps of
# the pairing are those of its 1080x2400 screen.
#
# Needs from run.sh: EVIDENCE, DB, LOG, MAIL_DIR, EMAIL, HTTPS_PORT, PHONE_NAME,
# AVD, APK, and its functions say, start, wait_for, db, PIDS.

SERIAL=""
UI_XML=""
SCREEN_H=2400

# Every adb call of the run goes to the run's own emulator.
adb() { command adb -s "$SERIAL" "$@"; }
tap() { adb shell input tap "$1" "$2"; }
type_text() { adb shell input text "$1"; }
phone_shot() { adb exec-out screencap -p >"$EVIDENCE/$1.png"; }

phone_boot() {
  SERIAL="emulator-5554"
  UI_XML="$EVIDENCE/phone-ui-current.xml"
  say "booting the emulator $AVD as $SERIAL"
  # The AVD is a developer's, with their own installed app: -read-only runs it
  # on a temporary overlay, and the snapshot flags keep it from loading or
  # saving one, so nothing the run installs or pairs is kept on the AVD.
  start emulator emulator -avd "$AVD" -port 5554 -no-window -no-snapshot -no-snapshot-save -read-only -no-boot-anim -gpu swiftshader_indirect
  command adb start-server >/dev/null
}

phone_wait_boot() {
  wait_for 900 "the emulator to boot" '[ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d "\r")" = 1 ]'
  adb shell input keyevent KEYCODE_WAKEUP
  adb shell wm dismiss-keyguard || true
  SCREEN_H="$(adb shell wm size | tr -d '\r' | grep -oE '[0-9]+x[0-9]+$' | tail -n 1 | cut -dx -f2)"
}

phone_install() {
  adb uninstall app.heem.client >/dev/null 2>&1 || true
  adb install -g "$APK"
  adb shell pm grant app.heem.client android.permission.RECORD_AUDIO
  adb shell pm grant app.heem.client android.permission.POST_NOTIFICATIONS
  adb shell am start -n app.heem.client/.MainActivity
}

# One look at the screen; an "isn't responding" dialog (the host is busy) is answered with Wait.
screen_has() {
  local dump wait_node b l t r bt
  dump="$(adb exec-out uiautomator dump /dev/tty 2>/dev/null)" || return 1
  if grep -q "isn't responding" <<<"$dump"; then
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
on_screen() { wait_for "${2:-240}" "'$1' on the screen" "screen_has '$1'"; }

# Tap a field and type into it; under load the emulator drops keys, so check
# the text arrived whole and otherwise clear the field and type again.
enter_text() { # x, y, text
  local try
  for try in 1 2 3 4; do
    if [ "$try" = 1 ]; then tap "$1" "$2"; fi
    sleep 1
    adb shell input keycombination 113 29 || true # ctrl+a
    adb shell input keyevent 67 || true           # delete
    type_text "$3"
    if on_screen "$3" 25 2>/dev/null; then return 0; fi
  done
  on_screen "$3" 30
}

# A tap is sometimes lost on a busy host: press again until the next page shows.
press_until() { # x, y, text of the next page
  local _
  for _ in 1 2 3 4 5 6; do
    tap "$1" "$2"
    on_screen "$3" 40 2>/dev/null && return 0
  done
  on_screen "$3" 30
}

# Pair the app as a Personal device of the admin, through its own screens.
phone_pair() {
  local code
  on_screen "Get started"
  press_until 540 1552 "Server address" # Get started
  sleep 2
  enter_text 540 1405 "10.0.2.2:$HTTPS_PORT" # server address
  press_until 540 1162 "Whose device is this" # Continue (the keyboard is up)
  sleep 2
  press_until 540 1697 "We will email you a code" # Personal device: Continue
  sleep 2
  enter_text 540 1405 "$EMAIL"
  local before
  before="$(ls "$MAIL_DIR" | wc -l)"
  tap 540 1162 # Continue
  wait_for 120 "the sign-in mail" "[ \"\$(ls '$MAIL_DIR' | wc -l)\" -gt $before ]"
  code=$(grep -ho 'sign-in code: [0-9]*' "$MAIL_DIR/mail-$(ls "$MAIL_DIR" | wc -l).txt" | grep -o '[0-9]*$')
  sleep 3
  tap 200 1348 # first digit box
  sleep 1
  type_text "$code"
  sleep 4
  tap 540 1237 # Continue
  sleep 10
  enter_text 540 1298 "$PHONE_NAME" # device name
  tap 540 1270                      # Continue
  wait_for 60 "the phone to be a device of the server" "[ \"\$(db \"select count(*) from devices where device_name='$PHONE_NAME'\")\" = 1 ]"
  sleep 8
  phone_shot phone-1-paired
}

# ---- Looks at the screen (uiautomator dump, one node per line)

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

# The nodes whose text or content-desc is <text>; a trailing * means "starts with".
node_lines() {
  local text="$1" suffix='' escaped
  text="${text//&/&amp;}"
  if [[ "$text" == *'*' ]]; then
    text="${text%\*}"
    suffix='[^"]*'
  fi
  escaped="$(printf '%s' "$text" | sed 's#[][\.*^$/(){}+?|]#\\&#g')"
  grep -E " (text|content-desc)=\"$escaped$suffix\" " "$UI_XML" || true
}

line_bounds() { sed -nE 's/.*bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]".*/\1 \2 \3 \4/p' <<<"$1"; }

# The centre ("x y") of the last node that matches <text> and the pick:
# bar (in the bottom 15% of the screen), notbar (above it) or any.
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

has_text() { # text [bar|notbar|any]
  ui_dump || return 1
  [ -n "$(node_centre "$1" "${2:-any}")" ]
}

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
  echo "tap_text: '$text' ($pick) is not on the screen" >&2
  cp "$UI_XML" "$EVIDENCE/phone-ui-missing.xml" 2>/dev/null || true
  return 1
}

# Open the All sheet, then a tile of it (Lists, Timers, ...).
phone_open_area() { # tile name
  local try
  if has_text "All areas" any; then
    adb shell input keyevent 4
    sleep 2
  fi
  tap_text All bar || return 1
  wait_for 40 "the All sheet" 'has_text Lists any' || true
  sleep 2
  for try in 1 2 3; do
    tap_text "$1" any || return 1
    wait_for 12 "the All sheet to close" '! has_text "All areas" any' && return 0
  done
  return 1
}

# Wait up to <seconds> for a text on the phone's screen (above the bar).
phone_wait_text() { # text, seconds
  wait_for "${2:-60}" "$1 on the phone" "has_text '$1' notbar"
}
