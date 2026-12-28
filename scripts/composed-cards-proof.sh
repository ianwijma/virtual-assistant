#!/usr/bin/env bash
# The composed cards drive, on a real heem-server and the real desktop app
# (debug build, real core, no HEEM_CLIENT_FAKE) under Xvfb, with no person:
# an empty database, a stand-in for OpenRouter (scripts/stub-openrouter.ts),
# a throwaway Navidrome with one track (scripts/throwaway-navidrome.sh), a
# throwaway mail server with TLS (scripts/throwaway-mail-server.sh), and
# scripts/composed-cards-drive.ts, which says which clauses it walks. The
# server trusts the mail server's authority through SSL_CERT_FILE, for that one
# process; its check of certificates stays as it is.
#
# On a person's computer it stops after the set-up now: see issue #930.
#
# Evidence (pictures, logs, the model requests) goes to $EVIDENCE, default
# target/composed-cards-proof/<run>/. Everything else this run made is removed
# when it ends, also when it fails.
#
# Needs: bun, cargo, podman, ffmpeg, curl, Xvfb, dbus-run-session, the Tauri
# system libraries, and a built app (cd apps/client && bun run tauri build
# --debug --no-bundle; APP_BINARY overrides its path). pactl is used when it is
# there: the app then plays into a null sink and nothing is heard. Two tools
# come from the environment, as for scripts/desktop-screens-proof.sh:
#   TAURI_DRIVER     cargo binstall --root "$DIR" tauri-driver@2.2.0
#                    ($DIR/bin/tauri-driver)
#   WEBKIT_WEBDRIVER apt-get download webkit2gtk-driver=2.50.4-0ubuntu0.22.04.1
#                    dpkg -x webkit2gtk-driver_*.deb "$DIR"
#                    ($DIR/usr/bin/WebKitWebDriver)
#                    It must be the version of the system's WebKitGTK.
# NAVIDROME_STORAGE and MAILSERVER_STORAGE keep the two images between runs
# (see their scripts).
# The server has no setting for its address or for discovery: during a run it
# listens on every interface and announces itself on the local network.
# Ports, when taken: HTTPS_PORT, HTTP_PORT, MAIL_PORT, STUB_PORT, DRIVER_PORT,
# NATIVE_DRIVER_PORT.
set -euo pipefail

REPO="$(cd "$(dirname "$0")/.." && pwd)"
APP_BINARY="${APP_BINARY:-$REPO/apps/client/src-tauri/target/debug/heem-client}"
HTTPS_PORT="${HTTPS_PORT:-8443}"
HTTP_PORT="${HTTP_PORT:-8080}"
MAIL_PORT="${MAIL_PORT:-2525}"
STUB_PORT="${STUB_PORT:-18434}"
DRIVER_PORT="${DRIVER_PORT:-4444}"
NATIVE_DRIVER_PORT="${NATIVE_DRIVER_PORT:-4445}"
EMAIL="admin@example.org"
DEVICE_NAME="proof-desktop"

say() { printf '\n== %s\n' "$*"; }
port_free() { ! (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null; }

[ -x "${TAURI_DRIVER:-}" ] || { echo "set TAURI_DRIVER to the tauri-driver binary (see the header)" >&2; exit 1; }
[ -x "${WEBKIT_WEBDRIVER:-}" ] || { echo "set WEBKIT_WEBDRIVER to the WebKitWebDriver binary (see the header)" >&2; exit 1; }
[ -x "$APP_BINARY" ] || { echo "build the app first: cd apps/client && bun run tauri build --debug --no-bundle" >&2; exit 1; }
for tool in bun cargo podman ffmpeg curl Xvfb dbus-run-session setsid flock; do
  command -v "$tool" >/dev/null || { echo "missing: $tool" >&2; exit 1; }
done
for port in "$HTTPS_PORT" "$HTTP_PORT" "$MAIL_PORT" "$STUB_PORT" "$DRIVER_PORT" "$NATIVE_DRIVER_PORT"; do
  port_free "$port" || { echo "127.0.0.1:$port is taken (see the header for the port settings)" >&2; exit 1; }
done

RUN="$(mktemp -d /tmp/heem-cards.XXXXXX)"
EVIDENCE="${EVIDENCE:-$REPO/target/composed-cards-proof/${RUN##*.}}"
LOG="$RUN/logs"
DATA="$RUN/data"
MUSIC="" # the music server's own folder, once it runs
MAIL_SERVER="" # the mail server's, likewise
ADMIN_FILE="$RUN/admin.json"
REQUESTS="$EVIDENCE/model-requests.jsonl"
PIDS=()
SINK_MODULE=""

# Every process this run started, also those that left their group (the bus
# starts services of its own): they all inherit this variable.
run_processes() {
  local environment pid
  for environment in /proc/[0-9]*/environ; do
    pid="${environment#/proc/}"
    pid="${pid%/environ}"
    [ "$pid" != "$$" ] && grep -qzxF "HEEM_PROOF_RUN=$RUN" "$environment" 2>/dev/null && echo "$pid"
  done
  return 0
}

cleanup() {
  local status=$?
  set +e
  say "stopping and removing what this run started"
  for pid in "${PIDS[@]}"; do kill -- "-$pid" 2>/dev/null; done
  sleep 2
  for pid in "${PIDS[@]}"; do kill -9 -- "-$pid" 2>/dev/null; done
  for pid in $(run_processes); do kill -9 "$pid" 2>/dev/null; done
  if [ -n "$MUSIC" ]; then
    "$REPO/scripts/throwaway-navidrome.sh" stop "$MUSIC" || status=1
  fi
  if [ -n "$MAIL_SERVER" ]; then
    "$REPO/scripts/throwaway-mail-server.sh" stop "$MAIL_SERVER" || status=1
  fi
  [ -n "$SINK_MODULE" ] && pactl unload-module "$SINK_MODULE"
  cp "$LOG"/*.log "$EVIDENCE/" 2>/dev/null
  # A document portal of the private bus may have mounted here.
  command -v fusermount >/dev/null && fusermount -uz "$RUN/runtime/doc" 2>/dev/null
  rm -rf "$RUN"
  echo "evidence: $EVIDENCE"
  exit "$status"
}
trap cleanup EXIT
trap 'exit 130' INT TERM

start() { # name, command...
  local name="$1"
  shift
  # A process group of its own, so its children end with it.
  HEEM_PROOF_RUN="$RUN" setsid "$@" >"$LOG/$name.log" 2>&1 &
  PIDS+=("$!")
}

wait_for() { # seconds, description, command...
  local seconds="$1" what="$2"
  shift 2
  for _ in $(seq "$seconds"); do
    if "$@" >/dev/null 2>&1; then return 0; fi
    sleep 1
  done
  echo "timed out waiting for: $what" >&2
  return 1
}

mkdir -p "$LOG" "$EVIDENCE" "$DATA" "$RUN/tmp" "$RUN/runtime" "$RUN/app-data" "$RUN/app-config" "$RUN/app-cache"
chmod 700 "$DATA" "$RUN/runtime"
: >"$REQUESTS"
# The voice models, when they are on this machine, so none are fetched.
MODELS="${HEEM_VOICE_MODELS:-$HOME/.cache/heem-voice-models}"
[ -d "$MODELS" ] && ln -s "$MODELS" "$DATA/models"
cd "$REPO"

say "building the server"
flock /tmp/heem-build.lock cargo build -p heem-server

say "starting the music server"
# A failed start cleans up by itself; the last line it prints is its folder.
"$REPO/scripts/throwaway-navidrome.sh" start >"$RUN/music-server.txt"
MUSIC="$(tail -n 1 "$RUN/music-server.txt")"

say "starting the mail server"
"$REPO/scripts/throwaway-mail-server.sh" start >"$RUN/mail-server.txt"
MAIL_SERVER="$(tail -n 1 "$RUN/mail-server.txt")"

say "starting the mail sink, the stand-in for OpenRouter and the server"
start mail-sink bun scripts/proof-mail-sink.ts "$MAIL_PORT" "$RUN/mail"
start stub-openrouter env STUB_PORT="$STUB_PORT" STUB_REQUESTS_FILE="$REQUESTS" \
  STUB_ISSUES_FILE="$EVIDENCE/github-requests.jsonl" bun scripts/stub-openrouter.ts
wait_for 20 "the stand-in" grep -q listening "$LOG/stub-openrouter.log"
start server env TMPDIR="$RUN/tmp" RUST_LOG=info \
  HEEM_TEST_OPENROUTER_URL="http://127.0.0.1:$STUB_PORT/api/v1/" \
  HEEM_TEST_YOUTUBE_URL="http://127.0.0.1:$STUB_PORT/youtube/v3" \
  HEEM_TEST_GITHUB_URL="http://127.0.0.1:$STUB_PORT" \
  SSL_CERT_FILE="$MAIL_SERVER/ca.pem" \
  target/debug/heem-server --data-dir "$DATA" --https-port "$HTTPS_PORT" --http-port "$HTTP_PORT"
SERVER_PID="${PIDS[-1]}" # the drive stops it and starts its own
wait_for 60 "the server" grep -q "HTTPS on" "$LOG/server.log"

say "first-run set-up over the connection (mail, admin, assistant, speech)"
# The key is made up: it only reaches the stand-in.
PROOF_AI_PROVIDER=openrouter PROOF_AI_API_KEY=not-a-real-key PROOF_ADMIN_FILE="$ADMIN_FILE" \
  bun scripts/proof-setup.ts "$HTTPS_PORT" "$MAIL_PORT" "$RUN/mail" "$EMAIL"

say "a virtual display, tauri-driver and the drive"
start xvfb bash -c 'exec Xvfb -displayfd 3 -screen 0 1440x900x24 -nolisten tcp 3>"$1"' _ "$RUN/display"
wait_for 20 "the display" test -s "$RUN/display"

SOUND=()
if command -v pactl >/dev/null && pactl info >/dev/null 2>&1; then
  # The default sink is not changed; only the app is pointed at the null one.
  SINK="heem_proof_${RUN##*.}"
  SINK_MODULE="$(pactl load-module module-null-sink "sink_name=$SINK")"
  SOUND=(PULSE_SINK="$SINK" PIPEWIRE_NODE="$SINK"
    PULSE_SERVER="unix:${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pulse/native")
fi
# The app starts unpaired, with folders and a session bus of its own, so the
# person's own desktop sees nothing of it.
start tauri-driver env -u HEEM_CLIENT_FAKE -u HEEM_CLIENT_WALK -u WAYLAND_DISPLAY \
  DISPLAY=":$(cat "$RUN/display")" GDK_BACKEND=x11 TMPDIR="$RUN/tmp" \
  XDG_RUNTIME_DIR="$RUN/runtime" XDG_DATA_HOME="$RUN/app-data" \
  XDG_CONFIG_HOME="$RUN/app-config" XDG_CACHE_HOME="$RUN/app-cache" "${SOUND[@]}" \
  PATH="$REPO/scripts/proof-opener:$PATH" HEEM_PROOF_OPENED="$RUN/opened.txt" \
  dbus-run-session -- "$TAURI_DRIVER" --native-driver "$WEBKIT_WEBDRIVER" \
  --port "$DRIVER_PORT" --native-port "$NATIVE_DRIVER_PORT"
wait_for 20 "tauri-driver" bash -c "exec 3<>/dev/tcp/127.0.0.1/$DRIVER_PORT"

status=0
DRIVER_URL="http://127.0.0.1:$DRIVER_PORT" APP_BINARY="$APP_BINARY" EVIDENCE="$EVIDENCE" \
  MAIL_DIR="$RUN/mail" EMAIL="$EMAIL" DEVICE_NAME="$DEVICE_NAME" HTTPS_PORT="$HTTPS_PORT" \
  ADMIN_FILE="$ADMIN_FILE" MUSIC_FOLDER="$MUSIC" MAIL_SERVER_FOLDER="$MAIL_SERVER" \
  REQUESTS_FILE="$REQUESTS" OPENED_FILE="$RUN/opened.txt" \
  HEEM_PROOF_RUN="$RUN" SERVER_PID="$SERVER_PID" SERVER_BINARY="$REPO/target/debug/heem-server" \
  SERVER_DATA="$DATA" SERVER_LOG="$LOG/server.log" SERVER_TMPDIR="$RUN/tmp" \
  HTTP_PORT="$HTTP_PORT" STUB_URL="http://127.0.0.1:$STUB_PORT/api/v1/" \
  HEEM_TEST_YOUTUBE_URL="http://127.0.0.1:$STUB_PORT/youtube/v3" \
  HEEM_TEST_GITHUB_URL="http://127.0.0.1:$STUB_PORT" \
  ISSUES_FILE="$EVIDENCE/github-requests.jsonl" \
  APP_FOLDERS="$RUN/app-data $RUN/app-config $RUN/app-cache" SERVER_LOGS="$LOG" \
  bun scripts/composed-cards-drive.ts 2>&1 | tee "$LOG/drive.log" || status=$?
exit "$status"
