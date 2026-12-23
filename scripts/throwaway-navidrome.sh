#!/usr/bin/env bash
# A music server for one drive: Navidrome in a rootless podman container with
# one track that ffmpeg makes, on 127.0.0.1 only, with a password of its own.
#
#   scripts/throwaway-navidrome.sh start <folder>   # an empty folder under /tmp
#   scripts/throwaway-navidrome.sh stop <folder>    # also after a failed start
#
# `start` leaves <folder>/address, <folder>/account and <folder>/password.
# `stop` removes the container, the image and everything in <folder>.
#
# The image is downloaded into <folder>. NAVIDROME_STORAGE=<folder under /tmp>
# keeps it somewhere else, so later runs do not download it again; `stop` then
# leaves it there.
# Needs: podman, ffmpeg, curl, md5sum. Nothing is installed.
set -euo pipefail

# Navidrome 0.66.0.
IMAGE="docker.io/deluan/navidrome@sha256:3df0fca81d2b81d3ccff31ab654dff091f87925aaf88ff1724fc4a6baed2e04f"
ACCOUNT="drive"
TRACK_TITLE="Heem Proof Tone"

command="${1:-}"
[ -n "${2:-}" ] && [ -d "$2" ] || { echo "usage: throwaway-navidrome.sh start|stop <folder>" >&2; exit 2; }
folder="$(cd "$2" && pwd)"
storage="${NAVIDROME_STORAGE:-$folder/storage}"
# Podman ties a storage folder to one run folder, so a kept one has its own.
runroot="${NAVIDROME_STORAGE:+$NAVIDROME_STORAGE.run}"
runroot="${runroot:-$folder/run}"
# The run's own name, so two runs never stop each other's server.
name="heem-proof-navidrome-$(printf '%s' "$folder" | md5sum | cut -c1-12)"
engine=(podman --root "$storage" --runroot "$runroot")

stop() {
  # Not silenced: a container left running must be seen. `rm` of podman 3 has
  # no timeout, so `stop` comes first.
  if [ -d "$storage" ]; then
    "${engine[@]}" stop -i -t 2 "$name" >/dev/null
    "${engine[@]}" rm -f -i "$name" >/dev/null
  fi
  # The image's files belong to sub-users: only `unshare` can remove them.
  local own=("$folder/run" "$folder/music" "$folder/address" "$folder/account" "$folder/password")
  [ -n "${NAVIDROME_STORAGE:-}" ] || own+=("$storage")
  podman unshare rm -rf "${own[@]}"
}

start() {
  command -v podman >/dev/null || { echo "throwaway-navidrome.sh needs podman" >&2; exit 1; }
  mkdir -p "$folder/music" "$storage"
  ffmpeg -loglevel error -y -f lavfi -i "sine=frequency=440:duration=90" -af volume=0.2 \
    -metadata "title=$TRACK_TITLE" -metadata artist="Proof" -metadata album="Proof" \
    "$folder/music/proof-tone.mp3"
  (umask 077 && head -c 18 /dev/urandom | base64 | tr '+/' 'ab' >"$folder/password")
  echo "$ACCOUNT" >"$folder/account"
  "${engine[@]}" pull -q "$IMAGE" >/dev/null
  # No outside services: the server only holds this one track.
  "${engine[@]}" run -d --name "$name" --tmpfs /data -v "$folder/music:/music:ro" \
    -e ND_ENABLEEXTERNALSERVICES=false -e ND_ENABLEINSIGHTSCOLLECTOR=false \
    -p 127.0.0.1::4533 "$IMAGE" >/dev/null
  local address password salt token
  address="http://$("${engine[@]}" port "$name" 4533/tcp | head -1)"
  [[ "$address" == http://127.0.0.1:* ]] || { echo "unexpected address: $address" >&2; exit 1; }
  echo "$address" >"$folder/address"
  password="$(cat "$folder/password")"
  wait_for "Navidrome to answer" curl -fsS -o /dev/null "$address/ping"
  # The first account; the password goes over stdin, not the command line.
  printf '{"username":"%s","password":"%s"}' "$ACCOUNT" "$password" |
    curl -fsS -o /dev/null -H 'Content-Type: application/json' --data-binary @- "$address/auth/createAdmin"
  salt="$(head -c 6 /dev/urandom | md5sum | cut -c1-12)"
  token="$(printf '%s%s' "$password" "$salt" | md5sum | cut -d' ' -f1)"
  search="$address/rest/search3?u=$ACCOUNT&t=$token&s=$salt&v=1.16.1&c=heem-proof&f=json&query=Proof"
  wait_for "the track to be scanned" track_is_found
  echo "Navidrome with '$TRACK_TITLE' at $address"
}

track_is_found() { curl -fsS "$search" | grep -qF "\"$TRACK_TITLE\""; }

wait_for() { # description, command...
  local what="$1"
  shift
  for _ in $(seq 60); do
    if "$@" >/dev/null 2>&1; then return 0; fi
    sleep 1
  done
  echo "timed out waiting for: $what" >&2
  "${engine[@]}" logs "$name" 2>&1 | tail -20 >&2 || true
  return 1
}

case "$command" in
  start) start ;;
  stop) stop ;;
  *) echo "usage: throwaway-navidrome.sh start|stop <folder>" >&2; exit 2 ;;
esac
