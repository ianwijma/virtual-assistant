#!/usr/bin/env bash
# Fails when the built client (apps/client/dist) holds a fake: the fake core,
# the sample notifications or the recorded reference conversation. Run it after
# `bun run build` in apps/client.
set -euo pipefail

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
  if grep -rlF -- "$marker" "$dist" >/dev/null; then
    echo "release build holds a fake: found '$marker' in:" >&2
    grep -rlF -- "$marker" "$dist" >&2
    failed=1
  fi
done
[ "$failed" -eq 0 ] && echo "release build holds no fakes"
exit "$failed"
