#!/usr/bin/env python3
"""Two stand-in windows for the proof, in one program each.

windows.py typing  a window that writes down what is typed and each time it
                   loses the keyboard, in ~/typed and ~/lost-focus
windows.py cards   a window as the app makes it for its cards. It does what it
                   reads from standard input: keep (gives the extension its
                   rule), show HEIGHT, hide. Clicks go to ~/clicked
"""

import sys

import gi

gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
from gi.repository import Gdk, Gio, GLib, Gtk  # noqa: E402

WIDTH = 372


def write_down(name, text):
    with open(f"{GLib.get_home_dir()}/{name}", "a", encoding="utf-8") as file:
        file.write(text)


def typing():
    GLib.set_prgname("typing")
    window = Gtk.Window(title="Typing")
    window.set_default_size(600, 400)
    window.connect("key-press-event", lambda _w, key: write_down("typed", chr(key.keyval)))
    window.connect("focus-out-event", lambda *_: write_down("lost-focus", "x"))
    window.show_all()


def keep():
    """Gives the rule of the cards, as the app does. A rule holds only for windows
    of the process that gives it."""
    rule = {
        "distance_to_top_right": GLib.Variant("u", 0),
        "above": GLib.Variant("b", True),
        "on_every_workspace": GLib.Variant("b", True),
        "takes_keyboard": GLib.Variant("b", False),
        "in_window_lists": GLib.Variant("b", False),
        "hides_when_sharing_starts": GLib.Variant("b", True),
    }
    Gio.bus_get_sync(Gio.BusType.SESSION).call_sync(
        "app.heem.Shell", "/app/heem/Shell", "app.heem.Shell", "KeepWindow",
        GLib.Variant("(sa{sv})", ("Heem notifications", rule)),
        None, Gio.DBusCallFlags.NONE, 2000,
    )  # fmt: skip


def cards():
    GLib.set_prgname("app.heem.client")
    window = Gtk.Window(title="Heem notifications")
    window.set_decorated(False)
    window.set_accept_focus(False)
    window.set_focus_on_map(False)
    window.set_type_hint(Gdk.WindowTypeHint.NOTIFICATION)
    window.set_resizable(False)
    button = Gtk.EventBox()
    button.add(Gtk.Label(label="A card"))
    button.connect("button-press-event", lambda *_: write_down("clicked", "x"))
    window.add(button)

    def on_line(source, _condition):
        line = source.readline().split()
        if not line:
            return True
        if line[0] == "keep":
            keep()
        elif line[0] == "show":
            button.set_size_request(WIDTH, int(line[1]))
            window.resize(WIDTH, int(line[1]))
            window.show_all()
        else:
            window.hide()
        return True

    GLib.io_add_watch(sys.stdin, GLib.IO_IN, on_line)


{"typing": typing, "cards": cards}[sys.argv[1]]()
Gtk.main()
