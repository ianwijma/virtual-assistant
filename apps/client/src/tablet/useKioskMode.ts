import type { Bridge, DeviceSettings } from "@heem/bridge";
import { useEffect, useState } from "react";
import { readDeviceSetting } from "../screens/usePinnedAreas";
import { enterKiosk, leaveKioskIfSwitchedOff } from "./kiosk";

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
  const [switchedOn, setSwitchedOn] = useState(true);
  useEffect(() => {
    if (!held) return;
    let stopped = false;
    let was: boolean | undefined;
    // Only the newest read counts.
    let newest = 0;
    const follow = (on: boolean) => {
      if (on && was !== true) enterKiosk();
      if (!on) {
        leaveKioskIfSwitchedOff().catch((error) =>
          console.warn("kiosk mode: could not leave", error),
        );
      }
      was = on;
      setSwitchedOn(on);
    };
    const read = () => {
      newest += 1;
      const mine = newest;
      bridge.request("device_copy.settings_read", {}).then(
        (answer) => {
          if (stopped || mine !== newest) return;
          const { value } = readDeviceSetting(
            answer.body as DeviceSettings,
            "kiosk_mode",
          );
          follow(value !== false);
        },
        (error) => {
          console.warn("kiosk mode: could not read the switch", error);
          // Held when in doubt, at the start only.
          if (!stopped && mine === newest && was === undefined) follow(true);
        },
      );
    };
    read();
    const stop = bridge.on("device_copy.settings_changed", read);
    return () => {
      stopped = true;
      stop();
    };
  }, [bridge, held]);
  return switchedOn;
}
