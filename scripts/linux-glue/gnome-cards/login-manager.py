#!/usr/bin/env python3
"""A stand-in for the login manager on the private system bus of the proof, with
the one thing the app reads there: whether the session is locked. It is while the
file /tmp/locked exists."""

import os

import dbus
import dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib


class Session(dbus.service.Object):
    @dbus.service.method(dbus.PROPERTIES_IFACE, in_signature="ss", out_signature="v")
    def Get(self, _interface, _name):  # noqa: N802
        return dbus.Boolean(os.path.exists("/tmp/locked"), variant_level=1)


DBusGMainLoop(set_as_default=True)
bus = dbus.bus.BusConnection(os.environ["DBUS_SYSTEM_BUS_ADDRESS"])
name = dbus.service.BusName("org.freedesktop.login1", bus)
session = Session(bus, "/org/freedesktop/login1/session/auto")
GLib.MainLoop().run()
