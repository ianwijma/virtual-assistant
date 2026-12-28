#!/usr/bin/env bash
# The joined release path of milestone 3: one real heem-server on an empty data
# folder, the real desktop app and the real tablet app, and a result line for
# each point. Started by hand, not by CI:
#
#   PART=desktop bash apps/server/tests/joined_release/run.sh
#
# PART=desktop runs points 1, 2, 5 and 6, PART=tablet points 3 and 4, and
# PART=all (the default) everything on one server. A point that did not run is
# NOT RUN, never PASS. A FAIL gives exit status 1.
#
# The desktop's points stop after the set-up now: see issue #930.
#
# Stand-ins, in the test only: scripts/stub-openrouter.ts for the language
# model, scripts/proof-mail-sink.ts for the sign-in mail. The mailbox is a real
# throwaway mail server (scripts/throwaway-mail-server.sh), trusted through
# SSL_CERT_FILE. The keys and test accounts of the shell are unset.
# The server has no setting for its address or for discovery: during a run it
# listens on every interface and announces itself on the local network.
#
# Evidence (a picture per point, the logs, result.txt) goes to
# target/joined-release/<run>/evidence. The rest the run made is removed when it
# ends, also when it fails.
#
# Needs, built first (nothing here builds them):
#   just install
#   bun run --filter @heem/figure-view wasm:build
#   cargo build -p heem-server
#   (cd apps/client && bun run tauri build --debug --no-bundle)
# and, for the desktop part: bun, curl, openssl, podman, ffmpeg, Xvfb, xdotool,
# xclip, pactl with a running PulseAudio or PipeWire, paplay, dbus-run-session,
# and the three tools below. JOINED_TOOLS (as for joined_screens/run.sh) fills
# all three, or set each:
#   TAURI_DRIVER        tauri-driver
#   WEBKIT_WEBDRIVER    WebKitWebDriver, of the system's WebKitGTK version
#   WINDOW_MANAGER_ROOT the folder with usr/bin/openbox, its libraries and
#                       etc/xdg/openbox/rc.xml
# MAILSERVER_STORAGE=<folder under /tmp> keeps the mail server's image.
set -euo pipefail

unset HEEM_TEST_IMAP_HOST HEEM_TEST_IMAP_USER HEEM_TEST_IMAP_PASSWORD \
  HEEM_TEST_SMTP_HOST HEEM_TEST_SMTP_USER HEEM_TEST_SMTP_PASSWORD \
  HEEM_TEST_GITHUB_TOKEN HEEM_TEST_YOUTUBE_API_KEY OPENROUTER_API_KEY \
  DEEPGRAM_API_KEY ELEVENLABS_API_KEY CARTESIA_API_KEY TS_AUTHKEY

PART="${PART:-all}"
case "$PART" in
  desktop | tablet | all) ;;
  *) echo "PART is desktop, tablet or all, not $PART" >&2; exit 2 ;;
esac

REPO="$(cd "$(dirname "$0")/../../../.." && pwd)"
HERE="$REPO/apps/server/tests/joined_release"
APP_BINARY="${APP_BINARY:-$REPO/apps/client/src-tauri/target/debug/heem-client}"
if [ -n "${JOINED_TOOLS:-}" ]; then
  TAURI_DRIVER="${TAURI_DRIVER:-$JOINED_TOOLS/bin/tauri-driver}"
  WEBKIT_WEBDRIVER="${WEBKIT_WEBDRIVER:-$JOINED_TOOLS/usr/bin/WebKitWebDriver}"
  WINDOW_MANAGER_ROOT="${WINDOW_MANAGER_ROOT:-$JOINED_TOOLS}"
fi
XDOTOOL="${XDOTOOL:-xdotool}"
HTTPS_PORT="${HTTPS_PORT:-8443}"
HTTP_PORT="${HTTP_PORT:-8080}"
MAIL_PORT="${MAIL_PORT:-2525}"
STUB_PORT="${STUB_PORT:-18434}"
DRIVER_PORT="${DRIVER_PORT:-4444}"
NATIVE_DRIVER_PORT="${NATIVE_DRIVER_PORT:-4445}"
SECOND_DRIVER_PORT="${SECOND_DRIVER_PORT:-4446}"
SECOND_NATIVE_DRIVER_PORT="${SECOND_NATIVE_DRIVER_PORT:-4447}"
EMAIL="admin@example.org"
DEVICE_NAME="joined-desktop"
SECOND_DEVICE_NAME="joined-second"

say() { printf '\n== %s\n' "$*"; }
port_free() { ! (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null; }
desktop_part() { [ "$PART" != tablet ]; }
tablet_part() { [ "$PART" != desktop ]; }

# ---- What the run needs, named before anything starts
missing=()
for tool in bun curl setsid; do
  command -v "$tool" >/dev/null || missing+=("$tool")
done
[ -x "$REPO/target/debug/heem-server" ] || missing+=("target/debug/heem-server (cargo build -p heem-server)")
ports=("$HTTPS_PORT" "$HTTP_PORT" "$MAIL_PORT" "$STUB_PORT")
if desktop_part; then
  for tool in openssl podman ffmpeg Xvfb "$XDOTOOL" xclip pactl paplay dbus-run-session; do
    command -v "$tool" >/dev/null || missing+=("$tool")
  done
  if command -v pactl >/dev/null && ! pactl info >/dev/null 2>&1; then
    missing+=("a running PulseAudio or PipeWire")
  fi
  [ -x "${TAURI_DRIVER:-}" ] || missing+=("TAURI_DRIVER (see the header)")
  [ -x "${WEBKIT_WEBDRIVER:-}" ] || missing+=("WEBKIT_WEBDRIVER (see the header)")
  [ -x "${WINDOW_MANAGER_ROOT:-}/usr/bin/openbox" ] || missing+=("WINDOW_MANAGER_ROOT (see the header)")
  [ -x "$APP_BINARY" ] || missing+=("the desktop app (see the header)")
  ports+=("$DRIVER_PORT" "$NATIVE_DRIVER_PORT" "$SECOND_DRIVER_PORT" "$SECOND_NATIVE_DRIVER_PORT")
fi
if [ "${#missing[@]}" -gt 0 ]; then
  printf 'missing: %s\n' "${missing[@]}" >&2
  exit 1
fi
for port in "${ports[@]}"; do
  port_free "$port" || { echo "127.0.0.1:$port is taken" >&2; exit 1; }
done
# Part D: tablet.sh defines tablet_check (names what is missing, and exits) and
# tablet_run (points 3 and 4, recorded with point_result).
if tablet_part && [ -f "$HERE/tablet.sh" ]; then
  # shellcheck source=/dev/null
  . "$HERE/tablet.sh"
  tablet_check
elif [ "$PART" = tablet ]; then
  echo "the tablet part is not built yet: points 3 and 4 NOT RUN" >&2
  exit 1
fi

RUN="$(mktemp -d /tmp/heem-joined.XXXXXX)"
OUT="$REPO/target/joined-release/$(date +%Y%m%d-%H%M%S)-${RUN##*.}"
EVIDENCE="$OUT/evidence"
LOG="$RUN/logs"
DATA="$RUN/data"
ADMIN_FILE="$RUN/admin.json"
REQUESTS="$EVIDENCE/model-requests.jsonl"
MAIL_SERVER="" # the mail server's folder, once it runs
PIDS=()
SINK_MODULES=()

# ---- The result table
POINT_NAMES=("" "clipboard" "email" "wallpaper" "glance bars" "settings by voice" "composed card")

point_result() { # point, PASS | FAIL | "NOT RUN", what was seen
  mkdir -p "$EVIDENCE/points"
  printf '%s\t%s\n' "$2" "$3" >"$EVIDENCE/points/$1"
}

# Sets FAILED when a point failed.
result_table() {
  local point verdict seen ran=0
  for point in 1 2 3 4 5 6; do
    if [ -f "$EVIDENCE/points/$point" ]; then
      IFS=$'\t' read -r verdict seen <"$EVIDENCE/points/$point" || true
    else
      verdict="NOT RUN"
      case "$point" in
        3 | 4) if tablet_part; then seen="nothing recorded"; else seen="PART=$PART"; fi ;;
        *) if desktop_part; then seen="nothing recorded"; else seen="PART=$PART"; fi ;;
      esac
    fi
    case "$verdict" in
      PASS) ran=$((ran + 1)) ;;
      "NOT RUN") ;;
      *) verdict=FAIL ran=$((ran + 1)) FAILED=1 ;;
    esac
    printf '%s %-18s %-8s %s\n' "$point" "${POINT_NAMES[$point]}" "$verdict" "$seen"
  done
  if [ "$ran" -eq 6 ]; then
    echo "all six points ran"
  else
    echo "NOT all six points ran: $ran of 6"
  fi
}

# ---- Starting and clean-up

# Every process this run started, also those that left their group (the bus
# starts services of its own): they all inherit this variable.
run_processes() {
  local environment pid
  for environment in /proc/[0-9]*/environ; do
    pid="${environment#/proc/}"
    pid="${pid%/environ}"
    [ "$pid" != "$$" ] && grep -qzxF "HEEM_JOINED_RUN=$RUN" "$environment" 2>/dev/null && echo "$pid"
  done
  return 0
}

cleanup() {
  local status=$? pid module
  set +e
  say "stopping and removing what this run started"
  if declare -F tablet_cleanup >/dev/null; then tablet_cleanup; fi
  for pid in "${PIDS[@]}"; do kill -- "-$pid" 2>/dev/null; done
  sleep 2
  for pid in "${PIDS[@]}"; do kill -9 -- "-$pid" 2>/dev/null; done
  for pid in $(run_processes); do kill -9 "$pid" 2>/dev/null; done
  if [ -n "$MAIL_SERVER" ]; then
    "$REPO/scripts/throwaway-mail-server.sh" stop "$MAIL_SERVER" || status=1
  fi
  for module in "${SINK_MODULES[@]}"; do pactl unload-module "$module"; done
  cp "$LOG"/*.log "$EVIDENCE/" 2>/dev/null
  # A document portal of a private bus may have mounted here.
  if command -v fusermount >/dev/null; then
    for module in "$RUN"/*/runtime/doc; do fusermount -uz "$module" 2>/dev/null; done
  fi
  rm -rf "$RUN"
  FAILED=0
  result_table >"$EVIDENCE/result.txt"
  say "result"
  cat "$EVIDENCE/result.txt"
  [ "$FAILED" -eq 0 ] || status=1
  echo "evidence: $EVIDENCE"
  exit "$status"
}

start() { # name, command...
  local name="$1"
  shift
  # A process group of its own, so its children end with it.
  HEEM_JOINED_RUN="$RUN" setsid "$@" >"$LOG/$name.log" 2>&1 &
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

# One app's own display, window manager, sound, session bus, folders and
# tauri-driver, so two apps do not meet. Sets DRIVE_ENV, what its drive needs.
app_session() { # name, device name, driver port, native driver port
  local name="$1" device="$2" port="$3" native="$4" home="$RUN/$1" display sink module
  mkdir -p "$home/runtime" "$home/data" "$home/config" "$home/cache"
  chmod 700 "$home/runtime"
  start "xvfb-$name" bash -c 'exec Xvfb -displayfd 3 -screen 0 1440x900x24 -nolisten tcp 3>"$1"' _ "$home/display"
  wait_for 20 "the display of $name" test -s "$home/display"
  display=":$(cat "$home/display")"
  # The launcher needs a window manager to get the focus.
  start "window-manager-$name" env DISPLAY="$display" XDG_CONFIG_HOME="$home/config" \
    XDG_CACHE_HOME="$home/cache" LD_LIBRARY_PATH="$WINDOW_MANAGER_ROOT/usr/lib/x86_64-linux-gnu" \
    XDG_DATA_DIRS="$WINDOW_MANAGER_ROOT/usr/share:/usr/share" \
    "$WINDOW_MANAGER_ROOT/usr/bin/openbox" --config-file "$WINDOW_MANAGER_ROOT/etc/xdg/openbox/rc.xml"
  # A null sink of its own: nothing is heard, and the default is not changed.
  sink="heem_joined_${name}_${RUN##*.}"
  module="$(pactl load-module module-null-sink "sink_name=$sink")"
  SINK_MODULES+=("$module")
  # And one for its microphone: the app records from what is played into it.
  module="$(pactl load-module module-null-sink "sink_name=${sink}_mic")"
  SINK_MODULES+=("$module")
  start "tauri-driver-$name" env -u HEEM_CLIENT_FAKE -u HEEM_CLIENT_WALK -u WAYLAND_DISPLAY \
    DISPLAY="$display" GDK_BACKEND=x11 TMPDIR="$RUN/tmp" \
    XDG_RUNTIME_DIR="$home/runtime" XDG_DATA_HOME="$home/data" \
    XDG_CONFIG_HOME="$home/config" XDG_CACHE_HOME="$home/cache" \
    PULSE_SINK="$sink" PIPEWIRE_NODE="$sink" PULSE_SOURCE="${sink}_mic.monitor" \
    PULSE_SERVER="unix:${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pulse/native" \
    dbus-run-session -- "$TAURI_DRIVER" --native-driver "$WEBKIT_WEBDRIVER" \
    --port "$port" --native-port "$native"
  wait_for 20 "tauri-driver of $name" bash -c "exec 3<>/dev/tcp/127.0.0.1/$port"
  # DISPLAY is for the drive's own xdotool and xclip.
  DRIVE_ENV=(env DISPLAY="$display" XDOTOOL="$XDOTOOL" DRIVER_URL="http://127.0.0.1:$port"
    APP_BINARY="$APP_BINARY" DEVICE_NAME="$device" FIRST_DEVICE_NAME="$DEVICE_NAME"
    SECOND_DEVICE_NAME="$SECOND_DEVICE_NAME"
    EVIDENCE="$EVIDENCE" EMAIL="$EMAIL" MAIL_DIR="$RUN/mail" HTTPS_PORT="$HTTPS_PORT"
    ADMIN_FILE="$ADMIN_FILE" REQUESTS_FILE="$REQUESTS" SERVER_PID="$SERVER_PID"
    SERVER_DATA="$DATA" SERVER_LOG="$LOG/server.log" MAIL_SERVER_FOLDER="$MAIL_SERVER"
    SECOND_READY_FILE="$RUN/second-ready" RUN_FOLDER="$RUN" MIC_SINK="${sink}_mic")
}

trap cleanup EXIT
trap 'exit 130' INT TERM

mkdir -p "$LOG" "$EVIDENCE" "$DATA" "$RUN/tmp"
chmod 700 "$DATA"
: >"$REQUESTS"
# The voice models, when they are on this machine, so none are fetched.
MODELS="${HEEM_VOICE_MODELS:-$HOME/.cache/heem-voice-models}"
[ -d "$MODELS" ] && ln -s "$MODELS" "$DATA/models"
cd "$REPO"

server_env=(TMPDIR="$RUN/tmp" RUST_LOG=info
  HEEM_TEST_OPENROUTER_URL="http://127.0.0.1:$STUB_PORT/api/v1/")
if desktop_part; then
  say "starting the mail server"
  # A failed start cleans up by itself; the last line it prints is its folder.
  "$REPO/scripts/throwaway-mail-server.sh" start >"$RUN/mail-server.txt"
  MAIL_SERVER="$(tail -n 1 "$RUN/mail-server.txt")"
  server_env+=(SSL_CERT_FILE="$MAIL_SERVER/ca.pem")
fi

say "starting the mail sink, the stand-in for OpenRouter and the server"
start mail-sink bun scripts/proof-mail-sink.ts "$MAIL_PORT" "$RUN/mail"
start stub-openrouter env STUB_PORT="$STUB_PORT" STUB_REQUESTS_FILE="$REQUESTS" \
  bun scripts/stub-openrouter.ts
wait_for 20 "the stand-in" grep -q listening "$LOG/stub-openrouter.log"
start server env "${server_env[@]}" \
  target/debug/heem-server --data-dir "$DATA" --https-port "$HTTPS_PORT" --http-port "$HTTP_PORT"
SERVER_PID="${PIDS[-1]}"
wait_for 60 "the server" grep -q "HTTPS on" "$LOG/server.log"

say "first-run set-up over the connection (mail, admin, assistant, speech)"
# The key is made up: it only reaches the stand-in.
PROOF_AI_PROVIDER=openrouter PROOF_AI_API_KEY=not-a-real-key PROOF_ADMIN_FILE="$ADMIN_FILE" \
  bun scripts/proof-setup.ts "$HTTPS_PORT" "$MAIL_PORT" "$RUN/mail" "$EMAIL"

status=0
if desktop_part; then
  say "the desktop app"
  # The second app of the same person (point 1).
  app_session second "$SECOND_DEVICE_NAME" "$SECOND_DRIVER_PORT" "$SECOND_NATIVE_DRIVER_PORT"
  start second "${DRIVE_ENV[@]}" bun "$HERE/second.ts"
  app_session first "$DEVICE_NAME" "$DRIVER_PORT" "$NATIVE_DRIVER_PORT"
  "${DRIVE_ENV[@]}" bun "$HERE/desktop.ts" 2>&1 | tee "$LOG/drive.log" || status=$?
fi
if tablet_part && declare -F tablet_run >/dev/null; then
  say "the tablet"
  tablet_run || status=$?
fi
exit "$status"
