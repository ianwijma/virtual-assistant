#!/usr/bin/env bash
# X11 with the window manager in $WM, and a sound server without a real device.
# The app starts as at login: no window. A talk key shows the bar by itself, the
# tray says why nothing is heard, and a second start opens the launcher. Home
# is out of reach the whole time.
set -u
[ "${1:-}" = --inner ] || exec dbus-run-session -- bash "$0" --inner
. /proofs/common.sh
export DISPLAY=:99 GDK_BACKEND=x11 XDG_SESSION_TYPE=x11 XDG_CURRENT_DESKTOP="${WM%% *}"
export WEBKIT_DISABLE_COMPOSITING_MODE=1
export XDG_RUNTIME_DIR=/tmp/runtime
mkdir -pm 700 $XDG_RUNTIME_DIR
DBUS_SYSTEM_BUS_ADDRESS=$(dbus-daemon --session --fork --print-address)
export DBUS_SYSTEM_BUS_ADDRESS
Xvfb $DISPLAY -screen 0 1280x800x24 >/dev/null 2>&1 &
sleep 1
xsetroot -solid '#6d8db0' 2>/dev/null
$WM >/dev/null 2>&1 &
python3 /window/login1.py >/tmp/login1.log 2>&1 &
unpack
seed

window() { xwininfo -root -tree | grep "\"$1\"" | awk '{print $1}' | head -1; }
visible() { [ -n "$(window "$1")" ] && xwininfo -id "$(window "$1")" | grep -q IsViewable; }
assistant() { visible 'Heem assistant'; }
sized() { xwininfo -id "$(window 'Heem assistant')" | grep -q -- "-geometry $1"; }
tray_says() { python3 /window/tray_lines.py 2>/dev/null | grep -qx "$1"; }
autostart=~/.config/autostart/app.heem.client.desktop

check "without a signed-in person nothing starts at login" "[ ! -e $autostart ]"
# As at login. The sound server comes up a little later, as it may there.
$app --in-tray >~/app.log 2>&1 &
pid=$!
sleep 8
sound_server() {
  pulseaudio -n --daemonize --exit-idle-time=-1 -L module-native-protocol-unix \
    -L 'module-null-sink sink_name=quiet' >>/tmp/pulse.log 2>&1
}
# The answers and the app's own sounds each have a speaker, and each says it.
speaker_found() { [ "$(grep -c 'the speaker is back' ~/app.log)" -ge "$1" ]; }
sound_server
until_true 60 "[ -n \"\$(window 'Heem launcher')\" ]"
sleep 3
check "at login no window opens" \
  "kill -0 $pid && ! visible Heem && ! visible 'Heem launcher' && ! assistant"
check "both speakers are found once the sound server runs" "until_true 40 'speaker_found 2'"
until_true 20 "[ -s $autostart ]"
check "the app starts at login from now on" "grep -q -- ' --in-tray$' $autostart"
check "that is switched on" "grep -qx Hidden=false $autostart"
away='Listening is off: cannot reach home'
check "the tray says that home is out of reach" "tray_says '$away'"
touch /tmp/locked
check "the tray says that the computer is locked" \
  "until_true 6 \"tray_says 'Listening is off: the computer is locked'\""
rm /tmp/locked
check "and that it is not any more" "until_true 6 \"tray_says '$away'\""
python3 /window/tray_lines.py 2>&1 | sed 's/^/note tray: /'

xterm -geometry 60x10+100+300 -title Typing >/dev/null 2>&1 &
until_true 10 "visible Typing"
wmctrl -a Typing
sleep 1
before=$(xdotool getactivewindow)
$app --toggle-microphone >/dev/null 2>&1
until_true 10 assistant
check "a talk key shows the bar, with every window closed" "assistant && ! visible Heem"
check "it is the bar" "sized 320x56"
check "it does not take the keyboard" "[ \$(xdotool getactivewindow) = $before ]"
sleep 1
import -window root /out/sign.png

# Every sound device goes away, and comes back. Nobody presses anything.
gone='Listening is off: the microphone is not available'
pulseaudio --kill
check "the tray says that the microphone is gone" "until_true 15 \"tray_says '$gone'\""
import -window root /out/no-microphone.png
sleep 3
sound_server
check "the microphone is found again" "until_true 30 \"tray_says '$away'\""
check "and so are both speakers" "until_true 40 'speaker_found 4'"

$app --toggle-microphone >/dev/null 2>&1
until_true 10 "! assistant"
check "the bar goes when it is done" "! assistant"

$app >/dev/null 2>&1
until_true 20 "visible 'Heem launcher'"
check "starting the app again opens the launcher" "visible 'Heem launcher' && ! visible Heem"
finish signs
