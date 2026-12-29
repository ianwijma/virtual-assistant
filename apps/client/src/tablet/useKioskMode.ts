import type { Bridge } from "@heem/bridge";
import { useEffect, useState } from "react";
import { usePlatform } from "../platform/PlatformProvider";
import { readOwnDeviceSettings } from "../screens/ownDeviceSettings";
import { readDeviceSetting } from "../screens/usePinnedAreas";

/** How long after a failed read the switch is read again. */
export const READ_AGAIN_MS = 5_000;

/**
 * Kiosk mode by the switch on the device's page in the admin panel: the device
 * setting `kiosk_mode`, on when it is not set. It is read at the start and
 * after each setting change, so a device that was offline follows when it is
 * back. The device is held at the start and when the switch goes on again, not
 * at every other change: an admin may have left with a code.
 *
 * Gives whether the switch is on. Without `held` (a computer) nothing is done.
 */
export function useKioskMode(bridge: Bridge, held: boolean): boolean {
  const { kiosk } = usePlatform();
  const [switchedOn, setSwitchedOn] = useState(true);
  useEffect(() => {
    if (!held || !kiosk) return;
    let stopped = false;
    let was: boolean | undefined;
    // Only the newest read counts.
    let newest = 0;
    const follow = (on: boolean) => {
      if (on && was !== true) kiosk.hold();
      if (!on) {
        kiosk
          .leaveIfSwitchedOff()
          .catch((error) => console.warn("kiosk mode: could not leave", error));
      }
      was = on;
      setSwitchedOn(on);
    };
    let again: ReturnType<typeof setTimeout> | undefined;
    const read = () => {
      clearTimeout(again);
      newest += 1;
      const mine = newest;
      readOwnDeviceSettings(bridge).then(
        (own) => {
          if (stopped || mine !== newest) return;
          const { value } = readDeviceSetting(own, "kiosk_mode");
          follow(value !== false);
        },
        (error) => {
          console.warn("kiosk mode: could not read the switch", error);
          if (stopped || mine !== newest) return;
          // Held when in doubt, at the start only. It is read again soon, so
          // that a device whose switch is off does not stay held.
          if (was === undefined) follow(true);
          again = setTimeout(read, READ_AGAIN_MS);
        },
      );
    };
    read();
    const stop = bridge.on("device_copy.settings_changed", read);
    return () => {
      stopped = true;
      clearTimeout(again);
      stop();
    };
  }, [bridge, held, kiosk]);
  return switchedOn;
}
