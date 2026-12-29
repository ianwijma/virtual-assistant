import type { Bridge, DeviceSettings } from "@heem/bridge";
import {
  darknessFor,
  type IdleDarkness,
  isNight,
  type LightAndDark,
  type NightScreen,
} from "@heem/screens";
import { useEffect, useState } from "react";
import { readOwnDeviceSettings } from "../screens/ownDeviceSettings";
import { readDeviceSetting } from "../screens/usePinnedAreas";
import { useRoomLight } from "./useRoomLight";

type NightSettings = {
  lightAndDark?: LightAndDark;
  nightScreen: NightScreen;
  startsAt?: string;
  endsAt?: string;
};

function asText(value: unknown): string | undefined {
  return typeof value === "string" ? value : undefined;
}

function settingsOf(reply: DeviceSettings): NightSettings {
  const light = readDeviceSetting(reply, "light_and_dark").value;
  const night = readDeviceSetting(reply, "night_screen").value as
    | {
        night_screen?: unknown;
        night_starts_at?: unknown;
        night_ends_at?: unknown;
      }
    | undefined;
  return {
    lightAndDark: asText(light) as LightAndDark | undefined,
    nightScreen:
      night?.night_screen === "figure_asleep" ? "figure_asleep" : "clock",
    startsAt: asText(night?.night_starts_at),
    endsAt: asText(night?.night_ends_at),
  };
}

/**
 * How dark the idle screen is, and whether it is night for the figure, from
 * the settings `light_and_dark` and `night_screen`, read from the device copy and again each time a setting
 * changes. It is worked out again every minute.
 */
export function useNightSettings(
  bridge: Bridge,
  now: Date,
): { darkness: IdleDarkness; isNight: boolean; nightScreen: NightScreen } {
  const [settings, setSettings] = useState<NightSettings>({
    nightScreen: "clock",
  });
  useEffect(() => {
    let stopped = false;
    const read = () => {
      readOwnDeviceSettings(bridge)
        .then((own) => {
          if (!stopped) setSettings(settingsOf(own));
        })
        .catch((error) => console.warn("night: could not read", error));
    };
    read();
    const stop = bridge.on("device_copy.settings_changed", read);
    return () => {
      stopped = true;
      stop();
    };
  }, [bridge]);
  // Once a minute is enough: the hours are set to the minute.
  const minute = Math.floor(now.getTime() / 60_000);
  const roomLightStep = useRoomLight(bridge);
  const { lightAndDark, nightScreen, startsAt, endsAt } = settings;
  const time = new Date(minute * 60_000);
  return {
    darkness: darknessFor(
      lightAndDark,
      time,
      startsAt,
      endsAt,
      nightScreen,
      roomLightStep,
    ),
    isNight: isNight(lightAndDark, time, startsAt, endsAt, roomLightStep),
    nightScreen,
  };
}
