// The Heem GNOME Shell extension, build for GNOME 45 and later (ES modules).
// The build before GNOME 45 is in ../legacy. Keep the two in step.
//
// While it is enabled, the extension:
// - exports the interface `app.heem.Shell` on the session bus, and
// - releases `org.freedesktop.Notifications`, so the Heem client can own it.
// When it is disabled, GNOME Shell gets the name back.
//
// Who owns `org.freedesktop.Notifications` depends on the GNOME version:
// - GNOME Shell itself, up to GNOME 48: the extension releases the name.
// - A helper process, `org.gnome.Shell.Notifications`, from GNOME 49: the
//   extension ends that process, and starts it again on disable.

import Gio from "gi://Gio";
import GLib from "gi://GLib";
import { Extension } from "resource:///org/gnome/shell/extensions/extension.js";

const BUS_NAME = "app.heem.Shell";
const OBJECT_PATH = "/app/heem/Shell";
const NOTIFICATIONS_NAME = "org.freedesktop.Notifications";
const NOTIFICATIONS_HELPER_NAME = "org.gnome.Shell.Notifications";
// D-Bus RequestName flag: take the name from an owner that allows it, else wait in the queue.
const REPLACE_EXISTING = 2;

const INTERFACE_XML = `
<node>
  <interface name="app.heem.Shell">
    <property name="Version" type="u" access="read"/>
  </interface>
</node>`;

// Calls a method of the bus itself. `argumentType` and `replyType` are D-Bus signatures.
function callBus(method, argumentType, argumentValues, replyType) {
  return Gio.DBus.session
    .call_sync(
      "org.freedesktop.DBus",
      "/org/freedesktop/DBus",
      "org.freedesktop.DBus",
      method,
      new GLib.Variant(argumentType, argumentValues),
      new GLib.VariantType(replyType),
      Gio.DBusCallFlags.NONE,
      -1,
      null,
    )
    .deepUnpack()[0];
}

// The unique bus name that owns `name`, or null when nobody does.
function ownerOf(name) {
  try {
    return callBus("GetNameOwner", "(s)", [name], "(s)");
  } catch (_error) {
    return null;
  }
}

export default class HeemExtension extends Extension {
  enable() {
    this._exported = Gio.DBusExportedObject.wrapJSObject(INTERFACE_XML, {
      // The version of this interface. It grows when a method is added.
      Version: 1,
    });
    this._exported.export(Gio.DBus.session, OBJECT_PATH);
    this._nameOwnerId = Gio.bus_own_name_on_connection(
      Gio.DBus.session,
      BUS_NAME,
      Gio.BusNameOwnerFlags.NONE,
      null,
      null,
    );
    this._releaseNotifications();
  }

  disable() {
    this._takeNotificationsBack();
    Gio.bus_unown_name(this._nameOwnerId);
    this._nameOwnerId = null;
    this._exported.unexport();
    this._exported = null;
  }

  _releaseNotifications() {
    this._helperEnded = false;
    const owner = ownerOf(NOTIFICATIONS_NAME);
    if (owner === null) {
      // Nobody owns it yet: the owner may still be starting. Release it when it appears.
      this._watchId = Gio.bus_watch_name_on_connection(
        Gio.DBus.session,
        NOTIFICATIONS_NAME,
        Gio.BusNameWatcherFlags.NONE,
        () => {
          this._stopWatching();
          this._releaseNotifications();
        },
        null,
      );
      return;
    }
    if (owner === Gio.DBus.session.get_unique_name()) {
      // GNOME Shell owns the name on this same connection.
      callBus("ReleaseName", "(s)", [NOTIFICATIONS_NAME], "(u)");
    } else if (owner === ownerOf(NOTIFICATIONS_HELPER_NAME)) {
      const processId = callBus(
        "GetConnectionUnixProcessID",
        "(s)",
        [owner],
        "(u)",
      );
      GLib.spawn_command_line_async(`kill ${processId}`);
      this._helperEnded = true;
    }
    // Any other owner is another notification service: leave it alone.
  }

  _stopWatching() {
    if (this._watchId) Gio.bus_unwatch_name(this._watchId);
    this._watchId = 0;
  }

  _takeNotificationsBack() {
    this._stopWatching();
    if (this._helperEnded) {
      callBus(
        "StartServiceByName",
        "(su)",
        [NOTIFICATIONS_HELPER_NAME, 0],
        "(u)",
      );
    } else {
      callBus(
        "RequestName",
        "(su)",
        [NOTIFICATIONS_NAME, REPLACE_EXISTING],
        "(u)",
      );
    }
  }
}
