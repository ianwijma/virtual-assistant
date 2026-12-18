import type { Bridge, DeviceSettings } from "@heem/bridge";
import { Button, PageHead, Segmented, SettingsField, Slider } from "@heem/ui";
import { useCallback, useEffect, useRef, useState } from "react";
import {
  readDeviceSetting,
  type SavedSetting,
  saveDeviceSetting,
} from "../screens/usePinnedAreas";

/** How long a slider rests before its value is saved. */
const SAVE_AFTER_MS = 400;

type Comfort = {
  volume: number;
  brightness: number;
  chatTextSize: string;
  nightScreen: "clock" | "figure_asleep";
};

const starting: Comfort = {
  volume: 50,
  brightness: 50,
  chatTextSize: "medium",
  nightScreen: "clock",
};

function percentOf(value: unknown, fallback: number): number {
  return typeof value === "number" ? value : fallback;
}

function nightObjectOf(value: unknown): Record<string, unknown> {
  return value && typeof value === "object"
    ? (value as Record<string, unknown>)
    : {};
}

function comfortOf(reply: DeviceSettings): Comfort {
  const size = readDeviceSetting(reply, "chat_text_size").value;
  const night = nightObjectOf(readDeviceSetting(reply, "night_screen").value);
  return {
    volume: percentOf(
      readDeviceSetting(reply, "volume").value,
      starting.volume,
    ),
    brightness: percentOf(
      readDeviceSetting(reply, "brightness").value,
      starting.brightness,
    ),
    chatTextSize: typeof size === "string" ? size : starting.chatTextSize,
    nightScreen:
      night.night_screen === "figure_asleep" ? "figure_asleep" : "clock",
  };
}

/**
 * The tablet's own settings: the comfort settings anyone at the tablet may
 * change, and nothing else. They are read from the device copy and saved to
 * it, as every device setting is. The night hours are set in the admin panel,
 * so the night screen is saved with the hours it already has.
 */
export function TabletSettings({
  bridge,
  onClose,
}: {
  bridge: Bridge;
  onClose: () => void;
}) {
  const [comfort, setComfort] = useState<Comfort | undefined>();
  // The version and owner of each key, as the last read saw them.
  const saved = useRef<Record<string, SavedSetting>>({});
  const nightHours = useRef<Record<string, unknown>>({});
  // Saves go one after the other, each on the version the one before made.
  const queue = useRef<Promise<void>>(Promise.resolve());
  const timers = useRef<Record<string, number>>({});

  useEffect(() => {
    let live = true;
    const read = () =>
      bridge
        .request("device_copy.settings_read", {})
        .then((answer) => {
          if (!live) return;
          const reply = answer.body as DeviceSettings;
          for (const key of [
            "volume",
            "brightness",
            "chat_text_size",
            "night_screen",
          ])
            saved.current[key] = readDeviceSetting(reply, key).saved;
          nightHours.current = nightObjectOf(
            readDeviceSetting(reply, "night_screen").value,
          );
          setComfort(comfortOf(reply));
        })
        .catch((error) => console.warn("settings: could not read", error));
    void read();
    const stop = bridge.on("device_copy.settings_changed", () => void read());
    return () => {
      live = false;
      stop();
    };
  }, [bridge]);

  const save = useCallback(
    (key: string, value: unknown) => {
      saved.current[key] ??= {};
      const entry = saved.current[key];
      queue.current = queue.current
        .then(() => saveDeviceSetting(bridge, entry, key, value))
        .catch((error) => console.warn("settings: could not save", error));
    },
    [bridge],
  );
  const saveSoon = useCallback(
    (key: string, value: unknown) => {
      window.clearTimeout(timers.current[key]);
      timers.current[key] = window.setTimeout(
        () => save(key, value),
        SAVE_AFTER_MS,
      );
    },
    [save],
  );
  useEffect(
    () => () => {
      for (const timer of Object.values(timers.current))
        window.clearTimeout(timer);
    },
    [],
  );

  if (!comfort) return null;
  return (
    <div className="flex h-dvh w-full flex-col gap-6 overflow-y-auto p-6">
      <PageHead title="Settings" sentence="How this tablet looks and sounds." />
      <SettingsField label="Volume">
        <Slider
          aria-label="Volume"
          value={comfort.volume}
          onValueChange={(next) => {
            setComfort({ ...comfort, volume: next });
            saveSoon("volume", next);
          }}
        />
      </SettingsField>
      <SettingsField label="Brightness">
        <Slider
          aria-label="Brightness"
          value={comfort.brightness}
          onValueChange={(next) => {
            setComfort({ ...comfort, brightness: next });
            saveSoon("brightness", next);
          }}
        />
      </SettingsField>
      <SettingsField label="Chat text size">
        <Segmented
          aria-label="Chat text size"
          block
          options={[
            { value: "small", label: "Small" },
            { value: "medium", label: "Medium" },
            { value: "large", label: "Large" },
          ]}
          value={comfort.chatTextSize}
          onValueChange={(next) => {
            setComfort({ ...comfort, chatTextSize: next });
            save("chat_text_size", next);
          }}
        />
      </SettingsField>
      <SettingsField label="Night screen">
        <Segmented
          aria-label="Night screen"
          block
          options={[
            { value: "clock", label: "Clock" },
            { value: "figure_asleep", label: "Figure asleep" },
          ]}
          value={comfort.nightScreen}
          onValueChange={(next) => {
            setComfort({
              ...comfort,
              nightScreen: next as Comfort["nightScreen"],
            });
            // The hours stay as they are: they are set in the admin panel.
            nightHours.current = { ...nightHours.current, night_screen: next };
            save("night_screen", nightHours.current);
          }}
        />
      </SettingsField>
      <div>
        <Button onClick={onClose}>Back</Button>
      </div>
    </div>
  );
}
