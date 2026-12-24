#!/usr/bin/env bash
# Checks a server tarball: the program needs no newer glibc than 2.35, and it
# starts under its supervisor, reports ready and serves the install page and the
# admin panel.
# Needs curl and objdump (binutils), and the ports 8080 and 8443 free.
#
#   packaging/server/smoke.sh <heem-server-...-linux.tar.gz>
set -euo pipefail

archive="${1:?usage: smoke.sh <tarball>}"
glibc_floor=2.35
https_port=8443
http_port=8080

tmp="$(mktemp -d)"
server=""
cleanup() {
  status=$?
  if [ -n "$server" ]; then
    kill "$server" 2>/dev/null || true
    wait "$server" 2>/dev/null || true
  fi
  if [ "$status" -ne 0 ] && [ -f "$tmp/server.log" ]; then
    echo "--- server log" >&2
    tail -n 50 "$tmp/server.log" >&2
  fi
  rm -rf "$tmp"
}
trap cleanup EXIT

mkdir "$tmp/heem" "$tmp/data"
tar -xzf "$archive" -C "$tmp/heem"

symbols="$(objdump -T "$tmp/heem/heem-server")"
needed="$(grep -o 'GLIBC_[0-9][0-9.]*' <<< "$symbols" | cut -d_ -f2 | sort -Vu | tail -n 1)"
if [ "$(printf '%s\n' "$needed" "$glibc_floor" | sort -V | tail -n 1)" != "$glibc_floor" ]; then
  echo "heem-server needs glibc ${needed}, above ${glibc_floor}:" >&2
  grep -F "GLIBC_${needed}" <<< "$symbols" >&2
  exit 1
fi
echo "heem-server needs glibc ${needed} or newer"

# Only what the archive holds: no setting of this machine reaches the server.
env -u ESPEAK_DATA_PATH -u HEEM_ADMIN_DIR -u HEEM_UPDATE_RELEASES_URL \
  -u HEEM_UPDATE_PUBLIC_KEY "$tmp/heem/heem-server" supervise \
  --data-dir "$tmp/data" --https-port "$https_port" --http-port "$http_port" \
  > "$tmp/server.log" 2>&1 &
server=$!

# Waits for an HTTP 200 and writes the body to the given file.
wait_for() {
  url="$1"
  for _ in $(seq 60); do
    kill -0 "$server" 2>/dev/null || { echo "the server ended" >&2; return 1; }
    code="$(curl -sk --max-time 5 -o "$2" -w '%{http_code}' "$url")" || true
    [ "$code" = 200 ] && return 0
    sleep 1
  done
  echo "no HTTP 200 from ${url}" >&2
  return 1
}

# The supervisor kills a server that has not written this within 30 seconds,
# even one that already answers.
wait_for_ready() {
  for _ in $(seq 60); do
    kill -0 "$server" 2>/dev/null || { echo "the server ended" >&2; return 1; }
    [ -f "$tmp/data/update/ready" ] && return 0
    sleep 1
  done
  echo "the server never wrote its ready file (update/ready)" >&2
  return 1
}

wait_for_ready
wait_for "http://localhost:${http_port}/" "$tmp/http.html"
wait_for "https://localhost:${https_port}/" "$tmp/https.html"
if ! cmp -s "$tmp/https.html" "$tmp/heem/admin/index.html"; then
  echo "https://localhost:${https_port}/ does not serve admin/index.html" >&2
  exit 1
fi
echo "the server starts and serves the admin panel"
