#!/usr/bin/env bash
# Proof that the GNOME extension places the window of the notification cards on
# Wayland and keeps it off the keyboard, and that a shared screen can be seen in
# PipeWire. It runs GNOME 42, 50 and 51 side by side, each sealed off in a container
# without a network, a sound device or anything of the session it is started from.
#
# Without APPIMAGE the windows are stand-ins made as the app makes them
# (gnome-cards/windows.py). With it the real app runs. Its AppImage comes from the
# workflow "Desktop" of a pull request (see cards/README.md).
#
# Usage: [APPIMAGE=file] [EXTENSION=folder] scripts/linux-glue/gnome-cards-proof.sh \
#          [OUT] [UBUNTU_VERSION...]
# EXTENSION is another folder with `esm` and `legacy`, such as an older version.
# The images are kept. Remove them with: docker rmi $(docker images -q heem-gnome-cards)
set -euo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
repo=$(cd "$here/../.." && pwd)
out=${1:-$(mktemp -d "${TMPDIR:-/tmp}/gnome-cards.XXXXXX")}
shift || true
[ $# -gt 0 ] || set -- 22.04 26.04 26.10
extension=${EXTENSION:-$repo/apps/client/gnome-extension}
proof=session
app=()
if [ -n "${APPIMAGE:-}" ]; then
  proof=app
  app=(-v "$(readlink -f "$APPIMAGE"):/Heem.AppImage:ro" -v "$here/cards/proofs:/cards-proofs:ro")
fi

prove() {
  local build=esm
  [ "$1" = 22.04 ] && build=legacy
  docker build -q --build-arg "BASE=ubuntu:$1" -t "heem-gnome-cards:$1" - \
    <"$here/gnome-cards/Dockerfile" >/dev/null
  mkdir -p "$out/$1"
  # The user inside the container has an id of its own.
  chmod 777 "$out/$1"
  timeout --kill-after=5 110 docker run --rm --init --network none --cpus 3 --memory 3g \
    -v "$here/gnome-cards:/proof:ro" -v "$out/$1:/out" "${app[@]}" \
    -v "$extension/$build:/extension:ro" \
    "heem-gnome-cards:$1" bash "/proof/$proof.sh" >"$out/$1.txt" 2>&1
}

for version in "$@"; do prove "$version" & done
wait
failed=0
for version in "$@"; do
  echo "== ubuntu $version"
  grep -E '^(GNOME Shell [0-9]|ok|FAIL|card|second|in the|ALL)' "$out/$version.txt" || true
  grep -q '^ALL OK' "$out/$version.txt" || failed=1
done
echo "pictures and logs: $out"
exit $failed
