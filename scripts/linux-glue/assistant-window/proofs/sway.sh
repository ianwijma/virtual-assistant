#!/usr/bin/env bash
# Wayland (Sway). The desktop places the window; this checks that it opens from
# the launcher, changes its size and closes, and has the app's own id. A
# headless Sway has no pointer, so the buttons are used with the keyboard.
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
# A headless Sway has a keyboard only while wtype runs, and without one no window
# has the focus: the launcher then closes. So one call types everything.
# press TABS: the button that many Tabs further, with Enter.
press() {
  local keys=(-s 300)
  for _ in $(seq "$1"); do keys+=(-k Tab -s 200); done
  wtype "${keys[@]}" -k Return -s 800
  sleep 1
}
open_from_launcher() {
  $app --open-launcher >/dev/null 2>&1 &
  until_true 30 "visible 'Heem launcher'"
  sleep 1
  wtype -s 300 'talk to' -s 1000 -k Return -s 500
}

start
# The launcher shows, and may close by itself at once: see above.
until_true 60 "grep -q . ~/app.log && [ -n \"\$(of 'Heem launcher' .id)\" ]"
sleep 6
check "the app opens no main window" "! visible Heem"
wtype -s 300 -k Escape -s 300
sleep 1
open_from_launcher
until_true 20 assistant
check "the launcher opens the assistant" "assistant && ! visible Heem"
assistant || { tail -30 ~/app.log; grim /out/none.png; finish sway; }
sleep 2
check "it has the app's id" "[ \"\$(of 'Heem assistant' .app_id)\" = app.heem.client ]"
check "it opens in the small size" "[ \"\$(size)\" = '300 380' ]"
grim /out/small.png
# While home is away nothing can be started, so "Only the bar" is the first.
press 1
echo "note the bar is $(size)"
check "Only the bar: it becomes the bar" "[ \"\$(size)\" = '320 56' ]"
grim /out/bar.png
press 1
echo "note after Larger it is $(size)"
check "Larger in the bar: the small one again" "[ \"\$(size)\" = '300 380' ]"
press 2
echo "note large is $(size)"
check "Larger: the large one" "[ \"\$(size)\" = '720 480' ]"
grim /out/large.png
swaymsg '[title="^Heem assistant$"] kill' >/dev/null
sleep 1.5
check "closing it hides it, and the app lives on" "! assistant && kill -0 $pid"
finish sway
