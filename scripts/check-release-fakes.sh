#!/usr/bin/env bash
# Fails when the built client (apps/client/dist) holds a fake: the fake core,
# the sample notifications or the recorded reference conversation. Run it after
# `bun run build` in apps/client.
#
# `--server <binary>` checks a server built for a release instead
# (`cargo build --release -p heem-server`): it fails when the binary can be
# pointed at a stand-in for OpenRouter.
set -euo pipefail

if [ "${1:-}" = --server ]; then
  binary="${2:?usage: check-release-fakes.sh --server <heem-server release binary>}"
  [ -f "$binary" ] || { echo "no server at $binary: run 'cargo build --release -p heem-server' first" >&2; exit 2; }
  if grep -qaF -- "HEEM_TEST_OPENROUTER_URL" "$binary"; then
    echo "release server reads a test setting: found 'HEEM_TEST_OPENROUTER_URL' in $binary" >&2
    exit 1
  fi
  echo "release server holds no test settings"
  exit 0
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
  if grep -rlF -- "$marker" "$dist" >/dev/null; then
    echo "release build holds a fake: found '$marker' in:" >&2
    grep -rlF -- "$marker" "$dist" >&2
    failed=1
  fi
done
[ "$failed" -eq 0 ] && echo "release build holds no fakes"
exit "$failed"
