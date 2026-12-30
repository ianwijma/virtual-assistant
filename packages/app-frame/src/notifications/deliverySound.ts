import type { Bridge, NotificationDelivered } from "@heem/bridge";
import { readOwnDeviceSettings } from "../screens/ownDeviceSettings";
import { readDeviceSetting } from "../screens/usePinnedAreas";

/**
 * Whether a delivery that is shown for the first time has a sound here, by the
 * rule of the desktop (`sounds/player.rs`): only one that arrives with a sound,
 * while "Other sounds" of this device is on, as it is when nobody set it. Silent
 * when that cannot be read, such as while the browser is cleared.
 */
export async function hasDeliverySound(
  bridge: Bridge,
  arrival: NotificationDelivered["arrival"],
): Promise<boolean> {
  if (arrival !== "sound") return false;
  try {
    const own = await readOwnDeviceSettings(bridge);
    return readDeviceSetting(own, "other_sounds").value !== false;
  } catch {
    return false;
  }
}
