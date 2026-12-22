#!/usr/bin/env bash
# Runs desktop-proof.sh in a network namespace of its own, with only loopback:
# the stub AI needs Ollama's port, which a real Ollama on the machine holds, and
# nothing of the run can reach the network. The sound still goes through the
# person's own PipeWire, which is a socket file.
#
#   VARIANT=after bash scripts/voice-enrolment-proof/in-namespace.sh
#
# DRIVERS (default ~/heem-drivers) holds what is not installed on the system:
#   bin/tauri-driver   cargo install tauri-driver --root "$DRIVERS"
#   root/              apt-get download webkit2gtk-driver sqlite3, then dpkg-deb -x
#   wm/                apt-get download openbox libobrender32v5 libobt2v5 libimlib2, the same
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
DRIVERS="${DRIVERS:-$HOME/heem-drivers}"
export PATH="$PATH:$DRIVERS/root/usr/bin"
export TAURI_DRIVER="${TAURI_DRIVER:-$DRIVERS/bin/tauri-driver}"
if [ -z "${WEBKIT_WEBDRIVER:-}" ]; then
  WEBKIT_WEBDRIVER="$(command -v WebKitWebDriver)"
fi
export WEBKIT_WEBDRIVER
if [ -z "${WINDOW_MANAGER:-}" ] && [ -x "$DRIVERS/wm/usr/bin/openbox" ]; then
  export WINDOW_MANAGER="$DRIVERS/wm/usr/bin/openbox"
  export WINDOW_MANAGER_ARGS="--config-file $DRIVERS/wm/etc/xdg/openbox/rc.xml"
  export WINDOW_MANAGER_LIBS="$DRIVERS/wm/usr/lib/x86_64-linux-gnu"
  export WINDOW_MANAGER_DATA="$DRIVERS/wm/usr/share" # its theme, without which it quits
fi
# Built out here: a first build downloads sources, which the namespace cannot.
(cd "$here/../.." && cargo build -p heem-server)

# Back to the person's own user id inside: D-Bus refuses "root" of a namespace,
# and an app that cannot read the lock state keeps the microphone closed. The
# screen of the person's session must stay unlocked during the run. A session
# bus of its own and no GNOME desktop name keep the app from changing the
# person's desktop (tray, notifications, GNOME extension, shortcuts).
unset XDG_CURRENT_DESKTOP XDG_SESSION_DESKTOP DESKTOP_SESSION
exec unshare -rn bash -c 'ip link set lo up &&
  exec unshare -U --map-user="$2" --map-group="$3" dbus-run-session -- bash "$1"' \
  _ "$here/desktop-proof.sh" "$(id -u)" "$(id -g)"
