# Sourced by the proofs, inside the container of ../gnome-cards-proof.sh: GNOME on
# Wayland with two screens that nobody sees and the Heem extension.
# shellcheck shell=bash
UUID=shell@app.heem.client
if [ "${1:-}" != --inner ]; then
  export XDG_RUNTIME_DIR=/tmp/runtime XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=GNOME
  export GSETTINGS_BACKEND=keyfile LIBGL_ALWAYS_SOFTWARE=1 GDK_BACKEND=wayland NO_AT_BRIDGE=1
  mkdir -p "$XDG_RUNTIME_DIR" ~/.local/share/gnome-shell/extensions
  chmod 700 "$XDG_RUNTIME_DIR"
  cp -r /extension ~/.local/share/gnome-shell/extensions/$UUID
  exec dbus-run-session -- bash "$0" --inner
fi

failed=0
check() { if eval "$2"; then echo "ok   $1"; else echo "FAIL $1"; failed=1; fi; }
until_true() { for _ in $(seq "$1"); do eval "$2" && return 0; sleep 0.2; done; return 1; }

# GNOME Shell wants a system bus. A private, empty one is enough.
dbus-daemon --session --address="unix:path=$XDG_RUNTIME_DIR/system-bus" --nofork >/dev/null 2>&1 &
export DBUS_SYSTEM_BUS_ADDRESS="unix:path=$XDG_RUNTIME_DIR/system-bus"
until_true 25 "[ -S $XDG_RUNTIME_DIR/system-bus ]"
gsettings set org.gnome.shell disable-user-extensions false
gsettings set org.gnome.shell enabled-extensions "['$UUID']"
gsettings set org.gnome.shell welcome-dialog-last-shown-version 999 2>/dev/null
# The pointer of the test starts in the corner that opens the overview.
gsettings set org.gnome.desktop.interface enable-hot-corners false
pipewire >/tmp/pipewire.log 2>&1 &
sleep 0.5
wireplumber >/tmp/wireplumber.log 2>&1 &
gnome-shell --headless --wayland --no-x11 --unsafe-mode \
  --virtual-monitor 1280x800 --virtual-monitor 1000x700 >/tmp/shell.log 2>&1 &

# shell_js CODE: what the code gives, as GNOME Shell sees it.
shell_js() {
  gdbus call --session --dest org.gnome.Shell --object-path /org/gnome/Shell \
    --method org.gnome.Shell.Eval "$1" 2>/dev/null | sed "s/^(true, '//; s/')\$//"
}
heem() {
  gdbus call --session --dest app.heem.Shell --object-path /app/heem/Shell --method "$@"
}
running_version() {
  heem org.freedesktop.DBus.Properties.Get app.heem.Shell Version 2>/dev/null |
    sed 's/.*uint32 \([0-9]*\).*/\1/'
}
until_true 100 "[ -n \"\$(running_version)\" ]"
gnome-shell --version
# GNOME starts with its overview open.
until_true 40 "[ \"\$(shell_js 'Main.overview.hide(); !Main.layoutManager._startingUp && !Main.overview.visible')\" = true ]"
export WAYLAND_DISPLAY=wayland-0
bar=$(shell_js "Main.layoutManager.panelBox.height" | tr -d '"')

picture() {
  gdbus call --session --dest org.gnome.Shell.Screenshot --object-path /org/gnome/Shell/Screenshot \
    --method org.gnome.Shell.Screenshot.Screenshot false false "/out/$1.png" >/dev/null
}
# Left, top, width, height, above, on every workspace: of the window of the cards.
card_place() {
  shell_js "global.get_window_actors().map(a => a.meta_window).filter(w => w.get_title() === 'Heem notifications').map(w => { const f = w.get_frame_rect(); return [f.x, f.y, f.width, f.height, w.is_above(), w.is_on_all_workspaces()].join(' '); }).join()" | tr -d '"'
}
focused() { shell_js "global.display.focus_window?.get_title() ?? 'none'" | tr -d '"'; }
top_window() { shell_js "global.get_window_actors().at(-1).meta_window.get_title()" | tr -d '"'; }
# with_window TITLE CODE: runs code on that window, named w.
with_window() {
  shell_js "global.get_window_actors().map(a => a.meta_window).filter(w => w.get_title() === '$1').forEach(w => { $2; }); 1" >/dev/null
}

# A pointer and a keyboard inside this GNOME Shell. Nothing outside has them.
seat="(global.stage.context?.get_backend?.() ?? imports.gi.Clutter.get_default_backend()).get_default_seat()"
shell_js "globalThis.heemPointer = $seat.create_virtual_device(imports.gi.Clutter.InputDeviceType.POINTER_DEVICE);
  globalThis.heemKeys = $seat.create_virtual_device(imports.gi.Clutter.InputDeviceType.KEYBOARD_DEVICE);
  globalThis.heemNow = () => imports.gi.GLib.get_monotonic_time(); 1" >/dev/null
point_at() { shell_js "heemPointer.notify_absolute_motion(heemNow(), $1, $2); 1" >/dev/null; sleep 0.3; }
click() {
  shell_js "heemPointer.notify_button(heemNow(), 1, 1); heemPointer.notify_button(heemNow(), 1, 0); 1" >/dev/null
}
typed() { wc -c <~/typed; }
# type_keys N: a letter each 10 milliseconds, N times.
type_keys() {
  shell_js "globalThis.heemLeft = $1; imports.gi.GLib.timeout_add(0, 10, () => {
    for (const state of [1, 0]) heemKeys.notify_keyval(heemNow(), 0x61, state);
    return --globalThis.heemLeft > 0; }); 1" >/dev/null
}
start_typing() {
  : >~/typed; : >~/lost-focus; : >~/clicked
  python3 /proof/windows.py typing >/tmp/typing.log 2>&1 &
  until_true 50 "[ \"\$(focused)\" = Typing ]"
}

finish_proof() {
  cp /tmp/*.log /out/ 2>/dev/null
  [ $failed = 0 ] && echo "ALL OK"
  exit $failed
}
