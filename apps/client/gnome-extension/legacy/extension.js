// The Heem GNOME Shell extension, build for GNOME before 45 (legacy imports).
// The build for GNOME 45 and later is in ../esm. Keep the two in step.
//
// While it is enabled, the extension:
// - exports the interface `app.heem.Shell` on the session bus, and
// - releases `org.freedesktop.Notifications`, so the Heem client can own it.
// When it is disabled, GNOME Shell gets the name back.
//
// Before GNOME 45, GNOME Shell itself owns `org.freedesktop.Notifications`,
// so the extension releases the name. (From GNOME 49 a helper process owns it;
// that is handled in the build for GNOME 45 and later.)

const { Gio, GLib } = imports.gi;

const BUS_NAME = "app.heem.Shell";
const OBJECT_PATH = "/app/heem/Shell";
const NOTIFICATIONS_NAME = "org.freedesktop.Notifications";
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

class HeemExtension {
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
    // GNOME Shell owns the name on this same connection. Any other owner is
    // another notification service: leave it alone.
    if (ownerOf(NOTIFICATIONS_NAME) === Gio.DBus.session.get_unique_name()) {
      callBus("ReleaseName", "(s)", [NOTIFICATIONS_NAME], "(u)");
    }
  }

  disable() {
    callBus(
      "RequestName",
      "(su)",
      [NOTIFICATIONS_NAME, REPLACE_EXISTING],
      "(u)",
    );
    Gio.bus_unown_name(this._nameOwnerId);
    this._nameOwnerId = null;
    this._exported.unexport();
    this._exported = null;
  }
}

// GNOME Shell calls init() when it loads the extension.
// biome-ignore lint/correctness/noUnusedVariables: called by GNOME Shell
function init() {
  return new HeemExtension();
}
