import type { Bridge, DeviceSettings } from "@heem/bridge";
import { useCallback, useEffect, useRef, useState } from "react";
import {
  readDeviceSetting,
  type SavedSetting,
  saveDeviceSetting,
} from "../screens/usePinnedAreas";
import { type OpeningScreen, resolveOpeningScreen } from "./openingScreen";

const SETTING_KEY = "opening_screen";

/**
 * The screen the phone opens on, read from the `opening_screen` device
 * setting at start. `loaded` is true once the read is done (or has failed, and
 * the overview stands). `setOpeningScreen` saves a new choice.
 */
export function useOpeningScreen(bridge: Bridge): {
  openingScreen: OpeningScreen;
  loaded: boolean;
  setOpeningScreen: (screen: OpeningScreen) => void;
  followSaved: (value: unknown) => void;
} {
  const [openingScreen, setScreen] = useState<OpeningScreen>("overview");
  const [loaded, setLoaded] = useState(false);
  const saved = useRef<SavedSetting>({});
  // Saves go one after the other, each on the version the one before made.
  const queue = useRef<Promise<void>>(Promise.resolve());

  useEffect(() => {
    let live = true;
    bridge
      .request("device_copy.settings_read", {})
      .then((reply) => {
        const read = readDeviceSetting(
          reply.body as DeviceSettings,
          SETTING_KEY,
        );
        saved.current = read.saved;
        if (live) setScreen(resolveOpeningScreen(read.value));
      })
      .catch(() => {})
      .finally(() => {
        if (live) setLoaded(true);
      });
    return () => {
      live = false;
    };
  }, [bridge]);

  const setOpeningScreen = useCallback(
    (screen: OpeningScreen) => {
      setScreen(screen);
      queue.current = queue.current
        .then(() =>
          saveDeviceSetting(bridge, saved.current, SETTING_KEY, screen),
        )
        .catch(() => {});
    },
    [bridge],
  );

  // The value was saved elsewhere (Settings): follow it without saving again.
  const followSaved = useCallback((value: unknown) => {
    setScreen(resolveOpeningScreen(value));
  }, []);

  return { openingScreen, loaded, setOpeningScreen, followSaved };
}
