import type { Bridge } from "@heem/bridge";
import type { ChatTextSize } from "@heem/ui";
import { useEffect, useState } from "react";
import { usePlatform } from "../platform/PlatformProvider";
import { readOwnDeviceSettings } from "../screens/ownDeviceSettings";
import { readDeviceSetting } from "../screens/usePinnedAreas";

function percentOf(value: unknown): number | undefined {
  return typeof value === "number" && Number.isFinite(value)
    ? Math.min(100, Math.max(0, Math.round(value)))
    : undefined;
}

function sizeOf(value: unknown): ChatTextSize {
  return value === "small" || value === "large" ? value : "medium";
}

/**
 * The comfort settings of the tablet that take effect on it: the brightness
 * and volume, given to the device when the tablet starts and each time
 * a setting changes, and the chat text size, returned for the Chat area. The
 * night screen has its own hook.
 */
export function useComfortSettings(bridge: Bridge): {
  chatTextSize: ChatTextSize;
} {
  const { tabletComfort } = usePlatform();
  const [chatTextSize, setChatTextSize] = useState<ChatTextSize>("medium");
  useEffect(() => {
    let stopped = false;
    const read = () => {
      readOwnDeviceSettings(bridge)
        .then((reply) => {
          if (stopped) return;
          const brightness = percentOf(
            readDeviceSetting(reply, "brightness").value,
          );
          const volume = percentOf(readDeviceSetting(reply, "volume").value);
          if (brightness !== undefined)
            tabletComfort?.setBrightnessPercent(brightness);
          if (volume !== undefined) tabletComfort?.setVolumePercent(volume);
          setChatTextSize(
            sizeOf(readDeviceSetting(reply, "chat_text_size").value),
          );
        })
        .catch((error) => console.warn("comfort: could not read", error));
    };
    read();
    const stop = bridge.on("device_copy.settings_changed", read);
    return () => {
      stopped = true;
      stop();
    };
  }, [bridge, tabletComfort]);
  return { chatTextSize };
}
