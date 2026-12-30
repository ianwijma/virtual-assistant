import type { Bridge, DeviceSettings } from "@heem/bridge";
import { deviceWords, useHeemVersions } from "@heem/screens";
import {
  Button,
  PageHead,
  Segmented,
  Select,
  SettingsField,
  Slider,
  VersionLine,
} from "@heem/ui";
import { useCallback, useEffect, useRef, useState } from "react";
import { usePlatform } from "../platform/PlatformProvider";
import { readOwnDeviceSettings } from "../screens/ownDeviceSettings";
import {
  readDeviceSetting,
  type SavedSetting,
  saveDeviceSetting,
} from "../screens/usePinnedAreas";
import { deviceForm } from "../setup/device-form";
import { BrowserSwitches } from "./BrowserSwitches";
import { ComputerComfortRows } from "./ComputerComfortRows";
import { type TabletAccent, TabletAccentPage } from "./TabletAccentPage";
import {
  type AdminConfirmation,
  TabletAdminSection,
  type TabletReset,
} from "./TabletAdminSection";

/** How long a slider rests before its value is saved. */
const SAVE_AFTER_MS = 400;

type Comfort = {
  volume: number;
  brightness: number;
  chatTextSize: string;
  nightScreen: "clock" | "figure_asleep";
  /** Whether the tablet goes dark by the hours: set in the admin panel. */
  darkByTime: boolean;
  nightStartsAt: string;
  nightEndsAt: string;
};

/** The hours of the night screen when none are stored, as in the admin panel. */
const startingNightStartsAt = "21:00";
const startingNightEndsAt = "07:00";

const starting: Comfort = {
  volume: 50,
  brightness: 50,
  chatTextSize: "medium",
  nightScreen: "clock",
  darkByTime: false,
  nightStartsAt: startingNightStartsAt,
  nightEndsAt: startingNightEndsAt,
};

const two = (n: number) => String(n).padStart(2, "0");
const hourOptions = Array.from({ length: 24 }, (_, hour) => ({
  value: two(hour),
  label: two(hour),
}));
const minuteOptions = Array.from({ length: 60 }, (_, minute) => ({
  value: two(minute),
  label: `:${two(minute)}`,
}));

/** A time of day to the minute: an hour and a minute, saved as HH:MM. */
function TimeField({
  label,
  value,
  onValueChange,
}: {
  label: string;
  value: string;
  onValueChange: (next: string) => void;
}) {
  const [hour = "00", minute = "00"] = value.split(":");
  return (
    <div className="flex gap-2">
      <Select
        aria-label={`${label} hour`}
        options={hourOptions}
        value={hour}
        onValueChange={(next) => onValueChange(`${next}:${minute}`)}
      />
      <Select
        aria-label={`${label} minute`}
        options={minuteOptions}
        value={minute}
        onValueChange={(next) => onValueChange(`${hour}:${next}`)}
      />
    </div>
  );
}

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
    darkByTime:
      readDeviceSetting(reply, "light_and_dark").value === "time_of_day",
    nightStartsAt:
      typeof night.night_starts_at === "string"
        ? night.night_starts_at
        : startingNightStartsAt,
    nightEndsAt:
      typeof night.night_ends_at === "string"
        ? night.night_ends_at
        : startingNightEndsAt,
  };
}

/**
 * The tablet's own settings: the comfort settings anyone at the tablet may
 * change, and at the end the tablet's accent and what is for an admin, both
 * behind an admin's code. The comfort settings are read from the device copy
 * and saved to it, as every device setting is. The night hours show when the
 * tablet goes dark by time (set in the admin panel) and are saved with the
 * night screen.
 */
export function TabletSettings({
  bridge,
  reset,
  accent,
  opensWithoutHome,
  onAdminSheetOpenChange,
  onClose,
}: {
  bridge: Bridge;
  /** What "Reset this app" and "Sign out" need. */
  reset: TabletReset;
  accent: TabletAccent;
  /** Said under the version. */
  opensWithoutHome?: boolean;
  /** Told when the sheet for an admin's code opens and closes. */
  onAdminSheetOpenChange?: (open: boolean) => void;
  onClose: () => void;
}) {
  const { computerComfort, tabletComfort } = usePlatform();
  const version = useHeemVersions(bridge);
  const [comfort, setComfort] = useState<Comfort | undefined>();
  const [accentOpen, setAccentOpen] = useState(false);
  const closeAccent = useCallback(() => setAccentOpen(false), []);
  const [confirmation, setConfirmation] = useState<AdminConfirmation>();
  // The version and owner of each key, as the last read saw them.
  const saved = useRef<Record<string, SavedSetting>>({});
  const nightHours = useRef<Record<string, unknown>>({});
  // Saves go one after the other, each on the version the one before made.
  const queue = useRef<Promise<void>>(Promise.resolve());
  const timers = useRef<Record<string, number>>({});
  // The values that wait for their timer: saved at once when Settings closes.
  const pending = useRef<Record<string, unknown>>({});

  useEffect(() => {
    let live = true;
    const read = () =>
      readOwnDeviceSettings(bridge)
        .then((reply) => {
          if (!live) return;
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
      pending.current[key] = value;
      timers.current[key] = window.setTimeout(() => {
        delete pending.current[key];
        save(key, value);
      }, SAVE_AFTER_MS);
    },
    [save],
  );
  // The hours are saved with the night screen, as the admin panel saves them.
  const saveHours = (
    field: "night_starts_at" | "night_ends_at",
    next: string,
  ) => {
    if (!comfort) return;
    setComfort({
      ...comfort,
      ...(field === "night_starts_at"
        ? { nightStartsAt: next }
        : { nightEndsAt: next }),
    });
    nightHours.current = {
      night_screen: comfort.nightScreen,
      night_starts_at: comfort.nightStartsAt,
      night_ends_at: comfort.nightEndsAt,
      ...nightHours.current,
      [field]: next,
    };
    save("night_screen", nightHours.current);
  };
  // Leaving Settings (Back, or the areas closing) saves what still waits.
  useEffect(
    () => () => {
      for (const timer of Object.values(timers.current))
        window.clearTimeout(timer);
      for (const [key, value] of Object.entries(pending.current))
        save(key, value);
      pending.current = {};
    },
    [save],
  );

  // Until they are read, or when they cannot be, there still is a way back and the
  // way to a reset.
  const page = (
    // Hidden, not gone, under the accent's page: the confirmation stays.
    <div
      className={`${accentOpen ? "hidden" : "flex"} h-dvh w-full flex-col gap-6 overflow-y-auto p-6`}
    >
      <PageHead
        title="Settings"
        sentence={`How this ${deviceWords[deviceForm()]} looks and sounds.`}
      />
      {/* On a computer they are the computer's own (decision 2190). */}
      {deviceForm() === "desktop" ? (
        computerComfort ? (
          <ComputerComfortRows api={computerComfort} />
        ) : null
      ) : tabletComfort && comfort ? (
        <>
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
        </>
      ) : null}
      {comfort ? (
        <>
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
                nightHours.current = {
                  ...nightHours.current,
                  night_screen: next,
                };
                save("night_screen", nightHours.current);
              }}
            />
          </SettingsField>
          {comfort.darkByTime ? (
            <>
              <SettingsField label="Dark from">
                <TimeField
                  label="Dark from"
                  value={comfort.nightStartsAt}
                  onValueChange={(next) => saveHours("night_starts_at", next)}
                />
              </SettingsField>
              <SettingsField label="Light from">
                <TimeField
                  label="Light from"
                  value={comfort.nightEndsAt}
                  onValueChange={(next) => saveHours("night_ends_at", next)}
                />
              </SettingsField>
            </>
          ) : null}
        </>
      ) : null}
      <BrowserSwitches />
      <TabletAdminSection
        bridge={bridge}
        reset={reset}
        onSheetOpenChange={onAdminSheetOpenChange}
        accent={accent}
        accentPageOpen={accentOpen}
        onOpenAccent={() => setAccentOpen(true)}
        confirmation={confirmation}
        onConfirmationChange={setConfirmation}
      />
      <div>
        <Button onClick={onClose}>Back</Button>
      </div>
      <VersionLine
        {...version}
        opensWithoutHome={opensWithoutHome}
        className="px-0!"
      />
    </div>
  );
  return (
    <>
      {page}
      {accentOpen ? (
        <TabletAccentPage
          bridge={bridge}
          signedIn={reset.signedIn}
          accent={accent}
          onAdminSheetOpenChange={onAdminSheetOpenChange}
          onConfirmed={(seconds) => setConfirmation({ seconds })}
          onClose={closeAccent}
        />
      ) : null}
    </>
  );
}
