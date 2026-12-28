#!/usr/bin/env bash
# X11 with the window manager in $WM. The app opens the launcher, and that opens the
# assistant's window; its buttons change the size; closing hides it, and it opens
# again in the size used last. Then the launcher's own size, the window of the
# settings, and the app's icon. Home is out of reach the whole time.
set -u
[ "${1:-}" = --inner ] || exec dbus-run-session -- bash "$0" --inner
. /proofs/common.sh
export DISPLAY=:99 GDK_BACKEND=x11 XDG_SESSION_TYPE=x11 XDG_CURRENT_DESKTOP="${WM%% *}"
export WEBKIT_DISABLE_COMPOSITING_MODE=1
Xvfb $DISPLAY -screen 0 1280x800x24 >/dev/null 2>&1 &
sleep 1
xsetroot -solid '#6d8db0' 2>/dev/null
$WM >/dev/null 2>&1 &
sleep 2
unpack
seed

window() { xwininfo -root -tree | grep "\"$1\"" | awk '{print $1}' | head -1; }
visible() { [ -n "$(window "$1")" ] && xwininfo -id "$(window "$1")" | grep -q IsViewable; }
assistant() { visible 'Heem assistant'; }
# The place and size of the assistant's window, as "X Y WIDTH HEIGHT".
place() {
  xwininfo -id "$(window 'Heem assistant')" |
    awk '/Absolute upper-left [XY]|Width|Height/{printf "%s%s", sep, $NF; sep=" "}'
}
sized() { [ "$(place | cut -d' ' -f3,4)" = "$1" ]; }
right_edge() { place | awk '{print $1 + $3}'; }
on_top() { xprop -id "$(window 'Heem assistant')" _NET_WM_STATE | grep -q ABOVE; }
in_front() { [ "$(xdotool getactivewindow 2>/dev/null)" = "$((16#$(window "$1" | cut -c3-)))" ]; }
# press FROM_RIGHT: a click on a button in the top row of the window, this far
# from its right edge.
press() {
  local at
  at=$(place)
  # shellcheck disable=SC2086
  set -- "$1" $at
  xdotool mousemove $(($2 + $4 - $1)) $(($3 + 28)) click 1
}
close=28 larger=64 bar=100
open_from_launcher() {
  xdotool key ctrl+space
  until_true 20 "visible 'Heem launcher'"
  sleep 1
  xdotool type 'talk to'
  sleep 1
  xdotool key Return
}

launcher() { visible 'Heem launcher'; }
measures() { xwininfo -id "$(window 'Heem launcher')" | awk '/Width|Height/{printf "%s%s", sep, $NF; sep=" "}'; }
# A list the device took from home earlier: home is out of reach. The app makes
# its table of lists from this saved log at every start.
sqlite3 "$db" "INSERT INTO log_read_positions VALUES ('household', 1);
  INSERT INTO saved_log_events (log_id, seq, event_kind, record_key, stored_at_ms, event_fields_json)
    VALUES ('household', 1, 'list.created', 'list:g', $(date +%s%3N),
      '{\"list_id\":\"g\",\"list_name\":\"Groceries\",\"list_kind\":\"checklist\"}');" || exit 2

start
until_true 60 launcher
sleep 4
check "the app opens the launcher, and no other window" \
  "launcher && ! visible Heem && ! visible 'Heem settings' && ! assistant"
check "it has the keyboard right after the start" "in_front 'Heem launcher'"
import -window root /out/start.png
# The launcher hears the core without a main window: it finds the list, and the
# window widens for it. Without an answer the last row, "Ask", opens the assistant.
xdotool type groceries
sleep 1
xdotool key Return
until_true 10 "[ \"\$(measures)\" = '760 560' ]"
check "a list of the device's copy opens in it" \
  "launcher && [ \"\$(measures)\" = '760 560' ] && ! assistant"
sleep 1
import -window root /out/list.png
xdotool key Escape
sleep 1
xdotool key Escape
until_true 10 "! launcher"
sleep 1

open_from_launcher
until_true 20 assistant
check "the launcher opens the assistant" "assistant && ! visible Heem"
assistant || { tail -30 ~/app.log; finish x11; }
sleep 2
check "it opens in the small size" "sized '300 380'"
check "it has the keyboard" "in_front 'Heem assistant'"
check "the small one does not stay on top" "! on_top"
edge=$(right_edge)
echo "note it opened at $(place)"
import -window root /out/small.png

press $bar
until_true 10 "sized '320 56'"
sleep 1
check "Only the bar: it becomes the bar" "sized '320 56'"
check "its right edge stays" "[ \$(right_edge) = $edge ]"
check "the bar stays on top" on_top
import -window root /out/bar.png

press $larger
until_true 10 "sized '300 380'"
check "Larger in the bar: the small one again" "sized '300 380'"
sleep 1
press $larger
until_true 10 "sized '720 480'"
sleep 1
check "Larger: the large one" "sized '720 480'"
check "its right edge stays" "[ \$(right_edge) = $edge ]"
import -window root /out/large.png
xdotool windowsize "$(window 'Heem assistant')" 420 640
sleep 1.5
check "a person can resize it" "sized '420 640'"
import -window root /out/large-tall.png

press $close
until_true 10 "! assistant"
check "Close hides it, and the app lives on" "! assistant && kill -0 $pid"
open_from_launcher
until_true 20 assistant
sleep 1
check "it opens again in the size used last" "sized '720 480'"
wmctrl -c 'Heem assistant'
until_true 10 "! assistant"
check "closing it with the desktop hides it too" "! assistant && kill -0 $pid"

# The launcher: a person drags its right edge. It loses no focus over that, so
# it stays open.
# Another window, behind all of the launcher.
xterm -title beside -geometry 210x60+0+0 >/dev/null 2>&1 &
until_true 10 "visible beside"
sleep 1
xdotool key ctrl+space
until_true 20 "launcher && [ \"\$(measures)\" = '440 500' ]"
sleep 1
check "the launcher opens at 440 by 500" "[ \"\$(measures)\" = '440 500' ]"
left=$(xwininfo -id "$(window 'Heem launcher')" | awk '/Absolute upper-left X/{print $NF}')
top=$(xwininfo -id "$(window 'Heem launcher')" | awk '/Absolute upper-left Y/{print $NF}')
xdotool mousemove $((left + 438)) $((top + 250)) mousedown 1
for step in 20 40 80 120 160; do
  xdotool mousemove $((left + 438 + step)) $((top + 250))
  sleep 0.1
done
xdotool mouseup 1
until_true 6 "[ \$(measures | cut -d' ' -f1) -gt 560 ]"
echo "note the launcher after the drag: $(measures)"
check "dragging its edge makes the launcher wider, and it stays open" \
  "launcher && [ \$(measures | cut -d' ' -f1) -gt 560 ]"
import -window root /out/launcher-wider.png
wider=$(measures)

settings() { visible 'Heem settings'; }
# press_in_settings X Y: a click at this place of the window.
press_in_settings() {
  local at
  at=$(xwininfo -id "$(window 'Heem settings')" | awk '/Absolute upper-left [XY]/{printf "%s ", $NF}')
  # shellcheck disable=SC2086
  set -- "$1" "$2" $at
  xdotool mousemove $(($1 + $3)) $(($2 + $4)) click 1
}
xdotool key ctrl+comma
until_true 20 settings
check "the settings open in a window of their own, and the launcher goes" "settings && ! launcher"
sleep 3
import -window root /out/settings.png
wmctrl -c 'Heem settings'
until_true 10 "! settings"
check "closing them with nothing changed asks nothing" "! settings && kill -0 $pid"
xdotool key ctrl+space
until_true 20 launcher
sleep 1
check "opened again the launcher has the width the person gave it" \
  "launcher && [ \"\$(measures)\" = '$wider' ]"
xdotool key ctrl+comma
until_true 20 settings
sleep 3
# "Dark", in the first row with three choices.
press_in_settings 800 287
sleep 1
wmctrl -c 'Heem settings'
sleep 2
import -window root /out/settings-asks.png
check "closing them with a change asks first" settings
xdotool key Escape
sleep 1
check "and Esc keeps the window" settings
$app >/dev/null 2>&1
until_true 20 launcher
check "the app's icon opens the launcher, also over the settings" "launcher && ! visible Heem"
sleep 1
# A click on the other window, so near the edge that it could be a drag.
sleep 1
right=$(xwininfo -id "$(window 'Heem launcher')" | awk '/Absolute upper-left X/{x=$NF} /Width/{print x + $NF}')
xdotool mousemove $((right + 4)) $((top + 250)) mousedown 1
sleep 0.3
xdotool mouseup 1
until_true 6 "! launcher"
check "a click just beside it closes the launcher" "! launcher"
finish x11
