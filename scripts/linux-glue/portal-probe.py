#!/usr/bin/env python3
"""Stand-in app for the Wayland desktops: registers Ctrl+Space through the
GlobalShortcuts portal (like the real client) and prints a line on Activated.

Prints: PROBE-BOUND (bind accepted), PROBE-KEY-PRESSED-portal (Activated).
"""
import sys
from gi.repository import Gio, GLib

TRIGGER = sys.argv[1] if len(sys.argv) > 1 else "CTRL+space"
bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
sender = bus.get_unique_name()[1:].replace(".", "_")
loop = GLib.MainLoop()
counter = [0]


def call(method, params, token_prefix, on_response):
    counter[0] += 1
    token = f"{token_prefix}{counter[0]}"
    path = f"/org/freedesktop/portal/desktop/request/{sender}/{token}"

    def handler(_c, _s, _p, _i, _n, args):
        bus.signal_unsubscribe(sub)
        on_response(*args.unpack())

    sub = bus.signal_subscribe(
        "org.freedesktop.portal.Desktop", "org.freedesktop.portal.Request",
        "Response", path, None, Gio.DBusSignalFlags.NONE, handler)
    return token, method


def portal(method, params):
    return bus.call_sync(
        "org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.GlobalShortcuts", method, params, None,
        Gio.DBusCallFlags.NONE, -1, None)


def on_activated(_c, _s, _p, _i, _n, args):
    _session, shortcut_id, _ts, _opts = args.unpack()
    print(f"PROBE-KEY-PRESSED-portal id={shortcut_id}", flush=True)


bus.signal_subscribe(
    "org.freedesktop.portal.Desktop", "org.freedesktop.portal.GlobalShortcuts",
    "Activated", "/org/freedesktop/portal/desktop", None,
    Gio.DBusSignalFlags.NONE, on_activated)


def on_bound(code, results):
    print(f"PROBE-BOUND code={code} results={results}", flush=True)


def on_session(code, results):
    if code != 0:
        print(f"PROBE-ERROR create session code={code}", flush=True)
        return
    session = results["session_handle"]
    token, _ = call("BindShortcuts", None, "bind", on_bound)
    shortcuts = [("launcher", {
        "description": GLib.Variant("s", "Open the launcher"),
        "preferred_trigger": GLib.Variant("s", TRIGGER)})]
    portal("BindShortcuts", GLib.Variant(
        "(oa(sa{sv})sa{sv})",
        (session, shortcuts, "", {"handle_token": GLib.Variant("s", token)})))


# A host (non-sandboxed) app has no app id to the portal until it registers one.
bus.call_sync(
    "org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop",
    "org.freedesktop.host.portal.Registry", "Register",
    GLib.Variant("(sa{sv})", ("app.heem.client", {})), None,
    Gio.DBusCallFlags.NONE, -1, None)

token, _ = call("CreateSession", None, "create", on_session)
portal("CreateSession", GLib.Variant("(a{sv})", ({
    "handle_token": GLib.Variant("s", token),
    "session_handle_token": GLib.Variant("s", "probe"),
},)))
loop.run()
