#!/usr/bin/env bash
# Wayland without the layer shell (Weston), as GNOME: the cards have no window of
# their own, so a ringing timer is a system notification.
set -u
[ "${1:-}" = --inner ] || exec dbus-run-session -- bash "$0" --inner
. /proofs/common.sh
export XDG_RUNTIME_DIR=/tmp/run XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=weston
mkdir -p -m 700 $XDG_RUNTIME_DIR
python3 /proofs/notification-owner.py >~/shown.log 2>&1 &
weston --backend=headless --renderer=pixman --socket=wayland-9 --width=1280 --height=800 \
  --idle-time=0 >~/weston.log 2>&1 &
until_true 20 "[ -S $XDG_RUNTIME_DIR/wayland-9 ]"
export WAYLAND_DISPLAY=wayland-9 GDK_BACKEND=wayland WEBKIT_DISABLE_COMPOSITING_MODE=1
unpack
seed 18

start
until_true 80 "grep -q '^shown 1' ~/shown.log"
check "the timer rings: a system notification" "grep -q '^shown 1 Pasta' ~/shown.log"
check "the main window has the cards" "grep -q 'the main window has them' ~/app.log"
until_true 30 "grep -q '^shown 2' ~/shown.log"
check "closed by the desktop: it shows again" "grep -q '^shown 2 Pasta' ~/shown.log"
check "and it still rings" "[ \"\$(rings)\" = 1 ]"
until_true 12 "[ \"\$(rings)\" = 0 ]"
check "closed by the person: the ring stops" "[ \"\$(rings)\" = 0 ]"
cat ~/shown.log
finish weston
