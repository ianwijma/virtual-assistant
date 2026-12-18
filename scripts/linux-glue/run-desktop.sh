#!/usr/bin/env bash
# Host side. Usage: run-desktop.sh DESKTOP APP LOG_PATTERN [TIMEOUT_SECONDS]
#   DESKTOP: x11 | gnome | kde
#   APP: path to the app binary (or probe script) on the host; mounted read-only
#   LOG_PATTERN: text (grep) that must show up in the app's output
# Builds the desktop's image, runs it as an ordinary unprivileged container
# (no --privileged, no /dev/uinput, no host network, no host display or bus:
# nothing in here can reach the host desktop). Exit 0 = pattern seen, 1 = not.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
desktop=${1:?desktop: x11|gnome|kde}
app=$(readlink -f "${2:?app path}")
pattern=${3:?log pattern}
timeout=${4:-60}

[ -d "$here/$desktop" ] || { echo "unknown desktop $desktop" >&2; exit 2; }
image=heem-glue-$desktop
docker build -q -t "$image" "$here/$desktop" >/dev/null

# The app may need its sibling files (a debug build is a single binary plus system
# libs, which the image has). Mount the app's folder read-only, next to it.
appdir=$(dirname "$app")
exec timeout --kill-after=10 "$((timeout + 120))" docker run --rm --init \
  -e "HEEM_CLIENT_FAKE=${HEEM_CLIENT_FAKE-1}" \
  -v "$here/$desktop:/glue:ro" \
  -v "$appdir:/app:ro" \
  "$image" /glue/session.sh "/app/$(basename "$app")" "$pattern" "$timeout"
