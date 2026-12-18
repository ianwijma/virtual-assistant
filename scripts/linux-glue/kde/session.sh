#!/usr/bin/env bash
# Runs INSIDE the container. Usage: session.sh APP LOG_PATTERN TIMEOUT_SECONDS
# KDE Wayland test session: kwin_wayland --virtual + kglobalacceld +
# xdg-desktop-portal-kde. Runs APP and injects Ctrl+Space through KWin's
# org_kde_kwin_fake_input protocol (fake-input-key, built in the image), waits
# for LOG_PATTERN. (Ubuntu's KWin has no EIS service, so libei is not an option.)
set -u
here=$(cd "$(dirname "$0")" && pwd)
if [ "${1:-}" != "--inner" ]; then
  export XDG_RUNTIME_DIR=/tmp/runtime-tester
  mkdir -p "$XDG_RUNTIME_DIR" && chmod 700 "$XDG_RUNTIME_DIR"
  # Set before the bus starts, so D-Bus-activated services (the portal) see it.
  export XDG_CURRENT_DESKTOP=KDE XDG_SESSION_TYPE=wayland XDG_SESSION_DESKTOP=KDE
  # (KDE_FULL_SESSION + KDE_SESSION_VERSION together make kwin_wayland segfault here.)
  export LANG=C.UTF-8
  # kwin itself wakes the portal while it starts; the portal backend (Qt) then
  # needs to know the socket already.
  export WAYLAND_DISPLAY=wayland-0 QT_QPA_PLATFORM=wayland
  exec dbus-run-session -- "$0" --inner "$1" "$2" "${3:-60}"
fi
shift
APP=$1 PATTERN=$2 TIMEOUT=$3

trap 'kill $(jobs -p) 2>/dev/null' EXIT
LOG=/tmp/app.log; : >"$LOG"
# The portal only accepts a host app that has a desktop file for its app id. The
# real client writes its own; a probe needs one made for it.
case "$APP" in
  */heem-client) ;;
  *)
    mkdir -p ~/.local/share/applications
    printf '[Desktop Entry]\nType=Application\nName=Heem\nExec=/bin/true\n' \
      >~/.local/share/applications/app.heem.client.desktop ;;
esac

# Lets the plain fake-input-key client use KWin's fake-input protocol (test only).
KWIN_WAYLAND_NO_PERMISSION_CHECKS=1 kwin_wayland --virtual --width 1280 --height 800 --socket wayland-0 \
  >/tmp/kwin.log 2>&1 &
for _ in $(seq 100); do [ -S "$XDG_RUNTIME_DIR/wayland-0" ] && break; sleep 0.3; done
/usr/lib/x86_64-linux-gnu/libexec/kglobalacceld >/tmp/kglobalacceld.log 2>&1 &
sleep 2
env | grep -E '^(DBUS_|XDG_|WAYLAND_|QT_|KDE_)' | sed 's/^/export /' >/tmp/session.env
[ -n "${HEEM_KEEP:-}" ] && sleep infinity

"$here/approve-dialog.sh" >/tmp/approve.log 2>&1 &

[ -z "${HEEM_CLIENT_FAKE:-}" ] && unset HEEM_CLIENT_FAKE
"$APP" >"$LOG" 2>&1 &
APP_PID=$!
sleep "${HEEM_SETTLE_SECONDS:-8}"

deadline=$((SECONDS + TIMEOUT))
while [ $SECONDS -lt $deadline ]; do
  fake-input-key >>/tmp/inject.log 2>&1
  sleep 1
  if grep -q -- "$PATTERN" "$LOG"; then
    echo "PASS kde: saw '$PATTERN'"
    exit 0
  fi
done
echo "FAIL kde: '$PATTERN' not seen in ${TIMEOUT}s"
for f in "$LOG" /tmp/inject.log /tmp/approve.log /tmp/kwin.log /tmp/kglobalacceld.log; do
  echo "--- $f ---"; tail -25 "$f"
done
exit 1
