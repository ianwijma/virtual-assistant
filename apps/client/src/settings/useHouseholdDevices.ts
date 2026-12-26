import type { Bridge, HouseholdDeviceName } from "@heem/bridge";
import { useEffect, useState } from "react";

export type KnownHouseholdDevices = {
  devices: HouseholdDeviceName[];
  /** They were never read, as home cannot be reached. */
  notLoaded: boolean;
};

/**
 * The household's devices, for a signed-in person; none without one. Asked
 * again when `active` begins and after each new connection. What was known
 * stays while the server cannot be reached.
 */
export function useHouseholdDevices(
  bridge: Bridge,
  personId: string | undefined,
  connected: boolean,
  active: boolean,
): KnownHouseholdDevices {
  const [devices, setDevices] = useState<HouseholdDeviceName[]>();
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    if (!personId || !connected || !active) return;
    let current = true;
    bridge.request("devices.household_read", {}).then(
      (answer) => {
        if (!current) return;
        if (answer.type !== "devices.household") {
          setFailed(true);
          return;
        }
        const body = answer.body as {
          household_devices: HouseholdDeviceName[];
        };
        setDevices(body.household_devices);
        setFailed(false);
      },
      () => {
        if (current) setFailed(true);
      },
    );
    return () => {
      current = false;
    };
  }, [bridge, personId, connected, active]);
  if (!personId) return { devices: [], notLoaded: false };
  return {
    devices: devices ?? [],
    notLoaded: devices === undefined && (failed || !connected),
  };
}
