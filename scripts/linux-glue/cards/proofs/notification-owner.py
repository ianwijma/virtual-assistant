"""A stand-in notification service. It logs each notification, closes the first
one by itself (reason 1), and closes the second as the person would (reason 2)."""
import gi

gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib

NAME = "org.freedesktop.Notifications"
PATH = "/org/freedesktop/Notifications"
XML = """<node><interface name="org.freedesktop.Notifications">
<method name="Notify"><arg type="s" direction="in"/><arg type="u" direction="in"/><arg type="s" direction="in"/>
<arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="as" direction="in"/><arg type="a{sv}" direction="in"/>
<arg type="i" direction="in"/><arg type="u" direction="out"/></method>
<method name="CloseNotification"><arg type="u" direction="in"/></method>
<method name="GetCapabilities"><arg type="as" direction="out"/></method>
<signal name="NotificationClosed"><arg type="u"/><arg type="u"/></signal>
<signal name="ActionInvoked"><arg type="u"/><arg type="s"/></signal>
</interface></node>"""
shown = 0


def close(bus, number, reason):
    closed = GLib.Variant("(uu)", (number, reason))
    bus.emit_signal(None, PATH, NAME, "NotificationClosed", closed)
    print("closed", number, "reason", reason, flush=True)
    return False


def call(bus, sender, path, interface, method, arguments, invocation):
    global shown
    if method == "Notify":
        values = arguments.unpack()
        shown += 1
        print("shown", shown, values[3], "|", values[4], "|", values[5], flush=True)
        invocation.return_value(GLib.Variant("(u)", (shown,)))
        GLib.timeout_add(1500, close, bus, shown, 1 if shown == 1 else 2)
    elif method == "GetCapabilities":
        invocation.return_value(GLib.Variant("(as)", (["actions", "body"],)))
    else:
        invocation.return_value(None)


def ready(bus, _name):
    interface = Gio.DBusNodeInfo.new_for_xml(XML).interfaces[0]
    bus.register_object(PATH, interface, call, None, None)


Gio.bus_own_name(Gio.BusType.SESSION, NAME, Gio.BusNameOwnerFlags.NONE, ready, None, None)
GLib.MainLoop().run()
