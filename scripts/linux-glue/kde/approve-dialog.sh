#!/usr/bin/env bash
# Test session only: approves KDE's "Global Shortcuts Requested" dialog (shown by
# xdg-desktop-portal-kde on BindShortcuts) by pressing Return, which is its
# default button. Every second a KWin script lists the window captions into the
# kwin log; when the dialog is there, Return goes in through the fake-input
# protocol (fake-input-key). Runs for the life of the session.
here=$(cd "$(dirname "$0")" && pwd)
kwin_log=/tmp/kwin.log
call() {
  gdbus call --session --dest org.kde.KWin --object-path /Scripting \
    --method "org.kde.kwin.Scripting.$1" "${@:2}" >/dev/null 2>&1
}
n=0
while sleep 1; do
  n=$((n + 1))
  before=$(grep -c -a 'WINDOWS-NOW' "$kwin_log")
  call loadScript "$here/list-windows.js" "approve$n"
  call start
  sleep 0.3
  call unloadScript "approve$n"
  after=$(grep -c -a 'WINDOWS-NOW' "$kwin_log")
  [ "$after" -gt "$before" ] || continue
  if grep -a 'WINDOWS-NOW' "$kwin_log" | tail -1 | grep -q 'Global Shortcuts Requested'; then
    fake-input-key 28 0   # Return
    echo "approved the Global Shortcuts dialog"
  fi
done
