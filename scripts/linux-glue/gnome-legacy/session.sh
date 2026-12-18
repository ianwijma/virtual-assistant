#!/usr/bin/env bash
# Runs inside the GNOME 42 container (see ../gnome-extension-legacy-proof.sh), as an
# ordinary user, on a private session bus. Shows, for the legacy extension build, that
#   (a) `app.heem.Shell` answers Version while the extension is enabled,
#   (b) `org.freedesktop.Notifications` has no owner while it is enabled,
#   (c) it returns to GNOME when the extension is disabled, and
#   (d) the same hand-back works when an app holds the name with AllowReplacement
#       (a stand-in owner plays the Heem client), and the extension's own
#       interface is gone afterwards.
set -euo pipefail

UUID="shell@app.heem.client"
LOG="$HOME/gnome-shell.log"

if [[ "${1:-}" != "--inside" ]]; then
  mkdir -p "$HOME/.local/share/gnome-shell/extensions"
  cp -r /extension "$HOME/.local/share/gnome-shell/extensions/$UUID"
  export XDG_RUNTIME_DIR="$HOME/runtime" GSETTINGS_BACKEND=keyfile
  mkdir -p "$XDG_RUNTIME_DIR" && chmod 700 "$XDG_RUNTIME_DIR"
  Xvfb :99 -screen 0 1280x800x24 >"$HOME/xvfb.log" 2>&1 &
  export DISPLAY=:99
  for _ in $(seq 1 50); do [[ -e /tmp/.X11-unix/X99 ]] && break; sleep 0.2; done
  dbus-daemon --config-file=/glue/system-bus.conf --fork
  export DBUS_SYSTEM_BUS_ADDRESS="unix:path=$HOME/system-bus.sock"
  exec dbus-run-session -- "${BASH_SOURCE[0]}" --inside
fi

owner() { gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus \
  --method org.freedesktop.DBus.GetNameOwner "$1" 2>/dev/null || true; }
has_owner() { [[ -n "$(owner "$1")" ]]; }
no_owner() { ! has_owner "$1"; }
wait_for() { # description, command...
  local what="$1"; shift
  for _ in $(seq 1 100); do "$@" && return 0; sleep 0.3; done
  echo "FAIL: timed out waiting for $what" >&2
  gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus \
    --method org.freedesktop.DBus.ListNames >&2 || true
  tail -30 "$LOG" >&2; exit 1
}
fail() { echo "FAIL: $*" >&2; tail -20 "$LOG" >&2; exit 1; }
# Which process owns the name: "shell", "helper" (org.gnome.Shell.Notifications) or "other".
who_owns() {
  local name_owner helper_owner shell_owner
  name_owner="$(owner org.freedesktop.Notifications)"
  [[ -z "$name_owner" ]] && { echo none; return; }
  helper_owner="$(owner org.gnome.Shell.Notifications)"
  shell_owner="$(owner org.gnome.Shell)"
  if [[ "$name_owner" == "$shell_owner" ]]; then echo shell
  elif [[ "$name_owner" == "$helper_owner" ]]; then echo helper
  else echo other; fi
}

gsettings set org.gnome.shell disable-user-extensions false
gsettings set org.gnome.shell enabled-extensions "[]"

gnome-shell --x11 >"$LOG" 2>&1 &
SHELL_PID=$!
trap 'kill $SHELL_PID $STANDIN_PID 2>/dev/null || true' EXIT
STANDIN_PID=

wait_for "GNOME Shell to own org.gnome.Shell" has_owner org.gnome.Shell
wait_for "GNOME to own org.freedesktop.Notifications" has_owner org.freedesktop.Notifications
echo "gnome-shell: $(gnome-shell --version)"
echo "before enabling: org.freedesktop.Notifications is owned by: $(who_owns)"

gnome-extensions enable "$UUID"
wait_for "the extension to own app.heem.Shell" has_owner app.heem.Shell

echo "(a) app.heem.Shell Version:"
gdbus call --session --dest app.heem.Shell --object-path /app/heem/Shell \
  --method org.freedesktop.DBus.Properties.Get app.heem.Shell Version | tee "$HOME/version.txt"
grep -q "uint32 1" "$HOME/version.txt" || fail "app.heem.Shell did not answer Version 1"

wait_for "org.freedesktop.Notifications to be released" no_owner org.freedesktop.Notifications
echo "(b) enabled: org.freedesktop.Notifications has no owner"

gnome-extensions disable "$UUID"
wait_for "GNOME to take the notifications name back" has_owner org.freedesktop.Notifications
echo "(c) disabled: org.freedesktop.Notifications is owned by: $(who_owns)"
no_owner app.heem.Shell || fail "app.heem.Shell still has an owner after disabling"

# (d) The Heem client owns the name with AllowReplacement while the extension is enabled.
# Disabling the extension must take it back from that owner.
gnome-extensions enable "$UUID"
wait_for "the extension to own app.heem.Shell" has_owner app.heem.Shell
wait_for "org.freedesktop.Notifications to be released" no_owner org.freedesktop.Notifications
python3 /standin-notification-owner.py &
STANDIN_PID=$!
wait_for "the stand-in owner to own the name" has_owner org.freedesktop.Notifications
standin="$(owner org.freedesktop.Notifications)"
gnome-extensions disable "$UUID"
for _ in $(seq 1 100); do
  [[ "$(who_owns)" == shell || "$(who_owns)" == helper ]] && break
  sleep 0.3
done
echo "(d) stand-in owner held the name, extension disabled: owner is now: $(who_owns)"
[[ "$(who_owns)" == shell || "$(who_owns)" == helper ]] || fail "GNOME did not take the name from the stand-in owner"
[[ "$(owner org.freedesktop.Notifications)" != "$standin" ]] || fail "stand-in owner still has the name"
no_owner app.heem.Shell || fail "app.heem.Shell still has an owner after disabling"

# (e) Disabling right after enabling, while the helper's kill may still be under way,
# must still end with a real owner of the name.
kill "$STANDIN_PID" 2>/dev/null || true
STANDIN_PID=
gnome-extensions enable "$UUID"
wait_for "the extension to own app.heem.Shell" has_owner app.heem.Shell
gnome-extensions disable "$UUID"
sleep 4
echo "(e) quick disable: owner is now: $(who_owns)"
[[ "$(who_owns)" == shell || "$(who_owns)" == helper ]] || fail "no owner after a quick disable"

# (f) Disable and enable at once: the helper restart of the disable must not run
# while the extension is enabled again.
gnome-extensions enable "$UUID"
wait_for "the extension to own app.heem.Shell" has_owner app.heem.Shell
wait_for "org.freedesktop.Notifications to be released" no_owner org.freedesktop.Notifications
gnome-extensions disable "$UUID"
gnome-extensions enable "$UUID"
sleep 4
echo "(f) disable then enable at once: owner is now: $(who_owns)"
has_owner app.heem.Shell || fail "extension not enabled after disable then enable"
no_owner org.freedesktop.Notifications || fail "the name has an owner while the extension is enabled"

echo "PASS"
