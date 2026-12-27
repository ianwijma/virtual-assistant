#!/usr/bin/env python3
"""Shares the first screen, as the portal of GNOME does for an application, until
it is ended. Prints the PipeWire node of the stream."""

import dbus
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

NAME = "org.gnome.Mutter.ScreenCast"

DBusGMainLoop(set_as_default=True)
bus = dbus.SessionBus()
service = dbus.Interface(bus.get_object(NAME, "/org/gnome/Mutter/ScreenCast"), NAME)
session = bus.get_object(NAME, service.CreateSession(dbus.Dictionary({}, signature="sv")))
stream = dbus.Interface(session, NAME + ".Session").RecordMonitor(
    "", dbus.Dictionary({}, signature="sv")
)
bus.get_object(NAME, stream).connect_to_signal(
    "PipeWireStreamAdded", lambda node: print(node, flush=True), NAME + ".Stream"
)
dbus.Interface(session, NAME + ".Session").Start()
GLib.MainLoop().run()
