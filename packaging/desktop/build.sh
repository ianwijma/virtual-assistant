#!/usr/bin/env bash
# Builds the .deb and the AppImage, with the AppImage's notices file in it.
#
# The notices are made from what the AppImage holds, so it is bundled once to
# see that, and once more with the file.
#
# Usage: build.sh <version>
set -euo pipefail

version="${1:?usage: build.sh <version>}"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
appdir="$root/apps/client/src-tauri/target/release/bundle/appimage/Heem.AppDir"
notices="$root/target/notices/APPIMAGE-NOTICES.txt"
cd "$root/apps/client"

bun run tauri build --ci --config "{\"version\":\"$version\"}"
"$root/packaging/desktop/appimage-notices.sh" "$appdir" "$notices"

# The path of the file is taken from src-tauri.
bun run tauri bundle --ci --bundles appimage --config "{\"version\":\"$version\",\"bundle\":{\"linux\":{\"appimage\":{\"files\":{\"/usr/share/doc/heem/APPIMAGE-NOTICES.txt\":\"../../../target/notices/APPIMAGE-NOTICES.txt\"}}}}}"

# The notices must be of the AppImage that ships.
"$root/packaging/desktop/appimage-notices.sh" "$appdir" "$notices.again"
cmp "$notices" "$notices.again"
cmp "$notices" "$appdir/usr/share/doc/heem/APPIMAGE-NOTICES.txt"
