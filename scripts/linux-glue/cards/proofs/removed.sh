#!/usr/bin/env bash
# A timer rings, and then the server says that it does not know this device, as
# after an admin removed it: the card goes, and a later timer does not ring.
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
make_server_key
seed 8 65

start
until_true 40 shown
check "the timer rings" shown
# Early in the run: the app waits longer between its later tries to connect.
bun /proofs/refusing-server.ts >~/server.log 2>&1 &
until_true 80 "grep -q 'credential: true' ~/server.log"
check "the server refuses the sign-in" "grep -q 'credential: true' ~/server.log"
sleep 2
check "the card goes" "! shown"
due=$(ask "SELECT next_due_at FROM timers WHERE timer_id='t65'")
until_true 120 "[ \$(date +%s%3N) -gt $((due + 3000)) ]"
check "a timer that falls due then does not ring" \
  "! shown && ! grep -q 'timer t65 rings' ~/app.log"
finish removed
