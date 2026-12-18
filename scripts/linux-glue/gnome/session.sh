#!/usr/bin/env bash
# Runs INSIDE the container. Usage: session.sh APP LOG_PATTERN TIMEOUT_SECONDS
# Headless GNOME Shell (Wayland) + xdg-desktop-portal(-gnome), runs APP, injects
# Ctrl+Space inside the shell (inject-key.sh), waits for LOG_PATTERN.
# APP may be the real client or a probe (/glue/../portal-probe.py is mounted at /probe).
set -u
here=$(cd "$(dirname "$0")" && pwd)
if [ "${1:-}" != "--inner" ]; then
  export XDG_RUNTIME_DIR=/tmp/runtime-tester
  mkdir -p "$XDG_RUNTIME_DIR" && chmod 700 "$XDG_RUNTIME_DIR"
  # Set before the bus starts, so D-Bus-activated services (the portal) see it.
  export XDG_CURRENT_DESKTOP=GNOME XDG_SESSION_TYPE=wayland XDG_SESSION_DESKTOP=gnome
  exec dbus-run-session -- "$0" --inner "$1" "$2" "${3:-60}"
fi
shift
APP=$1 PATTERN=$2 TIMEOUT=$3

trap 'kill $(jobs -p) 2>/dev/null' EXIT
LOG=/tmp/app.log; : >"$LOG"
export GSETTINGS_BACKEND=memory
# The portal only accepts a host app that has a desktop file for its app id. The
# real client writes its own; a probe needs one made for it.
case "$APP" in
  */heem-client) ;;
  *)
    mkdir -p ~/.local/share/applications
    printf '[Desktop Entry]\nType=Application\nName=Heem\nExec=/bin/true\n' \
      >~/.local/share/applications/app.heem.client.desktop ;;
esac
export MUTTER_DEBUG_DUMMY_MODE_SPECS=1280x800
export LIBGL_ALWAYS_SOFTWARE=1

# gnome-shell insists on a system bus (time limits manager). A private, empty one
# run as this user is enough; nothing here touches the host's system bus.
dbus-daemon --session --address="unix:path=$XDG_RUNTIME_DIR/system-bus" \
  --nofork --nopidfile >/tmp/system-bus.log 2>&1 &
export DBUS_SYSTEM_BUS_ADDRESS="unix:path=$XDG_RUNTIME_DIR/system-bus"
sleep 0.5

gnome-shell --headless --wayland --no-x11 --unsafe-mode \
  --virtual-monitor 1280x800 >/tmp/gnome-shell.log 2>&1 &
for _ in $(seq 100); do
  [ -S "$XDG_RUNTIME_DIR/wayland-0" ] && gdbus call --session --dest org.gnome.Shell \
    --object-path /org/gnome/Shell --method org.gnome.Shell.Eval "1" >/dev/null 2>&1 && break
  sleep 0.3
done
export WAYLAND_DISPLAY=wayland-0
# For debugging: HEEM_KEEP=1 keeps the session up; `docker exec` then sources this.
env | grep -E '^(DBUS_|XDG_|WAYLAND_)' | sed 's/^/export /' >/tmp/session.env
dbus-update-activation-environment WAYLAND_DISPLAY XDG_CURRENT_DESKTOP \
  XDG_SESSION_TYPE XDG_SESSION_DESKTOP XDG_RUNTIME_DIR
[ -n "${HEEM_KEEP:-}" ] && sleep infinity

# Portal: started by D-Bus activation on the first call. The approval dialog is
# handled below by the dialog-approver loop.
"$here/approve-dialog.sh" >/tmp/approve.log 2>&1 &

[ -z "${HEEM_CLIENT_FAKE:-}" ] && unset HEEM_CLIENT_FAKE
"$APP" >"$LOG" 2>&1 &
APP_PID=$!
sleep "${HEEM_SETTLE_SECONDS:-8}"

deadline=$((SECONDS + TIMEOUT))
while [ $SECONDS -lt $deadline ]; do
  # Not while the approval dialog is up: Space would press its focused row and
  # open the "Set Shortcut" dialog over the Add button. The approver closes it.
  if gdbus call --session --dest org.gnome.Shell --object-path /org/gnome/Shell \
    --method org.gnome.Shell.Eval "global.get_window_actors().some(a =>
      a.meta_window.get_title() === 'Add Keyboard Shortcuts')" 2>/dev/null | grep -q "'true'"; then
    sleep 1
    continue
  fi
  "$here/inject-key.sh" >>/tmp/inject.log 2>&1
  sleep 1
  if grep -q -- "$PATTERN" "$LOG"; then
    echo "PASS gnome: saw '$PATTERN'"
    exit 0
  fi
done
echo "FAIL gnome: '$PATTERN' not seen in ${TIMEOUT}s"
for f in "$LOG" /tmp/inject.log /tmp/approve.log /tmp/gnome-shell.log; do
  echo "--- $f ---"; tail -25 "$f"
done
exit 1
