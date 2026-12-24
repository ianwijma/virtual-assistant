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

# Both packages carry the notices of Tauri's GStreamer plugin.
bun "$root/packaging/desktop/gst-plugin-notices.ts" \
  "$root/target/notices/GSTREAMER-PLUGIN-NOTICES.txt"

bun run tauri build --ci --config "{\"version\":\"$version\"}"

# Those notices are of one release of the plugin: the .deb holds it unchanged.
plugin="$(find "$root/apps/client/src-tauri/target/release/bundle/deb" -name libgsttauriasset.so)"
echo "7e94585bd146e20022df4fee574f10967840bae9ded3b5099a13b182cdb0d2f8  $plugin" | sha256sum -c

"$root/packaging/desktop/appimage-notices.sh" "$appdir" "$notices"

# The path of the file is taken from src-tauri.
bun run tauri bundle --ci --bundles appimage --config "{\"version\":\"$version\",\"bundle\":{\"linux\":{\"appimage\":{\"files\":{\"/usr/share/doc/heem/APPIMAGE-NOTICES.txt\":\"../../../target/notices/APPIMAGE-NOTICES.txt\"}}}}}"

# The notices must be of the AppImage that ships.
"$root/packaging/desktop/appimage-notices.sh" "$appdir" "$notices.again"
cmp "$notices" "$notices.again"
cmp "$notices" "$appdir/usr/share/doc/heem/APPIMAGE-NOTICES.txt"
