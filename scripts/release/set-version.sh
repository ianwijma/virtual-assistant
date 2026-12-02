#!/usr/bin/env bash
# Sets the workspace version: `version` under [workspace.package] in the root
# Cargo.toml (the crates inherit it) and the workspace crates in Cargo.lock.
# Used by the `version` job, and by the `server` job in a dry run.
#
#   scripts/release/set-version.sh 1.3.0-rc.0
set -euo pipefail

version="${1:?usage: set-version.sh <version>}"
if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-rc\.[0-9]+)?$ ]]; then
  echo "Not a version: ${version}" >&2
  exit 1
fi
cd "$(dirname "$0")/../.."

# Only the first `version = "..."` after [workspace.package].
tmp="$(mktemp)"
trap 'rm -f "$tmp"' EXIT
in_section=0 done=0
while IFS= read -r line || [ -n "$line" ]; do
  if [[ "$line" =~ ^\[ ]]; then in_section=0; fi
  if [[ "$line" == "[workspace.package]" ]]; then in_section=1; fi
  if [ "$in_section" = 1 ] && [ "$done" = 0 ] && [[ "$line" =~ ^version[[:space:]]*= ]]; then
    line="version = \"${version}\""
    done=1
  fi
  printf '%s\n' "$line"
done <Cargo.toml >"$tmp"
if [ "$done" = 0 ]; then
  echo "No version under [workspace.package] in Cargo.toml" >&2
  exit 1
fi
cp "$tmp" Cargo.toml

# Only the workspace crates change in Cargo.lock; no dependency is updated.
cargo update --workspace
