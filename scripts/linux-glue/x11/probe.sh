#!/usr/bin/env bash
# Stand-in "app" for the X11 session: a real global key grab (xbindkeys, like the
# Tauri plugin's XGrabKey) that prints a line when Ctrl+Space arrives.
CONF=$(mktemp)
printf '"echo PROBE-KEY-PRESSED-x11"\n  control+space\n' >"$CONF"
exec xbindkeys -n -f "$CONF"
