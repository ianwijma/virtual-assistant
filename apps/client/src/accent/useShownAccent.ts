// The accent this device shows: its own, its person's, or the household's
// (docs/design/visual/colour.md). It is put on the page's root element.

import type {
  Bridge,
  DeviceSettingChange,
  DeviceSettings,
  DeviceSettingValue,
  SettingOwner,
} from "@heem/bridge";
import { accentFromWire, type StoredAccent } from "@heem/screens";
import { type CSSProperties, useEffect, useState } from "react";
import { accentNameOf, ownAccentStyleOf } from "../tablet/useSpeakerChip";

export type ShownAccent = {
  /** The class of a built-in accent, such as `accent-ember`. */
  className?: string;
  /** The colours of an accent of one's own. */
  style?: CSSProperties;
  householdAccent: StoredAccent;
};

const unsetHouseholdAccent: StoredAccent = { name: "tide" };

/** A stored value that names an accent that can be shown. */
const isShowable = (value: unknown) =>
  accentNameOf(value) !== undefined || ownAccentStyleOf(value) !== undefined;

export function shownAccentOf(
  settings: DeviceSettingValue[],
  waitingChanges: DeviceSettingChange[],
  deviceId: string,
  householdDevice: boolean,
): ShownAccent {
  // A waiting change wins over the stored value, also when it clears it.
  const accentOf = (isOwner: (owner: SettingOwner) => boolean): unknown => {
    const matches = (kept: { owner: SettingOwner; setting_key: string }) =>
      kept.setting_key === "accent" && isOwner(kept.owner);
    const waiting = waitingChanges.find(matches);
    return waiting ? waiting.value : settings.find(matches)?.value;
  };
  const person = householdDevice
    ? undefined
    : accentOf((owner) => owner.type === "person");
  const device = accentOf(
    (owner) => owner.type === "device" && owner.device === deviceId,
  );
  const household = accentOf((owner) => owner.type === "household");
  const householdName = accentNameOf(household);
  const householdAccent = householdName
    ? { name: householdName }
    : ((ownAccentStyleOf(household) && accentFromWire(household)) ??
      unsetHouseholdAccent);
  const shown = [device, person, household].find(isShowable);
  const style = ownAccentStyleOf(shown);
  if (style) return { style, householdAccent };
  const name = accentNameOf(shown) ?? "tide";
  return { className: `accent-${name}`, householdAccent };
}

/** Puts the accent on the root element. Gives a function that takes it off. */
function putOnRoot({ className, style }: ShownAccent): () => void {
  const root = document.documentElement;
  const colours = Object.entries(style ?? {});
  if (className) root.classList.add(className);
  for (const [property, colour] of colours)
    root.style.setProperty(property, String(colour));
  return () => {
    if (className) root.classList.remove(className);
    for (const [property] of colours) root.style.removeProperty(property);
  };
}

/**
 * Shows the accent of this device on the page, and gives the household's
 * accent. It reads the settings at start, when the server changed one, and
 * when a save of this page is answered.
 */
export function useShownAccent(
  bridge: Bridge,
  deviceOwner: Promise<{ device: string }>,
  householdDevice: boolean,
): StoredAccent {
  const [shown, setShown] = useState<ShownAccent>();
  useEffect(() => {
    let current = true;
    let newest = 0;
    const read = async () => {
      const asked = ++newest;
      try {
        const { device } = await deviceOwner;
        const reply = await bridge.request("device_copy.settings_read", {});
        const { settings, waiting_changes } = reply.body as DeviceSettings;
        const next = shownAccentOf(
          settings,
          waiting_changes,
          device,
          householdDevice,
        );
        // A later read may have answered first.
        if (current && asked === newest) setShown(next);
      } catch (error) {
        console.warn("The accent could not be read.", error);
      }
    };
    // `on` also hears the reply to a save of this page.
    const stops = [
      bridge.on("device_copy.settings_changed", () => void read()),
      bridge.on("device_copy.settings_saved", () => void read()),
    ];
    void read();
    return () => {
      current = false;
      for (const stop of stops) stop();
    };
  }, [bridge, deviceOwner, householdDevice]);
  useEffect(() => (shown ? putOnRoot(shown) : undefined), [shown]);
  return shown?.householdAccent ?? unsetHouseholdAccent;
}
