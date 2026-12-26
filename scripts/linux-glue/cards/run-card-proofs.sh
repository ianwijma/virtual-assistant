#!/usr/bin/env bash
# Runs the real desktop app on several test desktops and checks its notification
# cards. See README.md. Usage: run-card-proofs.sh APPIMAGE [OUT]
#
# Each case is sealed off in a container of its own: no network, no sound device
# and nothing of the session it is started from. Three cases run at a time.
set -euo pipefail

[ $# -ge 1 ] || { echo "usage: $0 APPIMAGE [OUT]" >&2; exit 2; }
HERE="$(cd "$(dirname "$0")" && pwd)"
APP="$(readlink -f "$1")"
OUT="${2:-$(mktemp -d "${TMPDIR:-/tmp}/card-proofs.XXXXXX")}"
mkdir -p "$OUT"
OUT="$(readlink -f "$OUT")"
BUN="$(readlink -f "$(command -v bun)")" || { echo "bun is needed for the stand-in server" >&2; exit 2; }
[ -f "$APP" ] || { echo "no such app: $1" >&2; exit 2; }

DESKTOPS=heem-card-desktops
MUTTER=heem-card-mutter
docker build -q -t "$DESKTOPS" "$HERE" >/dev/null
docker build -q -t "$MUTTER" - <"$HERE/mutter.Dockerfile" >/dev/null

# prove NAME IMAGE PROOF SECONDS_OPEN WINDOW_MANAGER: one case, in the
# background. SECONDS_OPEN is how long the main window is open before it closes.
prove() {
  mkdir -p "$OUT/$1"
  # The user inside the container has an id of its own.
  chmod 777 "$OUT/$1"
  docker run --rm --init --network none --cpus 2 --memory 3g \
    -e SECONDS_OPEN="$4" -e WM="$5" \
    -v "$HERE/proofs:/proofs:ro" -v "$APP:/Heem.AppImage:ro" -v "$BUN:/usr/local/bin/bun:ro" \
    -v "$OUT/$1:/out" "$2" \
    timeout -k 3 110 bash "/proofs/$3.sh" >"$OUT/$1.txt" 2>&1 &
}

prove mutter "$MUTTER" x11 7 "mutter --x11"
prove mutter-early-close "$MUTTER" x11 0 "mutter --x11"
prove sway "$DESKTOPS" sway 7 sway
wait
prove openbox "$DESKTOPS" x11 7 openbox
prove sway-early-close "$DESKTOPS" sway 0 sway
prove weston "$DESKTOPS" weston 7 weston
wait
prove removed-sign-in "$MUTTER" removed 0 "mutter --x11"
wait

failed=0
for text in "$OUT"/*.txt; do
  echo "== $(basename "$text" .txt)"
  grep -E '^(ok|FAIL|known|ALL)' "$text" || true
  grep -q '^ALL OK' "$text" || failed=1
done
echo "pictures and logs: $OUT"
exit $failed
