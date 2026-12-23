#!/usr/bin/env bash
# Fails when the built client (apps/client/dist) holds a fake: the fake core,
# the sample notifications or the recorded reference conversation. Run it after
# `bun run build` in apps/client.
#
# `--server <binary>` checks a server built for a release instead
# (`cargo build --release -p heem-server`): it fails when the binary can be
# pointed at a stand-in for OpenRouter or for YouTube.
set -euo pipefail

if [ "${1:-}" = --server ]; then
  binary="${2:?usage: check-release-fakes.sh --server <heem-server release binary>}"
  [ -f "$binary" ] || { echo "no server at $binary: run 'cargo build --release -p heem-server' first" >&2; exit 2; }
  # grep: 0 found, 1 not found, more: it could not read.
  found=0
  # Every test setting of the server starts with this.
  grep -qaF -- "HEEM_TEST_" "$binary" || found=$?
  case "$found" in
    0) echo "release server reads a test setting: found 'HEEM_TEST_' in $binary" >&2
       exit 1 ;;
    1) echo "release server holds no test settings"
       exit 0 ;;
    *) echo "could not read $binary" >&2
       exit 2 ;;
  esac
fi

dist="${1:-$(dirname "${BASH_SOURCE[0]}")/../apps/client/dist}"
[ -d "$dist" ] || { echo "no build at $dist: run 'bun run build' in apps/client first" >&2; exit 2; }

markers=(
  "Bin day is tomorrow"
  "createFakeCoreTransport"
  "Add eggs to the shopping list"
  "fakeNotificationFeed"
  "That key cannot be used."
)

failed=0
for marker in "${markers[@]}"; do
  found=0
  files="$(grep -rlF -- "$marker" "$dist")" || found=$?
  if [ "$found" -eq 0 ]; then
    echo "release build holds a fake: found '$marker' in:" >&2
    echo "$files" >&2
    failed=1
  elif [ "$found" -ne 1 ]; then
    echo "could not read all of $dist" >&2
    failed=1
  fi
done
[ "$failed" -eq 0 ] && echo "release build holds no fakes"
exit "$failed"
