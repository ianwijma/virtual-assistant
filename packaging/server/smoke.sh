#!/usr/bin/env bash
# Checks a server tarball: the program needs no newer glibc than 2.35, and it
# starts under its supervisor, reports ready and serves the install page, the
# admin panel and the web app. After an update, and after a step back, the web
# app is the one of the version that runs.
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
start() {
  # Left by the run before, it would say that this one is ready.
  rm -f "$tmp/data/update/ready"
  env -u ESPEAK_DATA_PATH -u HEEM_ADMIN_DIR -u HEEM_UPDATE_RELEASES_URL \
    -u HEEM_UPDATE_PUBLIC_KEY "$tmp/heem/heem-server" supervise \
    --data-dir "$tmp/data" --https-port "$https_port" --http-port "$http_port" \
    >> "$tmp/server.log" 2>&1 &
  server=$!
}

stop() {
  kill "$server"
  wait "$server" || true
  server=""
}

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

# Whether /app/ is the web app of the given folder: the page, the worker with
# the core that it starts, and its service worker.
expect_web_app() {
  for name in index.html heem-bridge-worker.js service-worker.js; do
    wait_for "https://localhost:${https_port}/app/${name#index.html}" "$tmp/served"
    cmp -s "$tmp/served" "$1/web-app/$name" ||
      { echo "/app/ does not serve $1/web-app/$name" >&2; return 1; }
  done
}

start
wait_for_ready
wait_for "http://localhost:${http_port}/" "$tmp/http.html"
wait_for "https://localhost:${https_port}/" "$tmp/https.html"
if ! cmp -s "$tmp/https.html" "$tmp/heem/admin/index.html"; then
  echo "https://localhost:${https_port}/ does not serve admin/index.html" >&2
  exit 1
fi
expect_web_app "$tmp/heem"
echo "the server starts and serves the admin panel and the web app"

# The update and the step back run on this package's own program and supervisor,
# from the point where an accepted release is unpacked (`update/layout.rs`). What
# comes before that is in apps/server/tests/update_supervisor.rs.
version="$(cat "$tmp/data/update/ready")"
versions="$tmp/data/versions"
stop

# A version folder with a web app of its own.
make_version() {
  cp -r "$tmp/heem" "$versions/$1"
  echo "the web app of $1" > "$versions/$1/web-app/index.html"
  echo "the worker of $1" > "$versions/$1/web-app/heem-bridge-worker.js"
  echo "the service worker of $1" > "$versions/$1/web-app/service-worker.js"
}
# Hands the supervisor an update from one version to another.
accept_update() {
  printf '%s\n%s\n\nforward\n' "$2" "$1" > "$tmp/data/update/pending"
}
expect_running() {
  wait_for_ready
  [ "$(readlink "$versions/current")" = "$1" ] ||
    { echo "$(readlink "$versions/current") runs, not $1" >&2; return 1; }
  expect_web_app "$versions/$1"
}

mkdir -p "$versions"
make_version 0.0.0-before
make_version "$version"
ln -s 0.0.0-before "$versions/current"
start
expect_running 0.0.0-before
stop
accept_update 0.0.0-before "$version"
start
expect_running "$version"
echo "after an update the web app is the new one"
stop

make_version 999.0.0
printf '#!/bin/sh\necho >> "%s"\nexit 1\n' "$tmp/tries" > "$versions/999.0.0/heem-server"
accept_update "$version" 999.0.0
start
expect_running "$version"
# It was really tried, not refused before that.
[ -s "$tmp/tries" ] || { echo "999.0.0 was never started" >&2; exit 1; }
[ ! -e "$tmp/data/update/pending" ] ||
  { echo "the update to 999.0.0 is still pending" >&2; exit 1; }
echo "after a step back the web app is the old one again"
