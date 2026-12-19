#!/usr/bin/env bash
# Proof for the GNOME extension, legacy build (GNOME before 45): runs it in a real
# GNOME Shell 42 (ubuntu:22.04, X11 under Xvfb) in an ordinary Docker container. It
# shows that `app.heem.Shell` answers, `org.freedesktop.Notifications` has no owner
# while the extension is enabled, and GNOME gets it back on disable, also from an
# app that holds the name with AllowReplacement. No --privileged, no /dev/uinput,
# no host network, display or session bus.
#
# Usage: scripts/linux-glue/gnome-extension-legacy-proof.sh
set -euo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
repo=$(cd "$here/../.." && pwd)
docker build -q -t heem-glue-gnome42 "$here/gnome-legacy" >/dev/null
exec timeout --kill-after=10 300 docker run --rm --init \
  -v "$here/gnome-legacy:/glue:ro" \
  -v "$here/standin-notification-owner.py:/standin-notification-owner.py:ro" \
  -v "$repo/apps/client/gnome-extension/legacy:/extension:ro" \
  heem-glue-gnome42 /glue/session.sh
