#!/usr/bin/env bash
# Types a key INSIDE the headless gnome-shell, through a Clutter virtual keyboard
# created by org.gnome.Shell.Eval. Only works because gnome-shell runs with
# --unsafe-mode in this private session (nothing here reaches the host).
# Usage: inject-key.sh [KEYVAL [MODIFIER_KEYVAL]]
#   default: Space (0x20) with Control_L (0xffe3) = Ctrl+Space
#   Return: inject-key.sh 0xff0d none
key=${1:-0x20}
mod=${2:-0xffe3}
[ "$mod" = none ] && mod=0
js="
const Clutter = imports.gi.Clutter, GLib = imports.gi.GLib;
const KS = Clutter.KeyState;
const t = () => GLib.get_monotonic_time();
if (!global.heemKeyboard) {
  const seat = global.stage.context.get_backend().get_default_seat();
  global.heemKeyboard = seat.create_virtual_device(Clutter.InputDeviceType.KEYBOARD_DEVICE);
}
const dev = global.heemKeyboard;
if ($mod) dev.notify_keyval(t(), $mod, KS.PRESSED);
dev.notify_keyval(t(), $key, KS.PRESSED);
dev.notify_keyval(t(), $key, KS.RELEASED);
if ($mod) dev.notify_keyval(t(), $mod, KS.RELEASED);
'injected'
"
exec gdbus call --session --dest org.gnome.Shell --object-path /org/gnome/Shell \
  --method org.gnome.Shell.Eval "$js"
