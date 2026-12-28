#!/usr/bin/env bash
# Wayland with the layer shell (Sway): the card is a layer surface, also over a
# full-screen window. Sway does not list layer surfaces, so the picture of the
# screen is asked.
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
seed 24

start
# The launcher opens. Without a keyboard, as here, it closes by itself.
until_true 30 "swaymsg -t get_tree | grep -q '\"name\": \"Heem launcher\"'"
sleep "$SECONDS_OPEN"
check "the app lives on with every window closed" "kill -0 $pid"
seen() { grim - | card_in_picture; }
check "no card before the ring" "! seen"
# Longer than the timer takes, also when the main window closed at once.
until_true 80 seen
check "the timer rings: the card shows" seen
sleep 1
grim /out/ringing.png
weston-terminal --fullscreen >/dev/null 2>&1 &
sleep 4
grim /out/full-screen.png
check "a full-screen window has the focus" "python3 /proofs/sway-focus.py | grep -qi terminal"
check "and the card is seen over it" seen
finish sway
