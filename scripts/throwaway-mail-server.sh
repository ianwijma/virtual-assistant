#!/usr/bin/env bash
# A mail server for one drive: GreenMail in a rootless podman container, IMAP
# and SMTP with TLS only, on 127.0.0.1 only, with a certificate and passwords
# of its own. It delivers to its own accounts and sends nothing anywhere.
#
#   scripts/throwaway-mail-server.sh start           # prints its folder, last line
#   scripts/throwaway-mail-server.sh stop <folder>   # a folder `start` printed
#
# `start` makes /tmp/heem-mail.XXXXXX and leaves in it ca.pem (the authority
# that signed the server's certificate, made for this run), imap-port,
# smtp-port and password. The accounts, with that password: `reader` and
# `service`, whose addresses are below.
# A failed start removes all of it again.
#
# MAILSERVER_STORAGE=<folder under /tmp> keeps the downloaded image between
# runs; else `stop` removes it too.
# Needs: podman, openssl, curl. Nothing is installed.
set -euo pipefail

# GreenMail 2.1.18.
IMAGE="docker.io/greenmail/standalone@sha256:11ba29c211422f2fcceeec22b963fa7cec888a6737a754bfefaf45ea5098a73a"
READER="reader@example.org"
SERVICE="service@northwind-bank.example.customer-support-security-team.nw-login.example"
PREFIX="/tmp/heem-mail."

usage() {
  echo "usage: throwaway-mail-server.sh start | stop <folder>" >&2
  exit 2
}

use_folder() {
  folder="$1"
  storage="${MAILSERVER_STORAGE:-$folder/storage}"
  runroot="${MAILSERVER_STORAGE:+$MAILSERVER_STORAGE.run}"
  runroot="${runroot:-$folder/run}"
  name="heem-proof-mail-${folder#"$PREFIX"}"
  engine=(podman --root "$storage" --runroot "$runroot")
}

stop() {
  if [ -d "$storage" ]; then
    if ! { "${engine[@]}" stop -i -t 2 "$name" && "${engine[@]}" rm -f -i "$name"; } >/dev/null; then
      echo "the container $name may still run; kept $folder" >&2
      return 1
    fi
  fi
  podman unshare rm -rf "$folder"
}

# An authority and a certificate for localhost that it signs.
certificates() {
  local key=(-newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes)
  openssl req -x509 "${key[@]}" -days 2 -subj "/CN=Heem proof authority" \
    -addext "basicConstraints=critical,CA:TRUE" -addext "keyUsage=critical,keyCertSign" \
    -keyout "$folder/ca-key.pem" -out "$folder/ca.pem" 2>/dev/null
  openssl req "${key[@]}" -subj "/CN=localhost" \
    -keyout "$folder/key.pem" -out "$folder/request.pem" 2>/dev/null
  printf '%s\n' "subjectAltName=DNS:localhost,IP:127.0.0.1" "extendedKeyUsage=serverAuth" \
    "basicConstraints=CA:FALSE" >"$folder/extensions"
  openssl x509 -req -in "$folder/request.pem" -CA "$folder/ca.pem" -CAkey "$folder/ca-key.pem" \
    -CAcreateserial -days 2 -extfile "$folder/extensions" -out "$folder/cert.pem" 2>/dev/null
  # The container's own user must read it; only it is mounted.
  openssl pkcs12 -export -inkey "$folder/key.pem" -in "$folder/cert.pem" -certfile "$folder/ca.pem" \
    -passout "pass:$password" -out "$folder/certs/server.p12"
  chmod 755 "$folder/certs"
  chmod 644 "$folder/certs/server.p12"
}

start() {
  command -v podman >/dev/null || { echo "throwaway-mail-server.sh needs podman" >&2; exit 1; }
  local made
  made="$(mktemp -d "${PREFIX}XXXXXX")"
  use_folder "$made"
  trap stop EXIT
  trap 'exit 130' INT TERM
  mkdir -p "$folder/certs" "$storage"
  password="$(head -c 18 /dev/urandom | base64 | tr '+/' 'ab')"
  (umask 077 && echo "$password" >"$folder/password")
  certificates
  "${engine[@]}" pull -q "$IMAGE" >/dev/null
  local options="-Dgreenmail.setup.test.all -Dgreenmail.hostname=0.0.0.0"
  options+=" -Dgreenmail.users=reader:$password@${READER#*@},service:$password@${SERVICE#*@}"
  options+=" -Dgreenmail.tls.keystore.file=/certs/server.p12"
  options+=" -Dgreenmail.tls.keystore.password=$password"
  "${engine[@]}" run -d --name "$name" -v "$folder/certs:/certs:ro" \
    -e GREENMAIL_OPTS="$options" -p 127.0.0.1::3993 -p 127.0.0.1::3465 "$IMAGE" >/dev/null
  local port address
  for port in imap:3993 smtp:3465; do
    address="$("${engine[@]}" port "$name" "${port#*:}/tcp" | head -1)"
    [[ "$address" == 127.0.0.1:* ]] || { echo "unexpected address: $address" >&2; exit 1; }
    echo "${address#*:}" >"$folder/${port%:*}-port"
  done
  wait_for_mail
  trap - EXIT INT TERM
  echo "GreenMail: IMAP $(cat "$folder/imap-port"), SMTP $(cat "$folder/smtp-port"), TLS, on 127.0.0.1"
  echo "$folder"
}

# Signs in over TLS, checking the certificate against this run's authority.
wait_for_mail() {
  for _ in $(seq 60); do
    if printf 'user = "reader:%s"\n' "$password" |
      curl -fsS -o /dev/null -K - --cacert "$folder/ca.pem" \
        "imaps://localhost:$(cat "$folder/imap-port")/" 2>/dev/null; then
      return 0
    fi
    sleep 1
  done
  echo "timed out waiting for the mail server" >&2
  "${engine[@]}" logs "$name" 2>&1 | tail -20 >&2 || true
  return 1
}

case "${1:-}" in
  start)
    [ "$#" -eq 1 ] || usage
    start
    ;;
  stop)
    [[ "${2:-}" =~ ^/tmp/heem-mail\.[A-Za-z0-9]{6}$ ]] &&
      [ -d "$2" ] && [ ! -L "$2" ] && [ -O "$2" ] || usage
    use_folder "$2"
    stop
    ;;
  *) usage ;;
esac
