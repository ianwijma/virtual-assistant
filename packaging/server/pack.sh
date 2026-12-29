#!/usr/bin/env bash
# Packs a release build of the server into dist/, as a flat archive that is
# unpacked into /opt/heem, with its .sha256. Run it from any folder; dist/ is
# made in that folder.
#
#   packaging/server/pack.sh <heem-server> <admin-dir> <web-app-dir> <THIRD-PARTY.txt> <tag> <arch>
#
# <heem-server> stays in the folder cargo built it in: the espeak-ng data is
# read from the `build` folder next to it.
set -euo pipefail

usage="usage: pack.sh <heem-server> <admin-dir> <web-app-dir> <THIRD-PARTY.txt> <tag> <arch>"
binary="${1:?$usage}"
admin="${2:?$usage}"
web_app="${3:?$usage}"
licences="${4:?$usage}"
tag="${5:?$usage}"
arch="${6:?$usage}"
here="$(dirname "${BASH_SOURCE[0]}")"

name="heem-server-${tag}-${arch}-linux"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
chmod 755 "$stage"
mkdir -p dist
cp "$binary" "$stage/heem-server"
cp "$here/../../LICENSE" "$stage/"
cp "$licences" "$stage/THIRD-PARTY.txt"
cp -r "$admin" "$stage/admin"
cp -r "$web_app" "$stage/web-app"
# The unit and the user it runs as.
cp "$here/heem-server.service" "$here/heem.sysusers" "$stage/"
# espeak-ng (GPLv3): its built data goes next to the server, which
# points espeak-ng at it on start, and its 1.52.0 source archive
# ships too. Both come from the output folder of the heem-voice build
# script (the newest one, if the cache holds several). Decision 1052.
espeak_data="$(find "$(dirname "$binary")/build" -type d -path '*/out/espeak-ng/share/espeak-ng-data' -printf '%T@ %p\n' | sort -nr | head -n 1 | cut -d' ' -f2-)"
test -d "${espeak_data}"
espeak_out="$(dirname "$(dirname "$(dirname "${espeak_data}")")")"
test -f "${espeak_out}/espeak-ng-1.52.0.tar.gz"
cp -r "${espeak_data}" "$stage/espeak-ng-data"
cp "${espeak_out}/espeak-ng-1.52.0.tar.gz" "$stage/"
# Owned by root, so the unpacked program does not belong to the builder's id.
tar -czf "dist/${name}.tar.gz" --owner=0 --group=0 --numeric-owner -C "$stage" \
  heem-server LICENSE THIRD-PARTY.txt admin web-app espeak-ng-data espeak-ng-1.52.0.tar.gz \
  heem-server.service heem.sysusers
(cd dist && sha256sum "${name}.tar.gz" > "${name}.tar.gz.sha256")
ls -l dist
