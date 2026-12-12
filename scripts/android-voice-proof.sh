#!/usr/bin/env bash
# The Android voice proof, on a real heem-server and the real app in an emulator:
#   A. a recorded wake clip fed into the emulator's microphone, with the screen
#      off, starts a request (summoning_decisions: wake_word_heard -> request_heard);
#   B. the request makes the (stub) AI call `notifications.send`, and the
#      notification shows in the Android notification shade;
#   C. recovery: the server restarts, the app reconnects by itself, and the clip
#      starts a request again. Reported as "recovery: ok|failed", apart from A+B.
#   D. optional, with IDLE_CHECK=1: after C the phone idles with the screen off for
#      IDLE_SECONDS (120), keeping the same connection, and the clip then starts a
#      request. Reported as "idle: ok|failed|skipped".
# Evidence (logs, database rows, screenshots) goes to $EVIDENCE.
#
# Needs: the AVD `heem-phone`, the voice models, bun, adb, sqlite3 and cargo. The
# debug x86_64 APK is built from this checkout, unless APK=<path> names one.
# The proof has its own emulator (a free port, its own serial) and touches no
# other emulator, adb device or process. See the `android-voice-proof` recipe in
# the justfile.
set -euo pipefail

REPO="$(cd "$(dirname "$0")/.." && pwd)"
PROOF_BASE="${PROOF_DIR:-$REPO/target/android-voice-proof}"
mkdir -p "$PROOF_BASE"
OUT="$(mktemp -d "$PROOF_BASE/run.XXXXXX")" # this run's own folder; nothing is deleted
EVIDENCE="${EVIDENCE:-$OUT/evidence}"
MODELS="${HEEM_VOICE_MODELS:-$HOME/.cache/heem-voice-models}"
AVD="${AVD:-heem-phone}"
WAKE_CLIP="${WAKE_CLIP:-$MODELS/sherpa-onnx-moonshine-tiny-en-int8/test_wavs/0.wav}"
APK_BUILT="$REPO/apps/client/src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk"
APK="${APK:-}"
EMAIL="admin@example.org"
DEVICE_NAME="proof-phone"
HTTPS_PORT=8443
MAIL_PORT=2525
STUB_PORT=11434 # Ollama's default address, which the server uses without any setting
GRPC_PORT=8554

DATA="$OUT/data"
LOG="$OUT/logs"
DB="$DATA/heem.db"
PLAY_CLIP="$OUT/play-clip"
PIDS=()
SERIAL=""

# Every adb call of the proof goes to the proof's own emulator.
adb() { command adb -s "$SERIAL" "$@"; }

port_free() { ! (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null; }

# An even console port (the emulator also takes the next one for adb) that
# nothing listens on and that adb does not know as a device.
pick_emulator_port() {
  local known port
  known="$(command adb devices | cut -f1)"
  for port in $(seq 5554 2 5584); do
    if port_free "$port" && port_free "$((port + 1))" && ! grep -qx "emulator-$port" <<<"$known"; then
      echo "$port"
      return 0
    fi
  done
  return 1
}

say() { printf '\n== %s\n' "$*"; }
shot() { adb exec-out screencap -p >"$EVIDENCE/$1.png"; }
tap() { adb shell input tap "$1" "$2"; }
type_text() { adb shell input text "$1"; }
db() { sqlite3 "$DB" "$@"; }
strip_ansi() { sed 's/\x1b\[[0-9;]*m//g' "$@"; }

cleanup() {
  if [ -n "${KEEP_RUNNING:-}" ]; then
    say "KEEP_RUNNING is set: the emulator, the server and the helpers stay up"
    return
  fi
  say "stopping the emulator, the server and the helpers this run started"
  if [ -n "$SERIAL" ]; then adb emu kill >/dev/null 2>&1 || true; fi
  for pid in "${PIDS[@]}"; do kill "$pid" 2>/dev/null || true; done
  sleep 2
  for pid in "${PIDS[@]}"; do kill -9 "$pid" 2>/dev/null || true; done
}
trap cleanup EXIT

start() { # name, command...
  local name="$1"
  shift
  "$@" >"$LOG/$name.log" 2>&1 &
  PIDS+=("$!")
}

wait_for() { # seconds, description, shell condition (evaluated every second)
  local seconds="$1" what="$2" condition="$3"
  for _ in $(seq "$seconds"); do
    if eval "$condition" >/dev/null 2>&1; then return 0; fi
    sleep 1
  done
  echo "timed out waiting for: $what" >&2
  return 1
}

if (exec 3<>"/dev/tcp/127.0.0.1/$STUB_PORT") 2>/dev/null; then
  echo "127.0.0.1:$STUB_PORT is taken (an Ollama of your own?). The server talks to Ollama" >&2
  echo "at that address, so the stub needs it. Stop that one, or run this script in a" >&2
  echo "network namespace of its own (for example: unshare -rn)." >&2
  exit 1
fi

mkdir -p "$LOG" "$EVIDENCE" "$DATA"
echo "this run's folder: $OUT"
chmod 700 "$DATA"
ln -s "$MODELS" "$DATA/models"

say "building the server"
(cd "$REPO" && cargo build -p heem-server)
if [ -z "$APK" ]; then
  say "building the APK from this checkout"
  (cd "$REPO/apps/client" && bun run tauri android build --apk --debug --target x86_64 --ci --config '{"version":"0.0.1-dev"}')
  APK="$APK_BUILT"
fi
[ -f "$APK" ] || { echo "no APK at $APK" >&2; exit 1; }
echo "APK: $APK"

say "starting the mail sink, the stub Ollama and the server"
cd "$REPO"
start mail-sink bun scripts/proof-mail-sink.ts "$MAIL_PORT" "$OUT/mail"
TITLE_FILE="$OUT/notification-title"
printf 'Heem proof' >"$TITLE_FILE"
STUB_PORT="$STUB_PORT" STUB_TITLE_FILE="$TITLE_FILE" STUB_TOOL_ARGS="{\"device\":\"$DEVICE_NAME\",\"title\":\"Heem proof\",\"body\":\"Sent by the assistant\"}" \
  start stub-ollama bun scripts/stub-ollama.ts
start_server() { # the same data dir and ports every time; the log is kept per start
  SERVER_STARTS=$((SERVER_STARTS + 1))
  RUST_LOG=info \
    start "server-$SERVER_STARTS" target/debug/heem-server --data-dir "$DATA" --https-port "$HTTPS_PORT" --http-port 8080
  SERVER_PID="${PIDS[${#PIDS[@]} - 1]}"
  ln -sf "server-$SERVER_STARTS.log" "$LOG/server.log"
}
SERVER_STARTS=0
SERVER_PID=""
start_server
wait_for 60 "the server" 'grep -q "HTTPS on" "$LOG/server.log"'

say "first-run set-up over the connection (mail, admin, assistant, speech, wake phrase)"
bun scripts/proof-setup.ts "$HTTPS_PORT" "$MAIL_PORT" "$OUT/mail" "$EMAIL"

EMULATOR_PORT="$(pick_emulator_port)" || { echo "no free emulator port" >&2; exit 1; }
SERIAL="emulator-$EMULATOR_PORT"
say "booting the emulator $AVD as $SERIAL"
start emulator emulator -avd "$AVD" -port "$EMULATOR_PORT" -no-window -no-snapshot -no-boot-anim -gpu swiftshader_indirect -grpc "$GRPC_PORT"
command adb start-server >/dev/null
wait_for 300 "the emulator to boot" '[ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d "\r")" = 1 ]'
adb shell input keyevent KEYCODE_WAKEUP
adb shell wm dismiss-keyguard || true

say "installing the app"
adb uninstall app.heem.client >/dev/null 2>&1 || true
adb install -g "$APK"
adb shell pm grant app.heem.client android.permission.RECORD_AUDIO
adb shell pm grant app.heem.client android.permission.POST_NOTIFICATIONS
adb logcat -c
adb shell am start -n app.heem.client/.MainActivity
sleep 8

say "pairing the app through its own screens"
tap 540 1552 # Get started
sleep 2
tap 540 1405 # server address
sleep 1
type_text "10.0.2.2:$HTTPS_PORT"
sleep 1
tap 540 1162 # Continue (the keyboard is up)
sleep 4
tap 540 1697 # Personal device: Continue
sleep 4
tap 540 1405 # email
sleep 1
type_text "$EMAIL"
sleep 1
tap 540 1162 # Continue
wait_for 60 "the sign-in mail" '[ "$(ls "$OUT/mail" | wc -l)" -gt 1 ]'
code=$(grep -ho 'sign-in code: [0-9]*' "$OUT/mail/mail-$(ls "$OUT/mail" | wc -l).txt" | grep -o '[0-9]*$')
sleep 3
tap 200 1348 # first digit box
sleep 1
type_text "$code"
sleep 2
tap 540 1237 # Continue
sleep 5
tap 540 1298 # device name
sleep 1
type_text "$DEVICE_NAME"
sleep 1
tap 540 1270 # Continue
wait_for 60 "the phone to be a device of the server" '[ "$(db "select count(*) from devices where device_name=\"$DEVICE_NAME\"")" = 1 ]'
sleep 8
shot 01-paired
echo "paired: $(db "select device_name from devices where device_name='$DEVICE_NAME'")"

phone_id=$(db "select device_id from devices where device_name='$DEVICE_NAME'")
BASELINE=0
# A request_heard of this attempt, after a wake_word_heard of this attempt:
# both newer than the highest decision the phone had before the clip.
fresh_heard_sql() {
  echo "select count(*) from summoning_decisions r where r.device_id='$phone_id' and r.reason_code='request_heard' and r.decision_id>$BASELINE and exists (select 1 from summoning_decisions w where w.device_id=r.device_id and w.reason_code='wake_word_heard' and w.decision_id>$BASELINE and w.decision_id<r.decision_id)"
}
heard() { [ "$(db "$(fresh_heard_sql)")" -ge 1 ]; }

# The emulator's virtual microphone is moody: a microphone that the app opened
# while the keyboard was in use (and sometimes any other) delivers only zeros,
# and the clip is lost. A fresh start of the paired app, which signs in with its
# kept credential, gets a live microphone most of the time. So the proof starts
# the app, turns the screen off and plays the clip, and starts over when no
# request was heard (at most 4 times, and says how many it needed).
#
# play_clip_until_heard <label> <restart the app: yes|no>
# yes: restart it in every attempt (the main stage); no: never, so a recovery
# attempt cannot hide a failed in-process recovery behind a restart.
# sets heard_it and attempt; returns 0 when a fresh request was heard.
play_clip_until_heard() {
  local label="$1" restart_app="$2"
  for attempt in 1 2 3 4; do
    if [ "$restart_app" = yes ]; then
      say "$label attempt $attempt: restarting the paired app, screen off, then the wake clip"
      adb shell input keyevent KEYCODE_WAKEUP
      adb shell am force-stop app.heem.client
      adb shell am start -n app.heem.client/.MainActivity
      sleep 20
    else
      say "$label attempt $attempt: the app stays as it is, screen off, then the wake clip"
    fi
    adb shell input keyevent KEYCODE_SLEEP
    sleep 5
    adb shell dumpsys power | grep 'mWakefulness=' | tee "$EVIDENCE/screen-state-$label.txt"
    # (set -e does not apply inside a function used in `||`: fail by hand.)
    grep -q 'mWakefulness=Asleep' "$EVIDENCE/screen-state-$label.txt" || {
      echo "the screen is not off in $label attempt $attempt" >&2
      return 1
    }
    BASELINE="$(db "select coalesce(max(decision_id),0) from summoning_decisions")"
    rm -f "$PLAY_CLIP"
    NOTIFICATION_TITLE="Heem proof $label attempt $attempt $(date +%s)"
    printf '%s' "$NOTIFICATION_TITLE" >"$TITLE_FILE"
    bun scripts/emulator-inject-audio.ts "$WAKE_CLIP" "$GRPC_PORT" "$PLAY_CLIP" >"$LOG/microphone-$label-$attempt.log" 2>&1 &
    injector=$!
    sleep 2
    heard_it=no
    if ! kill -0 "$injector" 2>/dev/null; then
      echo "the microphone injector failed (see $LOG/microphone-$label-$attempt.log)" >&2
    else
      touch "$PLAY_CLIP"
      if ! wait_for 30 "the clip to be played" '[ ! -e "$PLAY_CLIP" ]'; then
        echo "the injector did not play the clip in $label attempt $attempt" >&2
      elif wait_for 20 "wake_word_heard then request_heard for the phone, after decision $BASELINE" heard; then
        heard_it=yes
      fi
    fi
    if kill -0 "$injector" 2>/dev/null; then
      kill -TERM "$injector" 2>/dev/null || true # a proper end hands the microphone back
    fi
    injector_status=0
    wait "$injector" 2>/dev/null || injector_status=$?
    # The injector ends its request on SIGTERM and exits by the final gRPC
    # status: that status must be 0 whether it ended by itself or was stopped.
    if [ "$injector_status" -ne 0 ]; then
      echo "the microphone injector exited with $injector_status in $label attempt $attempt" >&2
      heard_it=no
    fi
    [ "$heard_it" = yes ] && return 0
  done
  return 1
}

play_clip_until_heard main yes || {
  echo "no fresh wake_word_heard -> request_heard in 4 attempts" >&2
  exit 1
}
echo "the wake clip started a request in attempt $attempt" | tee "$EVIDENCE/attempts.txt"
sleep 5

say "evidence"
db -header -column "select decision_id, from_state, to_state, reason_code, reason_text from summoning_decisions where device_id='$phone_id' order by decision_id" \
  | tee "$EVIDENCE/summoning_decisions.txt"
heard # the fresh wake_word_heard -> request_heard of the last attempt is in the table
strip_ansi "$LOG/server.log" >"$EVIDENCE/server.log"
cp "$LOG/stub-ollama.log" "$EVIDENCE/stub-ollama.log"

say "the notification (B)"
# Only the records of the app's own package count (the dumpsys has all apps').
app_notifications() {
  adb shell dumpsys notification --noredact | awk '/NotificationRecord\(/{keep = ($0 ~ /pkg=app\.heem\.client/)} keep'
}
# Not `app_notifications | grep -q`: grep -q ends early, the pipe breaks, and
# pipefail then reports failure although the notification is there.
# Only this attempt's own title counts, not one an earlier attempt posted.
wait_for 30 "the notification '$NOTIFICATION_TITLE' of app.heem.client on the phone" "app_notifications >\"$EVIDENCE/dumpsys-notification.txt\" && grep -qF '$NOTIFICATION_TITLE' \"$EVIDENCE/dumpsys-notification.txt\""
app_notifications >"$EVIDENCE/dumpsys-notification.txt"
grep -qF "$NOTIFICATION_TITLE" "$EVIDENCE/dumpsys-notification.txt"
adb shell input keyevent KEYCODE_WAKEUP
sleep 2
adb shell cmd statusbar expand-notifications
sleep 3
shot 02-notification-shade
adb shell cmd statusbar collapse
adb logcat -d | grep -E 'HeemVoice|app\.heem\.client|NotificationService.*heem' | grep -v 's_gl' | tail -n 200 >"$EVIDENCE/logcat.txt" || true
strip_ansi "$LOG/server.log" >"$EVIDENCE/server.log"
echo "main: ok"

# C. Recovery: the server restarts (same data dir, same ports, same namespace),
# the app's relay reconnects to the stored server by itself (1 s doubling to
# 30 s) and starts a new voice session, and the wake clip is heard again with the
# screen off. Reported apart from the main result, and it needs no fresh start of
# the app: that is what it proves. A failure here does not hide the result above;
# the script's exit code covers both.
established_connections() {
  ss -Htn state established "( sport = :$HTTPS_PORT )" | wc -l
}
# The voice service's ongoing notification must carry <title> (the notification
# is dumped to $EVIDENCE/notification-<name>.txt) and the opened shade is
# photographed to $EVIDENCE/<name>.png. The screen is woken for the photo and
# put to sleep again, as the stage needs it off.
# check_ongoing_title <name> <title>
check_ongoing_title() {
  local name="$1" title="$2"
  app_notifications >"$EVIDENCE/notification-$name.txt"
  if ! grep 'android.title=' "$EVIDENCE/notification-$name.txt" | grep -qF "$title"; then
    echo "the ongoing notification of the voice service does not read '$title' (see $EVIDENCE/notification-$name.txt)" >&2
    return 1
  fi
  adb shell input keyevent KEYCODE_WAKEUP
  sleep 2
  adb shell cmd statusbar expand-notifications
  sleep 3
  adb exec-out screencap -p >"$EVIDENCE/$name.png"
  adb shell cmd statusbar collapse
  adb shell input keyevent KEYCODE_SLEEP
  sleep 3
}
recovery_stage() {
  command -v ss >/dev/null || { echo "ss is missing: cannot see the device connect again" >&2; return 1; }
  adb shell input keyevent KEYCODE_SLEEP
  sleep 3
  say "recovery: restarting the server"
  kill -TERM "$SERVER_PID" 2>/dev/null || true
  wait_for 30 "the server to stop" '! kill -0 "$SERVER_PID"' || kill -9 "$SERVER_PID" 2>/dev/null || true
  # The server stays down until the phone has had no connection for 20 s: the
  # ongoing notification must then say it is trying again.
  local stopped_at=$SECONDS
  sleep $((20 - (SECONDS - stopped_at)))
  check_ongoing_title reconnecting "No connection to the server. Trying again…" || return 1
  # The server log has no line for a device that connects: its connection on the
  # server's own port is what shows the device is back.
  start_server
  wait_for 60 "the restarted server" 'grep -q "HTTPS on" "$LOG/server.log"' || return 1
  wait_for 120 "the device to connect to the restarted server" '[ "$(established_connections)" -ge 1 ]' || return 1
  sleep 5 # the voice session starts on the new connection
  echo "the device is back: $(established_connections) connection(s)" | tee "$EVIDENCE/recovery-connected.txt"
  check_ongoing_title listening "Listening" || return 1
  play_clip_until_heard recovery no || {
    echo "no fresh wake_word_heard -> request_heard after the server restart" >&2
    return 1
  }
  echo "after the restart the wake clip started a request in attempt $attempt" | tee "$EVIDENCE/recovery-attempts.txt"
}
RECOVERY=failed
if recovery_stage; then RECOVERY=ok; fi
strip_ansi "$LOG/server.log" >"$EVIDENCE/server-after-restart.log" || true
db -header -column "select decision_id, from_state, to_state, reason_code, reason_text from summoning_decisions where device_id='$phone_id' order by decision_id" \
  | tee "$EVIDENCE/summoning_decisions-after-recovery.txt"

# D. Idle (optional: IDLE_CHECK=1, after recovery). The paired phone sits with the
# screen off for IDLE_SECONDS (default 120), the server up and no clip. The same
# TCP connection must stay up (the same client port on the server's HTTPS port at
# the start, the middle and the end), the server log must get no new line, the app's
# own log (HeemVoice, apart from the emulator's microphone watchdog) no new line,
# and then the wake clip must start a fresh request.
idle_snapshot() { # label
  { echo "== $1 $(date +%T)"; ss -tnp state established "( sport = :$HTTPS_PORT )"; } >>"$EVIDENCE/idle-connections.txt"
}
idle_client_ports() { # the client side of every established connection
  ss -Htn state established "( sport = :$HTTPS_PORT )" | awk '{print $4}' | sort
}
idle_app_log() {
  adb logcat -d -s HeemVoice | grep -v 'only zeros' | grep -v '^---' || true
}
idle_stage() {
  local seconds="${IDLE_SECONDS:-120}" half
  half=$((seconds / 2))
  adb shell input keyevent KEYCODE_SLEEP
  sleep 20 # the last request is spoken and finished
  adb shell dumpsys power | grep 'mWakefulness=' | tee "$EVIDENCE/screen-state-idle.txt"
  grep -q 'mWakefulness=Asleep' "$EVIDENCE/screen-state-idle.txt" || { echo "the screen is not off in the idle stage" >&2; return 1; }
  : >"$EVIDENCE/idle-connections.txt"
  local server_lines app_log ports_start ports_half ports_end
  server_lines="$(wc -l <"$LOG/server.log")"
  app_log="$(idle_app_log)"
  ports_start="$(idle_client_ports)"
  idle_snapshot "start (0 s)"
  sleep "$half"
  ports_half="$(idle_client_ports)"
  idle_snapshot "middle ($half s)"
  sleep "$((seconds - half))"
  ports_end="$(idle_client_ports)"
  idle_snapshot "end ($seconds s)"
  {
    echo "client ports at 0 s:   $(echo $ports_start)"
    echo "client ports at $half s:  $(echo $ports_half)"
    echo "client ports at $seconds s: $(echo $ports_end)"
  } | tee "$EVIDENCE/idle-ports.txt"
  [ -n "$ports_start" ] && [ "$(wc -l <<<"$ports_start")" -eq 1 ] || { echo "idle: not exactly one connection at the start" >&2; return 1; }
  [ "$ports_start" = "$ports_half" ] && [ "$ports_start" = "$ports_end" ] || { echo "idle: the connection changed" >&2; return 1; }
  [ "$(wc -l <"$LOG/server.log")" = "$server_lines" ] || { echo "idle: the server log got new lines" >&2; return 1; }
  [ "$(idle_app_log)" = "$app_log" ] || { echo "idle: the app's log got new lines" >&2; return 1; }
  echo "idle: same connection, no new server or app log line in $seconds s" | tee "$EVIDENCE/idle-ok.txt"
  play_clip_until_heard idle no || {
    echo "no fresh wake_word_heard -> request_heard after the idle time" >&2
    return 1
  }
  echo "after the idle time the wake clip started a request in attempt $attempt" | tee "$EVIDENCE/idle-attempts.txt"
  idle_app_log >"$EVIDENCE/idle-app-log.txt"
  strip_ansi "$LOG/server.log" >"$EVIDENCE/server-after-idle.log" || true
}
IDLE=skipped
if [ -n "${IDLE_CHECK:-}" ]; then
  IDLE=failed
  if [ "$RECOVERY" = ok ] && idle_stage; then IDLE=ok; fi
  db -header -column "select decision_id, from_state, to_state, reason_code, reason_text from summoning_decisions where device_id='$phone_id' order by decision_id" \
    | tee "$EVIDENCE/summoning_decisions-after-idle.txt"
fi

adb logcat -d >"$EVIDENCE/logcat-full.txt" || true

say "done: evidence in $EVIDENCE"
echo "main: ok"
echo "recovery: $RECOVERY"
echo "idle: $IDLE"
[ "$RECOVERY" = ok ] && [ "$IDLE" != failed ]
