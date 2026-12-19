#!/usr/bin/env bash
# Proof for the GNOME extension (GNOME 45+ build): in an isolated headless GNOME
# Shell on a private session bus, with HOME and the XDG folders in a temporary
# folder, it shows that
#   (a) `app.heem.Shell` answers while the extension is enabled,
#   (b) `org.freedesktop.Notifications` has no owner while it is enabled, and
#       is GNOME Shell's again after the extension is disabled.
# It never touches the session bus or the home folder of the person running it.
#
# Usage: scripts/linux-glue/gnome-extension-proof.sh
set -euo pipefail

UUID="shell@app.heem.client"
REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

if [[ "${1:-}" != "--inside" ]]; then
  SANDBOX="$(mktemp -d)"
  # The document portal mounts a FUSE folder in the runtime folder: unmount it first.
  trap 'fusermount -u "$SANDBOX/runtime/doc" 2>/dev/null; rm -rf "$SANDBOX" 2>/dev/null || true' EXIT
  mkdir -p "$SANDBOX/home" "$SANDBOX/data/gnome-shell/extensions" "$SANDBOX/config" "$SANDBOX/runtime"
  chmod 700 "$SANDBOX/runtime"
  cp -r "$REPO/apps/client/gnome-extension/esm" "$SANDBOX/data/gnome-shell/extensions/$UUID"
  # Not `exec`: the trap above must run afterwards.
  env -i PATH="$PATH" HOME="$SANDBOX/home" XDG_DATA_HOME="$SANDBOX/data" \
    XDG_CONFIG_HOME="$SANDBOX/config" XDG_RUNTIME_DIR="$SANDBOX/runtime" \
    XDG_CACHE_HOME="$SANDBOX/cache" XDG_DATA_DIRS="/usr/local/share:/usr/share" \
    GSETTINGS_BACKEND=keyfile SANDBOX="$SANDBOX" \
    dbus-run-session -- "${BASH_SOURCE[0]}" --inside
  exit $?
fi

# From here on we are inside the private session bus.
LOG="$SANDBOX/gnome-shell.log"
owner() { gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus \
  --method org.freedesktop.DBus.GetNameOwner "$1" 2>/dev/null || true; }
has_owner() { [[ -n "$(owner "$1")" ]]; }
no_owner() { ! has_owner "$1"; }
wait_for() { # description, command...
  local what="$1"; shift
  for _ in $(seq 1 100); do "$@" && return 0; sleep 0.3; done
  echo "FAIL: timed out waiting for $what" >&2; tail -30 "$LOG" >&2; exit 1
}
fail() { echo "FAIL: $*" >&2; exit 1; }

gsettings set org.gnome.shell disable-user-extensions false
gsettings set org.gnome.shell enabled-extensions "['$UUID']"

gnome-shell --headless --wayland --no-x11 --virtual-monitor 1280x800 >"$LOG" 2>&1 &
SHELL_PID=$!
trap 'kill $SHELL_PID 2>/dev/null || true; wait $SHELL_PID 2>/dev/null || true' EXIT

wait_for "GNOME Shell to own org.gnome.Shell" has_owner org.gnome.Shell
wait_for "the extension to own app.heem.Shell" has_owner app.heem.Shell

echo "gnome-shell: $(gnome-shell --version)"
echo "(a) app.heem.Shell Version:"
gdbus call --session --dest app.heem.Shell --object-path /app/heem/Shell \
  --method org.freedesktop.DBus.Properties.Get app.heem.Shell Version \
  | tee "$SANDBOX/version.txt"
grep -q "uint32 1" "$SANDBOX/version.txt" || fail "app.heem.Shell did not answer Version 1"

echo "(b) enabled: owner of org.freedesktop.Notifications = '$(owner org.freedesktop.Notifications)'"
has_owner org.freedesktop.Notifications && fail "Notifications still has an owner while enabled"

gnome-extensions disable "$UUID"
wait_for "GNOME Shell to take the notifications name back" has_owner org.freedesktop.Notifications
echo "(b) disabled: owner of org.freedesktop.Notifications = $(owner org.freedesktop.Notifications)"
has_owner app.heem.Shell && fail "app.heem.Shell still has an owner after disabling"

# (c) The Heem client owns the name with AllowReplacement while the extension is
# enabled. Disabling the extension must take it back from that owner.
gnome-extensions enable "$UUID"
wait_for "the extension to own app.heem.Shell" has_owner app.heem.Shell
wait_for "org.freedesktop.Notifications to be released" no_owner org.freedesktop.Notifications
python3 "$REPO/scripts/linux-glue/standin-notification-owner.py" &
STANDIN_PID=$!
trap 'kill $SHELL_PID $STANDIN_PID 2>/dev/null || true; wait $SHELL_PID 2>/dev/null || true' EXIT
wait_for "the stand-in owner to own the name" has_owner org.freedesktop.Notifications
standin="$(owner org.freedesktop.Notifications)"
gnome-extensions disable "$UUID"
taken_from_standin() { local o; o="$(owner org.freedesktop.Notifications)"; [[ -n "$o" && "$o" != "$standin" ]]; }
wait_for "GNOME to take the name from the stand-in owner" taken_from_standin
now="$(owner org.freedesktop.Notifications)"
echo "(c) stand-in owner held the name, extension disabled: owner is now = $now"
[[ -n "$now" && "$now" != "$standin" ]] || fail "GNOME did not take the name from the stand-in owner"
has_owner app.heem.Shell && fail "app.heem.Shell still has an owner after disabling"

# (d) Disabling right after enabling, while the helper's kill may still be under way,
# must still end with a real owner of the name.
kill "$STANDIN_PID" 2>/dev/null || true
gnome-extensions enable "$UUID"
wait_for "the extension to own app.heem.Shell" has_owner app.heem.Shell
gnome-extensions disable "$UUID"
sleep 4
echo "(d) quick disable: owner is now = $(owner org.freedesktop.Notifications)"
has_owner org.freedesktop.Notifications || fail "no owner after a quick disable"

# (e) Disable and enable at once: the helper restart of the disable must not run
# while the extension is enabled again.
gnome-extensions enable "$UUID"
wait_for "the extension to own app.heem.Shell" has_owner app.heem.Shell
wait_for "org.freedesktop.Notifications to be released" no_owner org.freedesktop.Notifications
gnome-extensions disable "$UUID"
gnome-extensions enable "$UUID"
sleep 4
echo "(e) disable then enable at once: owner is now = '$(owner org.freedesktop.Notifications)'"
has_owner app.heem.Shell || fail "extension not enabled after disable then enable"
has_owner org.freedesktop.Notifications && fail "helper owns the name while the extension is enabled"

echo "PASS"
