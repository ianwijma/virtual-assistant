import type { Bridge, ExistingDevice } from "@heem/bridge";

/** What the person chose in the list under the name field. */
export type DeviceChoice =
  | { kind: "new" }
  | {
      kind: "existing";
      device: ExistingDevice;
      /** The person said that it may be taken also while it is online. */
      isOnlineConfirmed?: boolean;
      /** Nobody chose it: this browser was that device when the list was read. */
      isFilledIn?: boolean;
    };

/**
 * The devices whose place this one may take, asked from the server. A person's
 * own device gets their admin panels too, a household device none. With the key
 * of a browser the devices that it was are marked. Any other answer or a failed
 * request gives no list (`null`): a new device can still be made.
 */
export async function findExistingDevices(
  bridge: Bridge,
  browser_key?: string,
): Promise<ExistingDevice[] | null> {
  try {
    const answer = await bridge.request(
      "signin.devices_list",
      browser_key ? { browser_key } : {},
    );
    if (answer.type !== "signin.devices") return null;
    return (answer.body as { devices: ExistingDevice[] }).devices;
  } catch {
    return null;
  }
}

/** The devices whose name contains what is typed. */
export function matchDevices(
  devices: ExistingDevice[],
  typed: string,
): ExistingDevice[] {
  const wanted = typed.trim().toLowerCase();
  return devices.filter((one) =>
    one.device_name.toLowerCase().includes(wanted),
  );
}

/** Within this a day and a month say which year it was. */
const NO_YEAR_MS = 330 * 24 * 60 * 60 * 1000;

/** The second line of a device: "Living room · added 12 Dec". */
export function deviceLine(device: ExistingDevice, now = Date.now()): string {
  const isOld = now - device.registered_at > NO_YEAR_MS;
  const day = new Date(device.registered_at).toLocaleDateString("en-GB", {
    day: "numeric",
    month: "short",
    ...(isOld ? { year: "numeric" } : {}),
  });
  return device.room_name
    ? `${device.room_name} · added ${day}`
    : `Added ${day}`;
}
