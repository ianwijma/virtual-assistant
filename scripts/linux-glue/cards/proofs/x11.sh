#!/usr/bin/env bash
# X11 with the window manager in $WM. The launcher closes, a timer rings: the
# card shows at the top right, takes no focus, and a click stops the ring. Then
# a second timer rings behind a full-screen window.
set -u
[ "${1:-}" = --inner ] || exec dbus-run-session -- bash "$0" --inner
. /proofs/common.sh
export DISPLAY=:99 GDK_BACKEND=x11 XDG_SESSION_TYPE=x11 XDG_CURRENT_DESKTOP="${WM%% *}"
export WEBKIT_DISABLE_COMPOSITING_MODE=1
Xvfb $DISPLAY -screen 0 1280x800x24 >/dev/null 2>&1 &
sleep 1
$WM >/dev/null 2>&1 &
sleep 2
unpack
seed 24 36

xterm -geometry 70x20+40+300 -T typing -e 'cat > ~/typed' &
start
launcher() {
  local id
  id=$(xwininfo -root -tree | grep '"Heem launcher"' | awk '{print $1}' | head -1)
  [ -n "$id" ] && xwininfo -id "$id" | grep -q IsViewable
}
until_true 30 launcher
sleep "$SECONDS_OPEN"
xdotool search --name '^typing$' windowactivate
until_true 6 "! launcher"
check "the app lives on with every window closed" "kill -0 $pid && ! launcher"
typing=$(xdotool getactivewindow)
focus_kept() { [ "$(xdotool getactivewindow)" = "$typing" ]; }

check "no card before the ring" "! shown"
until_true 60 shown
check "the timer rings: the card shows, with every window closed" shown
shown || finish x11
xwininfo -id "$(card)" | grep -E 'Absolute|Width|Height'
check "it ends at the right edge of the screen" \
  "[ \$(xwininfo -id \$(card) | awk '/Absolute upper-left X|Width/{sum += \$NF} END{print sum}') = 1280 ]"
sleep 1.5
import -window root /out/ringing.png
check "the keyboard stayed where it was" focus_kept
xdotool type hello
xdotool key Return
sleep 0.5
check "typing went on" "grep -q hello ~/typed"
xdotool mousemove 1100 60 click 1
until_true 8 "! shown"
check "a click stops the ring, and the window goes" "! shown && [ \"\$(rings)\" = 0 ]"
check "the click took no focus" focus_kept

xterm -bg black -T film -e 'sleep 100' &
sleep 1
wmctrl -r film -b add,fullscreen
until_true 60 shown
sleep 1.5
import -window root /out/full-screen.png
if [ "$WM" = openbox ]; then
  echo "known limit: openbox puts a full-screen window over the card (see desktop.md)"
else
  check "the card is seen over a full-screen window" "import -window root png:- | card_in_picture"
fi
finish x11
