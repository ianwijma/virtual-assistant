// The Heem GNOME Shell extension, build for GNOME before 45 (legacy imports).
// The build for GNOME 45 and later is in ../esm. Keep the two in step.
//
// While it is enabled, the extension:
// - exports the interface `app.heem.Shell` on the session bus,
// - keeps windows of the Heem client in their place (`windows.js`), and
// - releases `org.freedesktop.Notifications`, so the Heem client can own it.
// When it is disabled, GNOME Shell gets the name back.
//
// Who owns `org.freedesktop.Notifications` depends on the GNOME version:
// - A helper process, `org.gnome.Shell.Notifications`, on GNOME 42 (proven in
//   a real GNOME Shell 42) and later: the extension ends that process, and
//   starts it again on disable.
// - GNOME Shell itself, on a shell without the helper: the extension releases
//   the name.
// The build for GNOME 45 and later is the same in this respect.

const { Gio, GLib } = imports.gi;
const Me = imports.misc.extensionUtils.getCurrentExtension();
const { WindowKeeper } = Me.imports.windows;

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
    <method name="KeepWindow">
      <arg type="s" direction="in" name="title"/>
      <arg type="a{sv}" direction="in" name="rule"/>
    </method>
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
    // A quick disable then enable: the helper restart of that disable is off.
    this._cancelHelperRestart();
    this._windows = new WindowKeeper();
    this._exported = Gio.DBusExportedObject.wrapJSObject(INTERFACE_XML, {
      // The version of this interface. It grows when a method is added.
      Version: 2,
      // The `Async` form is the one that says who calls.
      KeepWindowAsync: ([title, rule], invocation) => {
        try {
          const processId = callBus(
            "GetConnectionUnixProcessID",
            "(s)",
            [invocation.get_sender()],
            "(u)",
          );
          const values = Object.entries(rule).map(([name, value]) => [
            name,
            value.deepUnpack(),
          ]);
          this._windows.keep(processId, title, Object.fromEntries(values));
          invocation.return_value(null);
        } catch (error) {
          invocation.return_dbus_error(
            "org.freedesktop.DBus.Error.InvalidArgs",
            String(error.message),
          );
        }
      },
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
    this._stopWatching();
    try {
      this._takeNotificationsBack();
    } finally {
      // Our own interface goes away even when the hand-back throws.
      Gio.bus_unown_name(this._nameOwnerId);
      this._nameOwnerId = null;
      this._exported.unexport();
      this._exported = null;
      this._windows.destroy();
      this._windows = null;
    }
  }

  // Makes room for the app. Remembers in `_handBack` what to do on disable.
  _releaseNotifications() {
    this._handBack = null;
    const owner = ownerOf(NOTIFICATIONS_NAME);
    if (owner === null) {
      // Nobody owns it yet: the owner may still be starting (the helper is
      // started by GNOME Shell). Release it when it appears.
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
      this._handBack = "shell";
    } else if (owner === ownerOf(NOTIFICATIONS_HELPER_NAME)) {
      // The helper process owns the name (GNOME 42 and later).
      const processId = callBus(
        "GetConnectionUnixProcessID",
        "(s)",
        [owner],
        "(u)",
      );
      GLib.spawn_command_line_async(`kill ${processId}`);
      this._handBack = "helper";
    }
    // Any other owner is another notification service: leave it alone.
  }

  _stopWatching() {
    if (this._watchId) Gio.bus_unwatch_name(this._watchId);
    this._watchId = 0;
  }

  _cancelHelperRestart() {
    if (this._restartWatchId) Gio.bus_unwatch_name(this._restartWatchId);
    this._restartWatchId = 0;
  }

  // Both ways ask for the name with "replace", so they also work when the app
  // holds it with AllowReplacement.
  _takeNotificationsBack() {
    if (this._handBack === "helper") {
      // The kill may still be under way: starting the helper now would find
      // it running and leave it down once it exits. Start it when its name is
      // gone (this fires at once when it is gone already). The helper
      // requests the name with "replace" when it starts.
      this._restartWatchId = Gio.bus_watch_name_on_connection(
        Gio.DBus.session,
        NOTIFICATIONS_HELPER_NAME,
        Gio.BusNameWatcherFlags.NONE,
        null,
        () => {
          this._cancelHelperRestart();
          callBus(
            "StartServiceByName",
            "(su)",
            [NOTIFICATIONS_HELPER_NAME, 0],
            "(u)",
          );
        },
      );
    } else if (this._handBack === "shell") {
      callBus(
        "RequestName",
        "(su)",
        [NOTIFICATIONS_NAME, REPLACE_EXISTING],
        "(u)",
      );
    }
    this._handBack = null;
  }
}

// GNOME Shell calls init() when it loads the extension.
// biome-ignore lint/correctness/noUnusedVariables: called by GNOME Shell
function init() {
  return new HeemExtension();
}
