#!/usr/bin/env bash
# The Android voice proof, on a real heem-server and the real app in an emulator:
#   A. a recorded wake clip fed into the emulator's microphone, with the screen
#      off, starts a request (summoning_decisions: wake_word_heard -> request_heard);
#   B. the request makes the (stub) AI call `notifications.send`, and the
#      notification shows in the Android notification shade.
# Evidence (logs, database rows, screenshots) goes to $EVIDENCE.
#
# Needs: the debug x86_64 APK (built here when missing), the AVD `heem-phone`,
# the voice models, bun, adb, sqlite3 and cargo. See the `android-voice-proof`
# recipe in the justfile.
set -euo pipefail

REPO="$(cd "$(dirname "$0")/.." && pwd)"
OUT="${PROOF_DIR:-$REPO/target/android-voice-proof}"
EVIDENCE="${EVIDENCE:-$OUT/evidence}"
MODELS="${HEEM_VOICE_MODELS:-$HOME/.cache/heem-voice-models}"
AVD="${AVD:-heem-phone}"
WAKE_CLIP="${WAKE_CLIP:-$MODELS/sherpa-onnx-moonshine-tiny-en-int8/test_wavs/0.wav}"
APK="$REPO/apps/client/src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk"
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
  say "stopping the emulator, the server and the helpers"
  adb emu kill >/dev/null 2>&1 || true
  for pid in "${PIDS[@]}"; do kill "$pid" 2>/dev/null || true; done
  sleep 2
  pkill -9 -x qemu-system-x86 2>/dev/null || true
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

rm -rf "$OUT"
mkdir -p "$LOG" "$EVIDENCE" "$DATA"
chmod 700 "$DATA"
ln -s "$MODELS" "$DATA/models"

say "building the server"
(cd "$REPO" && cargo build -p heem-server)
if [ ! -f "$APK" ]; then
  say "building the APK"
  (cd "$REPO/apps/client" && bun run tauri android build --apk --debug --target x86_64 --ci --config '{"version":"0.0.1-dev"}')
fi

say "starting the mail sink, the stub Ollama and the server"
cd "$REPO"
start mail-sink bun scripts/proof-mail-sink.ts "$MAIL_PORT" "$OUT/mail"
STUB_PORT="$STUB_PORT" STUB_TOOL_ARGS="{\"device\":\"$DEVICE_NAME\",\"title\":\"Heem proof\",\"body\":\"Sent by the assistant\"}" \
  start stub-ollama bun scripts/stub-ollama.ts
RUST_LOG=info \
  start server target/debug/heem-server --data-dir "$DATA" --https-port "$HTTPS_PORT" --http-port 8080
wait_for 60 "the server" 'grep -q "HTTPS on" "$LOG/server.log"'

say "first-run set-up over the connection (mail, admin, assistant, speech, wake phrase)"
bun scripts/proof-setup.ts "$HTTPS_PORT" "$MAIL_PORT" "$OUT/mail" "$EMAIL"

say "booting the emulator $AVD"
start emulator emulator -avd "$AVD" -no-window -no-snapshot -no-boot-anim -gpu swiftshader_indirect -grpc "$GRPC_PORT"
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
heard() { [ "$(db "select count(*) from summoning_decisions where device_id='$phone_id' and reason_code='request_heard'")" -ge 1 ]; }

# The emulator's virtual microphone is moody: a microphone that the app opened
# while the keyboard was in use (and sometimes any other) delivers only zeros,
# and the clip is lost. A fresh start of the paired app, which signs in with its
# kept credential, gets a live microphone most of the time. So the proof starts
# the app, turns the screen off and plays the clip, and starts over when no
# request was heard (at most 4 times, and says how many it needed).
for attempt in 1 2 3 4; do
  say "attempt $attempt: restarting the paired app, screen off, then the wake clip"
  adb shell input keyevent KEYCODE_WAKEUP
  adb shell am force-stop app.heem.client
  adb shell am start -n app.heem.client/.MainActivity
  sleep 20
  adb shell input keyevent KEYCODE_SLEEP
  sleep 5
  adb shell dumpsys power | grep 'mWakefulness=' | tee "$EVIDENCE/screen-state.txt"
  grep -q 'mWakefulness=Asleep' "$EVIDENCE/screen-state.txt"
  rm -f "$PLAY_CLIP"
  bun scripts/emulator-inject-audio.ts "$WAKE_CLIP" "$GRPC_PORT" "$PLAY_CLIP" >"$LOG/microphone-$attempt.log" 2>&1 &
  injector=$!
  sleep 2
  touch "$PLAY_CLIP"
  wait_for 30 "the clip to be played" '[ ! -e "$PLAY_CLIP" ]' || true
  heard_it=no
  if wait_for 20 "request_heard for the phone" heard; then heard_it=yes; fi
  kill -TERM "$injector" 2>/dev/null || true # a proper end hands the microphone back
  wait "$injector" 2>/dev/null || true
  [ "$heard_it" = yes ] && break
done
[ "$heard_it" = yes ]
echo "the wake clip started a request in attempt $attempt" | tee "$EVIDENCE/attempts.txt"
sleep 5

say "evidence"
db -header -column "select decision_id, from_state, to_state, reason_code, reason_text from summoning_decisions where device_id='$phone_id' order by decision_id" \
  | tee "$EVIDENCE/summoning_decisions.txt"
[ "$(db "select count(*) from summoning_decisions where device_id='$phone_id' and reason_code='wake_word_heard'")" -ge 1 ]
strip_ansi "$LOG/server.log" >"$EVIDENCE/server.log"
cp "$LOG/stub-ollama.log" "$EVIDENCE/stub-ollama.log"

say "the notification (B)"
wait_for 30 "the notification on the phone" "adb shell dumpsys notification --noredact | grep -q 'Heem proof'"
adb shell dumpsys notification --noredact | grep -B3 -A12 'Heem proof' >"$EVIDENCE/dumpsys-notification.txt" || true
adb shell input keyevent KEYCODE_WAKEUP
sleep 2
adb shell cmd statusbar expand-notifications
sleep 3
shot 02-notification-shade
adb shell cmd statusbar collapse
adb logcat -d | grep -E 'HeemVoice|app\.heem\.client|NotificationService.*heem' | grep -v 's_gl' | tail -n 200 >"$EVIDENCE/logcat.txt" || true
strip_ansi "$LOG/server.log" >"$EVIDENCE/server.log"

say "done: evidence in $EVIDENCE"
