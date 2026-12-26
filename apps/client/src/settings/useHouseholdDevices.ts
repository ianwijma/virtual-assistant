import type { Bridge, HouseholdDeviceName } from "@heem/bridge";
import { useEffect, useState } from "react";

/**
 * The household's devices, for a signed-in person; none without one. Asked
 * again at each entry to the settings and after each new connection. What was
 * known stays while the server cannot be reached.
 */
export function useHouseholdDevices(
  bridge: Bridge,
  personId: string | undefined,
  active: boolean,
): HouseholdDeviceName[] {
  const [devices, setDevices] = useState<HouseholdDeviceName[]>([]);
  useEffect(() => {
    if (!personId || !active) return;
    let current = true;
    const ask = () => {
      bridge.request("devices.household_read", {}).then(
        (answer) => {
          if (!current || answer.type !== "devices.household") return;
          const body = answer.body as {
            household_devices: HouseholdDeviceName[];
          };
          setDevices(body.household_devices);
        },
        () => {},
      );
    };
    ask();
    const stop = bridge.on("session.welcome", ask);
    return () => {
      current = false;
      stop();
    };
  }, [bridge, personId, active]);
  return personId ? devices : [];
}
