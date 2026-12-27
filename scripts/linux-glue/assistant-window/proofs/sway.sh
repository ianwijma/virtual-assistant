#!/usr/bin/env bash
# Wayland (Sway). The desktop places the window; this checks that it opens from
# the launcher, changes its size and closes, and has the app's own id.
set -u
[ "${1:-}" = --inner ] || exec dbus-run-session -- bash "$0" --inner
. /proofs/common.sh
export XDG_RUNTIME_DIR=/tmp/run XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=sway
mkdir -p -m 700 $XDG_RUNTIME_DIR
export WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1
printf 'output * resolution 1280x800\noutput * bg #6d8db0 solid_color\n' >~/sway.conf
sway -c ~/sway.conf >~/sway.log 2>&1 &
until_true 20 "ls $XDG_RUNTIME_DIR/wayland-? >/dev/null 2>&1"
WAYLAND_DISPLAY=$(basename "$(ls $XDG_RUNTIME_DIR/wayland-? | head -1)")
SWAYSOCK=$(ls $XDG_RUNTIME_DIR/sway-ipc.*.sock | head -1)
export WAYLAND_DISPLAY SWAYSOCK GDK_BACKEND=wayland WEBKIT_DISABLE_COMPOSITING_MODE=1
unpack
seed

# One value of the window with this title.
of() { swaymsg -t get_tree | jq -r --arg title "$1" "first(.. | objects | select(.name? == \$title and .pid?)) | $2"; }
visible() { [ "$(of "$1" .visible)" = true ]; }
assistant() { visible 'Heem assistant'; }
size() { of 'Heem assistant' '"\(.window_rect.width) \(.window_rect.height)"'; }
# press FROM_RIGHT: a click on a button in the top row of the window.
press() {
  local at
  at=$(of 'Heem assistant' "\"\\(.rect.x + .window_rect.x + .window_rect.width - $1) \\(.rect.y + .window_rect.y + 28)\"")
  swaymsg "seat - cursor set $at" >/dev/null
  swaymsg 'seat - cursor press button1' >/dev/null
  swaymsg 'seat - cursor release button1' >/dev/null
}
open_from_launcher() {
  $app --open-launcher >/dev/null 2>&1 &
  until_true 30 "visible 'Heem launcher'"
  sleep 1
  wtype 'talk to'
  sleep 1
  wtype -k Return
}

start
until_true 60 "visible Heem"
sleep 4
swaymsg '[title="^Heem$"] kill' >/dev/null
sleep 1
open_from_launcher
until_true 20 assistant
check "the launcher opens it, with the main window closed" "assistant && ! visible Heem"
assistant || { tail -30 ~/app.log; grim /out/none.png; finish sway; }
sleep 2
check "it has the app's id" "[ \"\$(of 'Heem assistant' .app_id)\" = app.heem.client ]"
echo "note small is $(size)"
check "it opens in the small size" "[ \"\$(size)\" = '300 380' ]"
grim /out/small.png
press 100
sleep 2
echo "note the bar is $(size)"
check "Only the bar: it becomes the bar" "[ \"\$(size)\" = '300 56' ]"
grim /out/bar.png
press 64
sleep 2
press 64
sleep 2
echo "note large is $(size)"
check "Larger, twice: the large one" "[ \"\$(size)\" = '680 440' ]"
grim /out/large.png
press 28
sleep 1.5
check "Close hides it, and the app lives on" "! assistant && kill -0 $pid"
finish sway
