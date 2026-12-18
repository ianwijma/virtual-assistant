#!/usr/bin/env bash
# The joined run of milestone 2 ("The joined screens"): the real server, the
# admin panel, the desktop app and the phone, set up and used together, with a
# screenshot and a clause per step. It is started by hand, not by CI:
#
#   JOINED_TOOLS=/path/to/tools bash apps/server/tests/joined_screens/run.sh
#
# Every run gets a fresh folder under target/joined-screens (mktemp -d), or the
# folder named in OUT, which must not exist. A sqlite3 query that fails fails
# the run.
#
# What it does, in order (each step is a clause in $EVIDENCE/clauses.txt as
# `name: ok|failed (why)`):
#   1. the mail sink, the stub Ollama and target/debug/heem-server on an empty
#      data dir, mDNS announce on;
#   2. panel.ts (Playwright): first-run set-up through the panel's wizard, and
#      the sign-in with the mailed code;
#   3. desktop.ts (the built debug app, no HEEM_CLIENT_FAKE, a fresh
#      XDG_DATA_HOME): set-up finds the server in the mDNS list, picks it and
#      pairs as a Personal device of the admin;
#   4. panel: a new assistant with Notifications, the admin's, on the desktop;
#      desktop: it shows, with its figure;
#   5. desktop Chat: the stub makes the assistant call notifications.send; the
#      row, the card and the launcher (ctrl+space) show it; it is answered;
#   6. desktop Chat: the stub's reply shows;
#   7. desktop: a list item and a timer; phone (emulator, paired through its
#      own set-up): both show; the timer rings and is snoozed;
#   8. desktop settings: Density is saved; the panel's Audit shows it;
#   9. the fake check (cargo nextest run -p heem-server --test joined_screens).
# The exit status is non-zero when a clause failed.
#
# Needs, built first (nothing here builds them):
#   cargo build -p heem-server
#   just wasm-bundle && bun run --filter @heem/web-admin build
#   bun run --filter @heem/figure-view wasm:build
#   (cd apps/client && bun run tauri build --debug --no-bundle)
#   (cd apps/client && bun run tauri android build --apk --debug --target x86_64 --ci --config '{"version":"0.0.1-dev"}')
# and: bun, sqlite3, ffmpeg, unzip, Xvfb, unshare, ip, adb, the emulator with
# the AVD `heem-phone`, the voice models (~/.cache/heem-voice-models, linked
# into the data dir like the other proofs do), and the Playwright chromium.
# JOINED_TOOLS is a folder with the tools that need no root (see the headers of
# scripts/desktop-screens-proof.sh and scripts/launcher-proof.sh):
#   bin/tauri-driver
#   usr/bin/WebKitWebDriver, usr/bin/xdotool, usr/bin/openbox
#   (a window manager, so the launcher gets the focus; its libraries are in
#   usr/lib/x86_64-linux-gnu, its configuration in etc/xdg/openbox)
# SKIP_PHONE=1 leaves the phone out (its clauses are recorded as skipped and
# count as failed). STOP_AFTER=<clause number> stops after that clause.
#
# The server talks to Ollama only at 127.0.0.1:11434, which the host's own
# Ollama may hold, so the run re-executes itself in a network namespace of its
# own (unshare -rn, with a pid namespace so that nothing outlives it). There
# lo is up with multicast (for mDNS), and everything runs in it: the emulator,
# adb, Xvfb, tauri-driver, the server, the stub, the mail sink and Playwright.
# The phone reaches the server at 10.0.2.2.
set -euo pipefail

REPO="$(cd "$(dirname "$0")/../../../.." && pwd)"
HERE="$REPO/apps/server/tests/joined_screens"

if [ -z "${JOINED_IN_NAMESPACE:-}" ]; then
  # A fresh folder for every run: a unique one, or the one asked for in OUT,
  # which must not exist yet (an old run's data would make the run lie).
  if [ -n "${OUT:-}" ]; then
    OUT="$(realpath -m "$OUT")"
    [ ! -e "$OUT" ] || { echo "OUT already exists: $OUT" >&2; exit 1; }
    mkdir -p "$OUT"
  else
    mkdir -p "$REPO/target/joined-screens"
    OUT="$(mktemp -d "$REPO/target/joined-screens/run-$(date +%Y%m%d-%H%M%S)-XXXXXX")"
  fi
  echo "this run's folder: $OUT"
  exec env JOINED_IN_NAMESPACE=1 OUT="$OUT" unshare --map-root-user --net --pid --fork --kill-child --mount-proc bash "$0" "$@"
fi
ip link set lo up
ip link set lo multicast on
ip route add 224.0.0.0/4 dev lo

: "${JOINED_TOOLS:?set JOINED_TOOLS to the folder of the tools (see the header)}"
TAURI_DRIVER="${TAURI_DRIVER:-$JOINED_TOOLS/bin/tauri-driver}"
WEBKIT_WEBDRIVER="${WEBKIT_WEBDRIVER:-$JOINED_TOOLS/usr/bin/WebKitWebDriver}"
XDOTOOL="${XDOTOOL:-$JOINED_TOOLS/usr/bin/xdotool}"
WINDOW_MANAGER="${WINDOW_MANAGER:-$JOINED_TOOLS/usr/bin/openbox}"
for tool in "$TAURI_DRIVER" "$WEBKIT_WEBDRIVER" "$XDOTOOL" "$WINDOW_MANAGER"; do
  [ -x "$tool" ] || { echo "missing tool: $tool" >&2; exit 1; }
done

EVIDENCE="$OUT/evidence"
DATA="$OUT/data"
APP_HOME="$OUT/app-home" # the app's own data dir (XDG), so it starts unpaired
LOG="$OUT/logs"
MAIL_DIR="$OUT/mail"
DB="$DATA/heem.db"
CLAUSES="$EVIDENCE/clauses.txt"
mkdir -p "$EVIDENCE" "$DATA" "$APP_HOME" "$LOG"
chmod 700 "$DATA"

EMAIL="admin@example.org"
HOUSEHOLD_NAME="Joined"
ASSISTANT_NAME="Juno"
SET_UP_ASSISTANT="Heem"
DESKTOP_NAME="joined-desktop"
PHONE_NAME="joined-phone"
NOTIFICATION_TITLE="Heem joined run"
LIST_NAME="Joined list"
ITEM_TEXT="Joined milk"
TIMER_LABEL="Joined timer"
TIMER_SECONDS=45
# The density the desktop step chooses; the database row and the Audit row are
# both checked against it (the setting starts as "compact").
DENSITY_VALUE=roomy
# What the stub answers; the reply tags are not shown in the chat.
STUB_REPLY='Hello [[smile]] from the joined run. [[pause:300]] Glad to help.'
STUB_REPLY_SHOWN='from the joined run'
HTTPS_PORT=8443
HTTP_PORT=8080
MAIL_PORT=2525
STUB_PORT=11434
DRIVER_PORT=4444
PANEL_PORT=4501
DESKTOP_PORT=4502
DISPLAY_NUMBER="${DRIVE_DISPLAY:-:79}"
AVD="${AVD:-heem-phone}"
APK="${APK:-$REPO/apps/client/src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk}"
APP_BINARY="${APP_BINARY:-$REPO/apps/client/src-tauri/target/debug/heem-client}"
PANEL_DIST="$REPO/apps/web-admin/dist"
MODELS="${HEEM_VOICE_MODELS:-$HOME/.cache/heem-voice-models}"
PIDS=()
FAILED=0
: >"$CLAUSES"

say() { printf '\n== %s\n' "$*"; }
# The server writes while the run reads: wait for its lock instead of failing.
# A query that fails is written to db-errors.txt and fails the run (finish).
db() {
  local out
  if ! out="$(sqlite3 -cmd ".timeout 5000" "$DB" "$@" 2>&1)"; then
    printf 'sqlite3 %s: %s\n' "$*" "$out" >>"$EVIDENCE/db-errors.txt"
    return 1
  fi
  [ -z "$out" ] || printf '%s\n' "$out"
}
# A table of the database as evidence; a failed query still fails the run.
db_dump() { # file, sql
  db -header -column "$2" >"$EVIDENCE/$1" || true
}
port_free() { ! (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null; }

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

# shellcheck source=phone.sh
. "$HERE/phone.sh"

cleanup() {
  say "stopping what this run started"
  # The panel and the desktop server end their browser and their app first.
  curl -s --max-time 10 "http://127.0.0.1:$DESKTOP_PORT/stop" >/dev/null 2>&1 || true
  curl -s --max-time 10 "http://127.0.0.1:$PANEL_PORT/stop" >/dev/null 2>&1 || true
  if [ -n "$SERIAL" ]; then adb emu kill >/dev/null 2>&1 || true; fi
  for pid in "${PIDS[@]}"; do kill "$pid" 2>/dev/null || true; done
  sleep 2
  for pid in "${PIDS[@]}"; do kill -9 "$pid" 2>/dev/null || true; done
}
trap cleanup EXIT

# clause <name> <ok | ok (note) | failed (why)>
clause() {
  echo "$1: $2" >>"$CLAUSES"
  echo "[clause] $1: $2"
  case "$2" in ok*) ;; *) FAILED=1 ;; esac
}
# stop here when STOP_AFTER names this clause number
maybe_stop() { # clause number
  if [ "${STOP_AFTER:-}" = "$1" ]; then
    say "STOP_AFTER=$1"
    finish
  fi
}
ask() { curl -s --max-time 900 "http://127.0.0.1:$1/$2" || echo "failed (no answer from port $1)"; }
# Run a step of panel.ts (4501) or desktop.ts (4502); sets ANSWER.
step() { # port, step
  ANSWER="$(ask "$1" "$2" | head -n 1)"
  [ -n "$ANSWER" ] || ANSWER="failed (empty answer)"
}
# The answer of the last step, or a failure when the database does not agree
# (the server may need a few seconds to write what the app already shows).
need() { # description, shell condition
  if [[ "$ANSWER" == ok* ]] && ! wait_for 20 "$1" "$2" 2>/dev/null; then
    ANSWER="failed (the server's database: $1)"
  fi
}

finish() {
  say "summary"
  if [ -s "$EVIDENCE/db-errors.txt" ]; then
    clause "database queries" "failed (a sqlite3 query failed, see $EVIDENCE/db-errors.txt)"
  fi
  tee "$EVIDENCE/summary.txt" <"$CLAUSES"
  echo "evidence: $EVIDENCE"
  if [ "$FAILED" -ne 0 ]; then
    echo "the joined run has failed clauses" >&2
    exit 1
  fi
  exit 0
}

for port in "$STUB_PORT" "$HTTPS_PORT" "$HTTP_PORT" "$MAIL_PORT" "$DRIVER_PORT" "$PANEL_PORT" "$DESKTOP_PORT"; do
  port_free "$port" || { echo "127.0.0.1:$port is taken inside the namespace" >&2; exit 1; }
done
for built in "$REPO/target/debug/heem-server" "$APP_BINARY" "$PANEL_DIST/index.html" "$APK"; do
  [ -e "$built" ] || { echo "not built: $built (see the header)" >&2; exit 1; }
done
[ -d "$MODELS" ] && ln -s "$MODELS" "$DATA/models"
cd "$REPO"

# ---- 1. The mail sink, the stub AI and the server, on an empty data dir
say "1. the mail sink, the stub Ollama and the server"
start mail-sink bun scripts/proof-mail-sink.ts "$MAIL_PORT" "$MAIL_DIR"
# The first typed turn makes the AI call notifications.send; every other turn
# gets STUB_REPLY. The notification is sent to the desktop device (a tool may
# name a person or a device): sent to the person, it would go to the admin's
# phone or only into the history, and the desktop would never show a card.
printf '%s' "$NOTIFICATION_TITLE" >"$OUT/notification-title"
STUB_PORT="$STUB_PORT" STUB_TITLE_FILE="$OUT/notification-title" STUB_REPLY="$STUB_REPLY" STUB_REPLY_ECHO=1 \
  STUB_TOOL_ARGS="{\"device\":\"$DESKTOP_NAME\",\"title\":\"$NOTIFICATION_TITLE\",\"body\":\"Sent by the assistant\"}" \
  start stub-ollama bun scripts/stub-ollama.ts
RUST_LOG=info start server target/debug/heem-server --data-dir "$DATA" --admin-dir "$PANEL_DIST" --https-port "$HTTPS_PORT" --http-port "$HTTP_PORT"
if wait_for 90 "the server" 'grep -q "HTTPS on" "$LOG/server.log"' && wait_for 20 "the stub" 'grep -q listening "$LOG/stub-ollama.log"'; then
  if PEOPLE_AT_START="$(db "select count(*) from people")" && [ "$PEOPLE_AT_START" = 0 ]; then
    clause "1 start: mail sink, stub AI and server on an empty data dir" ok
  else
    clause "1 start: mail sink, stub AI and server on an empty data dir" "failed (the data dir was not empty, or its database cannot be read: ${PEOPLE_AT_START:-no answer})"
  fi
else
  clause "1 start: mail sink, stub AI and server on an empty data dir" "failed (see $LOG/server.log)"
fi
maybe_stop 1

# The virtual display, the window manager (the launcher needs a focus), tauri-driver.
say "the display, the panel's browser and the desktop app's driver"
start xvfb Xvfb "$DISPLAY_NUMBER" -screen 0 1440x900x24 -nolisten tcp
export DISPLAY="$DISPLAY_NUMBER"
unset WAYLAND_DISPLAY XAUTHORITY EGL_PLATFORM
export GDK_BACKEND=x11
wait_for 20 "the display" "[ -e /tmp/.X11-unix/X${DISPLAY_NUMBER#:} ]"
LD_LIBRARY_PATH="$JOINED_TOOLS/usr/lib/x86_64-linux-gnu" XDG_DATA_DIRS="$JOINED_TOOLS/usr/share:/usr/share" \
  start window-manager "$WINDOW_MANAGER" --config-file "$JOINED_TOOLS/etc/xdg/openbox/rc.xml"
sleep 2
unset HEEM_CLIENT_FAKE HEEM_CLIENT_WALK
XDG_DATA_HOME="$APP_HOME" start tauri-driver "$TAURI_DRIVER" --native-driver "$WEBKIT_WEBDRIVER" --port "$DRIVER_PORT"
wait_for 20 "tauri-driver" "! port_free $DRIVER_PORT"

CONTROL_ENV=(EVIDENCE="$EVIDENCE" MAIL_DIR="$MAIL_DIR" HOUSEHOLD_NAME="$HOUSEHOLD_NAME" ASSISTANT_NAME="$ASSISTANT_NAME" DESKTOP_NAME="$DESKTOP_NAME" SET_UP_ASSISTANT="$SET_UP_ASSISTANT")
env "${CONTROL_ENV[@]}" CONTROL_PORT="$PANEL_PORT" ORIGIN="https://localhost:$HTTPS_PORT" MAIL_PORT="$MAIL_PORT" ADMIN_EMAIL="$EMAIL" \
  SETTING_PHRASE="density of $DESKTOP_NAME" \
  bun "$HERE/panel.ts" >"$LOG/panel.log" 2>&1 &
PIDS+=("$!")
env "${CONTROL_ENV[@]}" CONTROL_PORT="$DESKTOP_PORT" DRIVER_URL="http://127.0.0.1:$DRIVER_PORT" APP_BINARY="$APP_BINARY" EMAIL="$EMAIL" \
  DEVICE_NAME="$DESKTOP_NAME" NOTIFICATION_TITLE="$NOTIFICATION_TITLE" TIMER_LABEL="$TIMER_LABEL" \
  LIST_NAME="$LIST_NAME" ITEM_TEXT="$ITEM_TEXT" TIMER_SECONDS="$TIMER_SECONDS" STUB_REPLY_SHOWN="$STUB_REPLY_SHOWN" DENSITY_VALUE="$DENSITY_VALUE" DB="$DB" XDOTOOL="$XDOTOOL" \
  bun "$HERE/desktop.ts" >"$LOG/desktop.log" 2>&1 &
PIDS+=("$!")
wait_for 60 "the panel's step server" "! port_free $PANEL_PORT"
wait_for 20 "the desktop's step server" "! port_free $DESKTOP_PORT"

if [ -z "${SKIP_PHONE:-}" ]; then
  # The emulator boots while the panel and the desktop are set up.
  phone_boot
fi

# ---- 2. The panel: first-run set-up and the sign-in with the mailed code
say "2. the panel's first-run set-up"
step "$PANEL_PORT" setup
need "no admin person with $EMAIL" "[ \"\$(db \"select count(*) from people where email='$EMAIL'\")\" = 1 ]"
clause "2 panel: first-run set-up and sign-in with the mailed code" "$ANSWER"
maybe_stop 2

# ---- 3. The desktop finds the server over mDNS and pairs
say "3. the desktop app"
step "$DESKTOP_PORT" start
if [[ "$ANSWER" == ok* ]]; then
  step "$DESKTOP_PORT" pair
  need "no personal device $DESKTOP_NAME of $EMAIL" "[ \"\$(db \"select count(*) from devices d join people p on p.person_id=d.person_id where d.device_name='$DESKTOP_NAME' and d.device_kind='personal' and p.email='$EMAIL'\")\" = 1 ]"
fi
clause "3 desktop finds the server over mDNS and pairs" "$ANSWER"
maybe_stop 3

# ---- 4. The panel adds an assistant; the desktop shows it with its figure
say "4. a new assistant"
step "$PANEL_PORT" assistant
need "the assistant $ASSISTANT_NAME is not the admin's with Notifications on the desktop" \
  "[ \"\$(db \"select count(*) from assistants a join people p on p.person_id=a.owner_person_id join assistant_devices ad on ad.assistant_id=a.assistant_id join devices d on d.device_id=ad.device_id where a.name='$ASSISTANT_NAME' and p.email='$EMAIL' and d.device_name='$DESKTOP_NAME'\")\" = 1 ]"
db_dump db-assistants.txt "select assistant_id, name, owner_person_id, figure_id, provider_name, model_name from assistants"
clause "4 panel adds the assistant (Notifications, the admin's, on the desktop)" "$ANSWER"
figure_differs() {
  [ "$(db "select count(*) from assistants where name='$ASSISTANT_NAME' and figure_id is not null and figure_id is not (select figure_id from assistants where name='$SET_UP_ASSISTANT')")" = 1 ]
}
# The desktop shows only the first assistant assigned to it, and that is the
# set-up assistant (on every device). Issue #516: the desktop will later
# support several assistants, as the phone does. Until then, the run takes the
# set-up assistant off the desktop first, as a step of its own, and then
# checks that the new assistant is the one shown. The figure choice in the
# panel is issue #517.
echo "note: the desktop shows only the first assigned assistant (issue #516: the desktop will later support several assistants, as the phone does); the set-up assistant is taken off the desktop before the check; the figure choice is issue #517" >>"$CLAUSES"
echo "[note] the set-up assistant is taken off the desktop, then the desktop is checked (issue #516; figure choice: issue #517)"
step "$PANEL_PORT" set_up_assistant_off_desktop
SET_UP_OFF_ANSWER="$ANSWER"
echo "[step] set_up_assistant_off_desktop: $SET_UP_OFF_ANSWER"
if [[ "$ANSWER" == ok* ]]; then
  step "$DESKTOP_PORT" "assistant_shows?wait=90"
  need "the figure of $ASSISTANT_NAME is the set-up assistant's" figure_differs
  [[ "$ANSWER" == ok* ]] && ANSWER="ok ($ANSWER; after: $SET_UP_OFF_ANSWER)" || true
fi
clause "4 desktop shows the new assistant and its figure" "$ANSWER"
maybe_stop 4

# ---- 5. A notification: row, card, launcher, answered
say "5. a notification from the assistant"
step "$DESKTOP_PORT" notify
need "no notification titled $NOTIFICATION_TITLE" "[ \"\$(db \"select count(*) from notifications where title='$NOTIFICATION_TITLE'\")\" -ge 1 ]"
NOTIFY_ANSWER="$ANSWER"
if [[ "$NOTIFY_ANSWER" == ok* ]]; then
  # Acknowledge (crates/core/src/notifications/hub.rs, NotificationAction::Acknowledge)
  # moves the one notification to the settled section (notifications.section),
  # clears a snooze, and writes no reply: no notification_answers row (a reply
  # does) and no notification_snoozes row (Snooze does).
  SECTION_BEFORE="$(db "select section from notifications where title='$NOTIFICATION_TITLE'")"
  step "$DESKTOP_PORT" acknowledge
  need "Acknowledge did not settle the one notification without a reply or a snooze (it was in section '$SECTION_BEFORE')" \
    "[ '$SECTION_BEFORE' != settled ] && [ \"\$(db \"select count(*) from notifications n where n.title='$NOTIFICATION_TITLE' and n.section='settled' and not exists (select 1 from notification_snoozes s where s.notification_id=n.notification_id) and not exists (select 1 from notification_answers a where a.notification_id=n.notification_id)\")\" = 1 ] && [ \"\$(db \"select count(*) from notifications where title='$NOTIFICATION_TITLE'\")\" = 1 ]"
  [[ "$ANSWER" == ok* ]] && ANSWER="ok ($NOTIFY_ANSWER; Acknowledge: the one notification went from '$SECTION_BEFORE' to 'settled', with no snooze row and no answer row)" || true
else
  ANSWER="$NOTIFY_ANSWER"
fi
db_dump db-notifications.txt "select * from notifications"
db_dump db-notification-answers.txt "select * from notification_answers"
db_dump db-notification-snoozes.txt "select * from notification_snoozes"
clause "5 notification on Overview row, card and launcher, answered" "$ANSWER"
maybe_stop 5

# ---- 6. A typed turn gets the stub's reply
say "6. chat reply"
step "$DESKTOP_PORT" chat
clause "6 chat shows the stub's reply" "$ANSWER"
step "$DESKTOP_PORT" chat_lines_once
clause "6 chat transcript shows each line once" "$ANSWER"
maybe_stop 6

# ---- 7. A list item and a timer on the desktop; the phone shows both; the timer rings and is snoozed
say "7. lists and timers on the desktop and the phone"
if [ -n "${SKIP_PHONE:-}" ]; then
  PHONE_RESULT="failed (skipped: SKIP_PHONE=1)"
else
  phone_wait_boot
  if phone_install && phone_pair; then PHONE_RESULT=ok; else PHONE_RESULT="failed (the phone did not pair, see $EVIDENCE)"; phone_shot phone-pair-failed || true; fi
fi
step "$DESKTOP_PORT" list_item
need "no list item $ITEM_TEXT in $LIST_NAME" "[ \"\$(db \"select count(*) from list_items i join lists l on l.list_id=i.list_id where l.list_name='$LIST_NAME' and i.item_text='$ITEM_TEXT'\")\" = 1 ]"
LIST_ANSWER="$ANSWER"
PHONE_LIST=failed
PHONE_TIMER=failed
if [[ "$PHONE_RESULT" == ok ]]; then
  if phone_open_area Lists && phone_wait_text "$LIST_NAME*" 60 && tap_text "$LIST_NAME*" notbar && phone_wait_text "$ITEM_TEXT*" 40; then
    PHONE_LIST=ok
  fi
  phone_shot phone-2-list
fi
# The timer is made after the phone's list check, so it has not rung by the
# time the phone looks for it.
step "$DESKTOP_PORT" timer
need "no timer $TIMER_LABEL" "[ \"\$(db \"select count(*) from timers where label='$TIMER_LABEL'\")\" = 1 ]"
TIMER_ANSWER="$ANSWER"
if [[ "$PHONE_RESULT" == ok ]]; then
  if phone_open_area Timers && phone_wait_text "$TIMER_LABEL*" 60; then PHONE_TIMER=ok; fi
  phone_shot phone-3-timer
  ui_dump && cp "$UI_XML" "$EVIDENCE/phone-ui-timers.xml" || true
fi
step "$DESKTOP_PORT" ring_snooze
# A failed query is recorded by db and fails the run in finish.
TIMER_ID="$(db "select timer_id from timers where label='$TIMER_LABEL'")" || TIMER_ID=""
db_dump db-timer.txt "select * from timers where label='$TIMER_LABEL'"
db_dump db-timer-events.txt "select seq, kind, at from events where record_key='timer:$TIMER_ID' order by seq"
need "no timer.snoozed_on_device in the timer's log" "[ \"\$(db \"select count(*) from events where record_key='timer:$TIMER_ID' and kind='timer.snoozed_on_device'\")\" -ge 1 ]"
SNOOZE_ANSWER="$ANSWER"
if [[ "$LIST_ANSWER" == ok* && "$TIMER_ANSWER" == ok* && "$PHONE_RESULT" == ok && "$PHONE_LIST" == ok && "$PHONE_TIMER" == ok && "$SNOOZE_ANSWER" == ok* ]]; then
  clause "7 list item and timer on the desktop and the phone; the timer rings and is snoozed" "ok ($LIST_ANSWER; $TIMER_ANSWER; the phone shows the list item and the timer; $SNOOZE_ANSWER)"
else
  clause "7 list item and timer on the desktop and the phone; the timer rings and is snoozed" "failed (list: $LIST_ANSWER; timer: $TIMER_ANSWER; phone pairs: $PHONE_RESULT; phone shows the list: $PHONE_LIST; phone shows the timer: $PHONE_TIMER; ring and snooze: $SNOOZE_ANSWER)"
fi
maybe_stop 7

# ---- 8. A setting changed on the desktop shows in the panel's Audit view
say "8. Density and the Audit view"
step "$DESKTOP_PORT" density
if [[ "$ANSWER" == ok* ]]; then
  DENSITY_ANSWER="$ANSWER"
  # The server may need a few seconds to write what the app already saved.
  need "the server holds no density change to $DENSITY_VALUE" "[ \"\$(db \"select count(*) from setting_changes where setting_key='density' and trim(new_value_json, '\\\"')='$DENSITY_VALUE'\")\" -ge 1 ]"
fi
if [[ "$ANSWER" == ok* ]]; then
  db_dump db-setting-changes.txt "select * from setting_changes"
  # The value before the change, when the server holds one (else the row says "Not set").
  OLD_DENSITY="$(db "select trim(coalesce(old_value_json, ''), '\"') from setting_changes where setting_key='density' and trim(new_value_json, '\"')='$DENSITY_VALUE' order by setting_change_id desc limit 1")"
  step "$PANEL_PORT" "audit?value=$DENSITY_VALUE&old=$OLD_DENSITY"
  [[ "$ANSWER" == ok* ]] && ANSWER="ok ($DENSITY_ANSWER; $ANSWER)" || true
fi
clause "8 Density saved on the desktop shows in the panel's Audit view" "$ANSWER"
maybe_stop 8

# ---- 9. The fake check
say "9. the fake check"
if cargo nextest run -p heem-server --test joined_screens >"$LOG/fake-check.log" 2>&1; then
  clause "9 fake check (cargo nextest run -p heem-server --test joined_screens)" ok
else
  clause "9 fake check (cargo nextest run -p heem-server --test joined_screens)" "failed (see $LOG/fake-check.log)"
fi

cp "$LOG/server.log" "$EVIDENCE/server.log" 2>/dev/null || true
finish
