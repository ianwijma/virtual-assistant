#!/usr/bin/env bash
# Repacks a .deb with the version Debian needs, and with the update helper
# executable.
#
#   0.0.1-rc.8  ->  0.0.1-0.rc.008
#   0.0.1       ->  0.0.1-1
#
# Both dpkg and Eddy, the installer of Pop!_OS, then see each next version as
# newer. No `~`: Eddy drops everything after one. Zeros to three digits: Eddy
# compares the parts between the dots as text, so rc.10 would come before rc.9.
#
# Usage: deb-version.sh <input.deb> <output.deb>
set -euo pipefail
umask 022

input="${1:?usage: deb-version.sh <input.deb> <output.deb>}"
output="${2:?usage: deb-version.sh <input.deb> <output.deb>}"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

dpkg-deb -R "$input" "$work/root"
version="$(dpkg-deb -f "$input" Version)"
if [[ "$version" =~ ^([0-9]+\.[0-9]+\.[0-9]+)-rc\.([0-9]{1,3})$ ]]; then
  printf -v version '%s-0.rc.%03d' "${BASH_REMATCH[1]}" "$((10#${BASH_REMATCH[2]}))"
elif [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  version="$version-1"
# The build of a pull request, which is never released.
elif [[ "$version" =~ ^([0-9]+\.[0-9]+\.[0-9]+)-pr$ ]]; then
  version="${BASH_REMATCH[1]}-0.pr"
else
  echo "deb-version.sh: unexpected version $version" >&2
  exit 1
fi
sed -i "s/^Version: .*/Version: $version/" "$work/root/DEBIAN/control"
# The bundler copies the mode of the file in the repository; set it here.
chmod 0755 "$work/root/usr/lib/heem/heem-install-update"
dpkg-deb --root-owner-group -b "$work/root" "$output"
