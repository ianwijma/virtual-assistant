"""Prints the lines of the app's tray menu, as a panel would read them."""
import gi

gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib

ROOT = "/org/ayatana/NotificationItem"
bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)


def call(owner, path, interface, method, arguments=None):
    return bus.call_sync(
        owner, path, interface, method, arguments, None, Gio.DBusCallFlags.NONE, 2000, None
    ).unpack()


def children(owner, path):
    try:
        xml = call(owner, path, "org.freedesktop.DBus.Introspectable", "Introspect")[0]
    except GLib.Error:
        return []
    return [node.path for node in Gio.DBusNodeInfo.new_for_xml(xml).nodes]


def lines(item):
    _, properties, inner = item
    if properties.get("label"):
        yield properties["label"].replace("_", "")
    for one in inner:
        yield from lines(one)


names = call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "ListNames")[0]
for owner in names:
    if not owner.startswith(":"):
        continue
    for item in children(owner, ROOT):
        layout = call(
            owner,
            f"{ROOT}/{item}/Menu",
            "com.canonical.dbusmenu",
            "GetLayout",
            GLib.Variant("(iias)", (0, -1, [])),
        )[1]
        print("\n".join(lines(layout)))
