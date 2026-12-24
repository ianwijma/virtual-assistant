#!/usr/bin/env bash
# Makes the build context of the container image (packaging/server/Containerfile)
# from server tarballs: each is unpacked into the folder of its architecture, as
# the container tools name it.
#
#   packaging/server/image.sh <new-context-dir> <heem-server-...-linux.tar.gz>...
set -euo pipefail

usage="usage: image.sh <new-context-dir> <tarball>..."
context="${1:?$usage}"
shift
[ "$#" -gt 0 ] || { echo "$usage" >&2; exit 2; }

mkdir "$context"
# The image makes the notices of its Debian packages with it.
cp "$(dirname "${BASH_SOURCE[0]}")/debian-notices.sh" "$context/"
for archive in "$@"; do
  case "$archive" in
    *-x86_64-linux.tar.gz) arch=amd64 ;;
    *-aarch64-linux.tar.gz) arch=arm64 ;;
    *)
      echo "not a server tarball: ${archive}" >&2
      exit 1
      ;;
  esac
  mkdir "$context/$arch"
  chmod 755 "$context/$arch"
  # -p: the modes of the tarball, whatever the umask of this machine is.
  tar -xzpf "$archive" -C "$context/$arch"
done
