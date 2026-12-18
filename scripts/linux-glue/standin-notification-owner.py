#!/usr/bin/env python3
"""Stand-in for the Heem client in the GNOME extension proofs.

Owns org.freedesktop.Notifications on the session bus the way the client does
(AllowReplacement, no queue), and exits when another process takes the name.
Needs python3-dbus and python3-gi.
"""
import sys

import dbus
import dbus.mainloop.glib
from gi.repository import GLib

dbus.mainloop.glib.DBusGMainLoop(set_as_default=True)
bus = dbus.SessionBus()
ALLOW_REPLACEMENT = 1
DO_NOT_QUEUE = 4
reply = bus.request_name("org.freedesktop.Notifications", ALLOW_REPLACEMENT | DO_NOT_QUEUE)
print("stand-in owner request_name reply:", reply, flush=True)
if reply != dbus.bus.REQUEST_NAME_REPLY_PRIMARY_OWNER:
    sys.exit(1)


def on_name_lost(_name):
    print("stand-in owner lost the name", flush=True)
    sys.exit(0)


bus.add_signal_receiver(
    on_name_lost,
    "NameLost",
    "org.freedesktop.DBus",
    "org.freedesktop.DBus",
    "/org/freedesktop/DBus",
    arg0="org.freedesktop.Notifications",
)
GLib.MainLoop().run()
