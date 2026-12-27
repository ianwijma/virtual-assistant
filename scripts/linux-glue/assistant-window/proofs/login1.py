"""Stands in for the login manager, on a system bus of the proof's own: the
computer is not locked. Without it the app counts as locked and never listens."""
import gi

gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib

SESSION = "org.freedesktop.login1.Session"
PATH = "/org/freedesktop/login1/session/auto"
XML = f"""<node><interface name="{SESSION}">
<property name="LockedHint" type="b" access="read"/>
</interface></node>"""


def read(*_):
    return GLib.Variant("b", False)


bus = Gio.bus_get_sync(Gio.BusType.SYSTEM, None)
interface = Gio.DBusNodeInfo.new_for_xml(XML).interfaces[0]
bus.register_object(PATH, interface, None, read, None)
Gio.bus_own_name_on_connection(
    bus, "org.freedesktop.login1", Gio.BusNameOwnerFlags.NONE, None, None
)
GLib.MainLoop().run()
