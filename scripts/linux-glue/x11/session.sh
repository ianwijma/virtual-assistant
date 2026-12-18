#!/usr/bin/env bash
# Runs INSIDE the container. Usage: session.sh APP LOG_PATTERN TIMEOUT_SECONDS
# Starts Xvfb + openbox under dbus-run-session, runs APP, injects Ctrl+Space with
# xdotool (XTEST, only inside this private X server), waits for LOG_PATTERN on
# the app's stderr/stdout. Exit 0 when seen, 1 otherwise.
set -u
if [ "${1:-}" != "--inner" ]; then
  exec dbus-run-session -- "$0" --inner "$1" "$2" "${3:-30}"
fi
shift
APP=$1 PATTERN=$2 TIMEOUT=$3

trap 'kill $(jobs -p) 2>/dev/null' EXIT
LOG=/tmp/app.log
: >"$LOG"
export DISPLAY=:99
unset WAYLAND_DISPLAY
export GDK_BACKEND=x11
export XDG_SESSION_TYPE=x11
export XDG_CURRENT_DESKTOP=openbox

Xvfb "$DISPLAY" -screen 0 1280x800x24 >/tmp/xvfb.log 2>&1 &
for _ in $(seq 50); do xdpyinfo >/dev/null 2>&1 && break; sleep 0.2; done
openbox >/tmp/openbox.log 2>&1 &
sleep 1

[ -z "${HEEM_CLIENT_FAKE:-}" ] && unset HEEM_CLIENT_FAKE
"$APP" >"$LOG" 2>&1 &
APP_PID=$!
sleep "${HEEM_SETTLE_SECONDS:-3}"

deadline=$((SECONDS + TIMEOUT))
while [ $SECONDS -lt $deadline ]; do
  xdotool key --clearmodifiers ctrl+space
  if grep -q -- "$PATTERN" "$LOG"; then
    echo "PASS x11: saw '$PATTERN'"
    kill "$APP_PID" 2>/dev/null
    exit 0
  fi
  sleep 1
done
echo "FAIL x11: '$PATTERN' not seen in ${TIMEOUT}s"
echo "--- app log ---"; tail -40 "$LOG"
kill "$APP_PID" 2>/dev/null
exit 1
