#!/usr/bin/env bash
# Publishes the tested images of the architectures under one tag. Each image goes
# up as <name>:<version>-<arch>, and <name>:<version> lists them all. Nothing is
# built again. Needs docker, signed in to the registry.
#
#   packaging/server/image-push.sh <name> <version> <heem-server-image-<arch>.tar>...
#
# Each file is a `docker save` of the image heem-server:<arch>.
set -euo pipefail

usage="usage: image-push.sh <name> <version> <heem-server-image-<arch>.tar>..."
name="${1:?$usage}"
version="${2:?$usage}"
shift 2
[ "$#" -gt 0 ] || { echo "$usage" >&2; exit 2; }

references=()
for archive in "$@"; do
  arch="$(basename "$archive" .tar)"
  arch="${arch#heem-server-image-}"
  docker load -i "$archive"
  docker tag "heem-server:${arch}" "${name}:${version}-${arch}"
  docker push "${name}:${version}-${arch}"
  references+=("${name}:${version}-${arch}")
done
docker buildx imagetools create -t "${name}:${version}" "${references[@]}"
