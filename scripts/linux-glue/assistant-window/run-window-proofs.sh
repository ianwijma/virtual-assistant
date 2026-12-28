#!/usr/bin/env bash
# Runs the real desktop app on test desktops and checks the assistant's own
# window: it opens from the launcher, changes its size, and closes. See
# README.md. Usage: run-window-proofs.sh APPIMAGE [OUT]
#
# Each case is sealed off in a container of its own: no network, no sound device
# and nothing of the session it is started from.
set -euo pipefail

[ $# -ge 1 ] || { echo "usage: $0 APPIMAGE [OUT]" >&2; exit 2; }
HERE="$(cd "$(dirname "$0")" && pwd)"
CARDS="$HERE/../cards"
APP="$(readlink -f "$1")"
OUT="${2:-$(mktemp -d "${TMPDIR:-/tmp}/window-proofs.XXXXXX")}"
mkdir -p "$OUT"
OUT="$(readlink -f "$OUT")"
[ -f "$APP" ] || { echo "no such app: $1" >&2; exit 2; }

DESKTOPS=heem-assistant-desktops
MUTTER=heem-card-mutter
docker build -q -t heem-card-desktops "$CARDS" >/dev/null
docker build -q -t "$MUTTER" - <"$CARDS/mutter.Dockerfile" >/dev/null
docker build -q -t "$DESKTOPS" "$HERE" >/dev/null

# prove NAME IMAGE PROOF WINDOW_MANAGER [CASE]: one case, in the background.
prove() {
  mkdir -p "$OUT/$1"
  # The user inside the container has an id of its own.
  chmod 777 "$OUT/$1"
  docker run --rm --init --network none --cpus 2 --memory 3g \
    -e WM="$4" -e CASE="${5:-}" \
    -v "$CARDS/proofs:/proofs:ro" -v "$HERE/proofs:/window:ro" \
    -v "$APP:/Heem.AppImage:ro" -v "$OUT/$1:/out" "$2" \
    timeout -k 3 170 bash "/window/$3.sh" >"$OUT/$1.txt" 2>&1 &
}

prove mutter "$MUTTER" x11 "mutter --x11"
prove openbox "$DESKTOPS" x11 openbox
prove sway "$DESKTOPS" sway sway
prove signs "$DESKTOPS" signs openbox
wait
prove tray-mutter "$MUTTER" start "mutter --x11" tray
prove tray-openbox "$DESKTOPS" start openbox tray
prove setup-mutter "$MUTTER" start "mutter --x11" setup
prove setup-openbox "$DESKTOPS" start openbox setup
wait

failed=0
for text in "$OUT"/*.txt; do
  echo "== $(basename "$text" .txt)"
  grep -E '^(ok|FAIL|note|ALL)' "$text" || true
  grep -q '^ALL OK' "$text" || failed=1
done
echo "pictures and logs: $OUT"
exit $failed
