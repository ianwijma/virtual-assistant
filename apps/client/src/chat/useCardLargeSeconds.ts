import type { Bridge, DeviceIdentity, DeviceSettings } from "@heem/bridge";
import { DEFAULT_LARGE_SECONDS } from "@heem/screens";
import { useEffect, useState } from "react";

/**
 * How long a card that was asked for stays large here: this device's own time,
 * else the household's.
 */
export function useCardLargeSeconds(bridge: Bridge): number {
  const [seconds, setSeconds] = useState(DEFAULT_LARGE_SECONDS);
  useEffect(() => {
    let stopped = false;
    const read = async () => {
      const [identity, reply] = await Promise.all([
        bridge.request("device_copy.identity_read", {}),
        bridge.request("device_copy.settings_read", {}),
      ]);
      if (stopped) return;
      const { device_id } = identity.body as DeviceIdentity;
      const { settings = [] } = reply.body as Partial<DeviceSettings>;
      const stored = settings.filter(
        ({ setting_key, value }) =>
          setting_key === "card_large_seconds" && typeof value === "number",
      );
      const chosen =
        stored.find(
          ({ owner }) => owner.type === "device" && owner.device === device_id,
        ) ?? stored.find(({ owner }) => owner.type === "household");
      setSeconds((chosen?.value as number) ?? DEFAULT_LARGE_SECONDS);
    };
    const readAgain = () => {
      read().catch((error) => console.warn("cards: could not read", error));
    };
    readAgain();
    const stop = bridge.on("device_copy.settings_changed", readAgain);
    return () => {
      stopped = true;
      stop();
    };
  }, [bridge]);
  return seconds;
}
