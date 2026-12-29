import type { Bridge } from "@heem/bridge";
import { useEffect } from "react";
import { rejectsDevice } from "../rejectsDevice";

/**
 * Calls the handler when what this device shows is no longer its person's: the
 * server does not know the device any more (a welcome without a device), or
 * somebody signs in anew.
 */
export function useSignInEnded(
  bridge: Bridge,
  onEnded: () => void,
  enabled = true,
) {
  useEffect(() => {
    if (!enabled) return;
    const stops = [
      bridge.on("session.welcome", (body) => {
        if (rejectsDevice(body)) onEnded();
      }),
      bridge.on("signin.granted", () => onEnded()),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, [bridge, onEnded, enabled]);
}
