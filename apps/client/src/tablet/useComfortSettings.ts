import type { Bridge, DeviceSettings } from "@heem/bridge";
import type { ChatTextSize } from "@heem/ui";
import { useEffect, useState } from "react";
import { readDeviceSetting } from "../screens/usePinnedAreas";

declare global {
  interface Window {
    /**
     * Added by the Android shell (MainActivity). Absent in a browser. Sets the
     * window brightness and the media volume, each from 0 to 100.
     */
    HeemComfort?: {
      setBrightnessPercent(percent: number): void;
      setVolumePercent(percent: number): void;
    };
  }
}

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
 * and volume, given to the Android shell when the tablet starts and each time
 * a setting changes, and the chat text size, returned for the Chat area. The
 * night screen has its own hook.
 */
export function useComfortSettings(bridge: Bridge): {
  chatTextSize: ChatTextSize;
} {
  const [chatTextSize, setChatTextSize] = useState<ChatTextSize>("medium");
  useEffect(() => {
    let stopped = false;
    const read = () => {
      bridge
        .request("device_copy.settings_read", {})
        .then((answer) => {
          if (stopped) return;
          const reply = answer.body as DeviceSettings;
          const brightness = percentOf(
            readDeviceSetting(reply, "brightness").value,
          );
          const volume = percentOf(readDeviceSetting(reply, "volume").value);
          if (brightness !== undefined)
            window.HeemComfort?.setBrightnessPercent(brightness);
          if (volume !== undefined)
            window.HeemComfort?.setVolumePercent(volume);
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
  }, [bridge]);
  return { chatTextSize };
}
