import type { Bridge, DeviceSettings } from "@heem/bridge";
import { useEffect, useState } from "react";

/**
 * Whether the advanced lines the server sent may still show. False once this
 * person's copy says that the advanced mode is off. A household device has no
 * person's settings in its copy: there the server alone decides.
 */
export function useAdvancedHistory(
  bridge: Bridge,
  personId: string | undefined,
): boolean {
  const [isOff, setIsOff] = useState(false);
  useEffect(() => {
    let stopped = false;
    const read = () => {
      bridge
        .request("device_copy.settings_read", {})
        .then((reply) => {
          if (stopped) return;
          const { settings = [] } = reply.body as Partial<DeviceSettings>;
          const own = settings.find(
            ({ owner, setting_key }) =>
              setting_key === "chat_history_advanced_mode" &&
              owner.type === "person" &&
              owner.person === personId,
          );
          setIsOff(own !== undefined && own.value !== true);
        })
        .catch((error) => console.warn("chat: could not read", error));
    };
    read();
    const stop = bridge.on("device_copy.settings_changed", read);
    return () => {
      stopped = true;
      stop();
    };
  }, [bridge, personId]);
  return !isOff;
}
