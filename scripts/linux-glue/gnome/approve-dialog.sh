#!/usr/bin/env bash
# Test session only: approves GNOME's "Add Keyboard Shortcuts" dialog (shown by
# xdg-desktop-portal-gnome on the first BindShortcuts of an app) by clicking its
# "Add" button with a Clutter virtual pointer, through gnome-shell's Eval (unsafe
# mode). GNOME has no switch to skip this dialog; the owner clicks it too.
# Runs for the life of the session; every second it looks for the dialog.
# Steps seen on GNOME 50: the shell starts in the overview (hide it), focusing the
# dialog makes the shell ask "Allow inhibiting shortcuts" (Return = Allow), then
# the click on Add binds the shortcut.
here=$(cd "$(dirname "$0")" && pwd)
eval_js() {
  gdbus call --session --dest org.gnome.Shell --object-path /org/gnome/Shell \
    --method org.gnome.Shell.Eval "$1" 2>/dev/null
}
state_js="
const w = global.get_window_actors().map(a => a.meta_window)
  .find(x => x.get_title() === 'Add Keyboard Shortcuts');
if (!w) 'none';
else if (Main.overview.visible) { Main.overview.hide(); 'overview'; }
else if (Main.modalCount > 0) 'modal';
else { w.activate(global.get_current_time()); const r = w.get_frame_rect();
  'ready ' + (r.x + r.width - 32) + ' ' + (r.y + 22); }
"
focused_before=no
while sleep 1; do
  out=$(eval_js "$state_js")
  case "$out" in
    *none*) focused_before=no ;;
    *modal*) "$here/inject-key.sh" 0xff0d none >/dev/null ;;
    *ready*)
      # The first pass only focuses the dialog. The shell's "Allow inhibiting
      # shortcuts" question may pop up a moment later, and a click made too
      # early lands on it instead of on Add. Click once a pass has gone by.
      if [ "$focused_before" != yes ]; then focused_before=yes; continue; fi
      read -r _ x y <<<"$(echo "$out" | grep -o 'ready [0-9]* [0-9]*')"
      sleep 0.5
      eval_js "
        const C = imports.gi.Clutter, G = imports.gi.GLib;
        if (!global.heemPointer) global.heemPointer = global.stage.context.get_backend()
          .get_default_seat().create_virtual_device(C.InputDeviceType.POINTER_DEVICE);
        global.heemPointer.notify_absolute_motion(G.get_monotonic_time(), $x, $y); 1" >/dev/null
      sleep 0.5
      eval_js "global.heemPointer.notify_button(imports.gi.GLib.get_monotonic_time(), 1,
        imports.gi.Clutter.ButtonState.PRESSED); 1" >/dev/null
      sleep 0.2
      eval_js "global.heemPointer.notify_button(imports.gi.GLib.get_monotonic_time(), 1,
        imports.gi.Clutter.ButtonState.RELEASED); 1" >/dev/null
      echo "clicked Add at $x,$y"
      ;;
  esac
done
