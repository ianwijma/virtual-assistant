#!/usr/bin/env bash
# Checks a server image of this machine's architecture: on a fresh volume it
# runs as the user `heem`, binds 443 and 80, serves the admin panel and reaps
# orphans; it stops quickly; a new container on the same volume keeps the data,
# also with `no-new-privileges`; and on the host's network its certificate covers the host's address.
# Needs docker, curl and ip, and the ports 8080 and 8443 free.
#
#   packaging/server/image-smoke.sh <image>
set -euo pipefail

image="${1:?usage: image-smoke.sh <image>}"
name="heem-smoke-$$"
tmp="$(mktemp -d)"
cleanup() {
  status=$?
  if [ "$status" -ne 0 ]; then
    echo "--- server log" >&2
    docker logs --tail 50 "$name" >&2 || true
  fi
  docker rm -f "$name" >/dev/null 2>&1 || true
  docker volume rm "$name" >/dev/null 2>&1 || true
  rm -rf "$tmp"
}
trap cleanup EXIT

# The sysctl keeps ports below 1024 closed to ordinary users, which Docker does
# not do by itself: without it the program's capability goes untested.
# The arguments go to docker run.
start() {
  docker run -d --name "$name" "$@" --sysctl net.ipv4.ip_unprivileged_port_start=1024 \
    -p 127.0.0.1::443 -p 127.0.0.1::80 -v "$name:/var/lib/heem" "$image" >/dev/null
  https="$(docker port "$name" 443/tcp)"
  http="$(docker port "$name" 80/tcp)"
  https="https://localhost:${https##*:}/"
  http="http://localhost:${http##*:}/"
}

# Waits for an HTTP 200 and writes the body to $tmp/body. The arguments go to
# curl.
wait_for() {
  for _ in $(seq 60); do
    [ "$(docker inspect -f '{{.State.Running}}' "$name")" = true ] ||
      { echo "the container ended" >&2; return 1; }
    code="$(curl -s --max-time 5 -o "$tmp/body" -w '%{http_code}' "$@")" || true
    [ "$code" = 200 ] && return 0
    sleep 1
  done
  echo "no HTTP 200 from $*" >&2
  return 1
}

stop() {
  before="$(date +%s)"
  docker stop --time 30 "$name" >/dev/null
  took=$(($(date +%s) - before))
  code="$(docker inspect -f '{{.State.ExitCode}}' "$name")"
  if [ "$took" -gt 8 ] || [ "$code" != 0 ]; then
    echo "stopping took ${took}s and ended with ${code}" >&2
    return 1
  fi
}

start
wait_for "$http"
wait_for -k "$https"
docker cp "$name:/opt/heem/admin/index.html" "$tmp/index.html"
cmp "$tmp/body" "$tmp/index.html" ||
  { echo "HTTPS does not serve admin/index.html" >&2; exit 1; }
wait_for -k "${https}app/"
docker cp "$name:/opt/heem/web-app/index.html" "$tmp/index.html"
cmp "$tmp/body" "$tmp/index.html" ||
  { echo "HTTPS does not serve web-app/index.html at /app/" >&2; exit 1; }
uid="$(docker exec "$name" sh -c 'awk "/^Uid:/ {print \$2}" "/proc/$(pidof heem-server)/status"')"
[ "$uid" = 10001 ] || { echo "the server runs as user ${uid}" >&2; exit 1; }
# The sleep outlives its shell, so the first process inherits it and must reap it.
docker exec "$name" sh -c 'sleep 1 >/dev/null 2>&1 &'
sleep 3
zombies="$(docker exec "$name" sh -c 'grep -l "^State:.Z" /proc/[0-9]*/status || true')"
[ -z "$zombies" ] || { echo "orphans are not reaped: ${zombies}" >&2; exit 1; }
docker cp "$name:/var/lib/heem/ca.crt" "$tmp/ca.crt"
stop

# The same certificate authority serves the new container. It gains no
# privileges, and must still bind 443 and 80.
docker rm "$name" >/dev/null
start --security-opt no-new-privileges
wait_for --cacert "$tmp/ca.crt" "$https"
stop

# On the host's network, as documented: the certificate covers its address.
docker rm "$name" >/dev/null
address="$(ip -4 route get 192.0.2.1 | sed -n 's/.* src \([0-9.]*\).*/\1/p')"
[ -n "$address" ] || { echo "this machine has no address to test" >&2; exit 1; }
docker run -d --name "$name" --network host -v "$name:/var/lib/heem" "$image" \
  --https-port 8443 --http-port 8080 >/dev/null
wait_for --cacert "$tmp/ca.crt" "https://${address}:8443/"
stop
echo "the image serves the admin panel and the web app as heem and keeps its data"
