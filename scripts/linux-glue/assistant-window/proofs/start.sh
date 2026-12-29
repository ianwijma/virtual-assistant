#!/usr/bin/env bash
# X11 with the window manager in $WM. Two other ways to come to the launcher
# than an ordinary start, which x11.sh has. Each ends with a list of the device's
# own copy that opens in it. Home is out of reach the whole time.
# CASE=tray: a start at login, and then the key.
# CASE=setup: the set-up goes on with its last step, the voice. Home does not
# answer, so it ends by itself after 15 seconds.
set -u
[ "${1:-}" = --inner ] || exec dbus-run-session -- bash "$0" --inner
. /proofs/common.sh
export DISPLAY=:99 GDK_BACKEND=x11 XDG_SESSION_TYPE=x11 XDG_CURRENT_DESKTOP="${WM%% *}"
export WEBKIT_DISABLE_COMPOSITING_MODE=1
Xvfb $DISPLAY -screen 0 1280x800x24 >/dev/null 2>&1 &
sleep 1
$WM >/dev/null 2>&1 &
sleep 2
unpack
seed

window() { xwininfo -root -tree | grep "\"$1\"" | awk '{print $1}' | head -1; }
visible() { [ -n "$(window "$1")" ] && xwininfo -id "$(window "$1")" | grep -q IsViewable; }
launcher() { visible 'Heem launcher'; }
in_front() { [ "$(xdotool getactivewindow 2>/dev/null)" = "$((16#$(window "$1" | cut -c3-)))" ]; }
measures() { xwininfo -id "$(window 'Heem launcher')" | awk '/Width|Height/{printf "%s%s", sep, $NF; sep=" "}'; }
# A list the device took from home earlier, as in x11.sh.
sqlite3 "$db" "INSERT INTO log_read_positions VALUES ('household', 1);
  INSERT INTO saved_log_events (log_id, seq, event_kind, record_key, stored_at_ms, event_fields_json)
    VALUES ('household', 1, 'list.created', 'list:g', $(date +%s%3N),
      '{\"list_id\":\"g\",\"list_name\":\"Groceries\",\"list_kind\":\"checklist\"}');" || exit 2

case "$CASE" in
  tray)
    $app --in-tray >~/app.log 2>&1 &
    pid=$!
    until_true 60 "[ -n \"\$(window 'Heem launcher')\" ]"
    sleep 5
    check "a start in the tray opens no window" \
      "kill -0 $pid && ! launcher && ! visible Heem && ! visible 'Heem settings'"
    xdotool key ctrl+space
    until_true 20 launcher
    sleep 1
    ;;
  setup)
    sqlite3 "$db" "INSERT OR REPLACE INTO last_page (id, page_location) VALUES (1, 'setup_voice');" || exit 2
    start
    until_true 60 "visible Heem"
    sleep 5
    check "the start goes on with the set-up, without the launcher" \
      "visible Heem && ! visible 'Heem settings' && ! launcher"
    import -window root /out/setup.png
    until_true 60 launcher
    sleep 2
    check "its end opens the launcher, and its window is gone" \
      "launcher && ! visible Heem && ! visible 'Heem settings' && kill -0 $pid"
    ;;
  *) echo "CASE is tray or setup"; exit 2 ;;
esac

check "the launcher has the keyboard" "in_front 'Heem launcher'"
xdotool type groceries
sleep 1
xdotool key Return
until_true 10 "[ \"\$(measures)\" = '760 560' ]"
check "a list of the device's copy opens in it" "launcher && [ \"\$(measures)\" = '760 560' ]"
sleep 1
import -window root /out/list.png
finish "$CASE"
