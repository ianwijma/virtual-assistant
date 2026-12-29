#!/usr/bin/env bash
# Fails when the built client (apps/client/dist) holds a fake: the fake core,
# the sample notifications or the recorded reference conversation. Run it after
# `bun run build` in apps/client.
#
# `--admin [dist]` checks the built admin panel (apps/web-admin/dist, made by
# `just admin-panel`) for the fakes of its pages.
#
# `--web-app [dist]` checks the built web app (apps/web-voice/dist, made by
# `just web-app`) for the recorded conversation of its dev server.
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

root="$(dirname "${BASH_SOURCE[0]}")/.."

if [ "${1:-}" = --admin ]; then
  dist="${2:-$root/apps/web-admin/dist}"
  [ -d "$dist" ] || { echo "no build at $dist: run 'just admin-panel' first" >&2; exit 2; }
  sources=("$root/apps/web-admin/src")
  # One per fake that has a string of its own: AI providers, assistants,
  # speech, logs, features, vendor tools.
  markers=(
    "mistralai/mistral-small-3.2"
    "sam@example.com"
    "What is the weather today?"
    "Lounge voice page"
    "School run"
    "https://example.com/sign-in"
  )
elif [ "${1:-}" = --web-app ]; then
  dist="${2:-$root/apps/web-voice/dist}"
  [ -d "$dist" ] || { echo "no build at $dist: run 'just web-app' first" >&2; exit 2; }
  sources=("$root/packages/bridge/src")
  markers=("Add eggs to the shopping list")
else
  dist="${1:-$root/apps/client/dist}"
  [ -d "$dist" ] || { echo "no build at $dist: run 'bun run build' in apps/client first" >&2; exit 2; }
  sources=("$root/apps/client/src" "$root/packages")
  markers=(
    "Bin day is tomorrow"
    "createFakeCoreTransport"
    "Add eggs to the shopping list"
    "fakeNotificationFeed"
    "That key cannot be used."
  )
fi

# A marker that the source no longer holds would pass for ever.
for marker in "${markers[@]}"; do
  grep -rqF --exclude-dir=node_modules --exclude='*.test.*' --exclude='*.stories.*' \
    --exclude='preview.tsx' -- "$marker" "${sources[@]}" ||
    { echo "marker '$marker' is no longer in the source: update this script" >&2; exit 2; }
done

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
