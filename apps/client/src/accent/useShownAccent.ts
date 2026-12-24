// The accent this device shows: its own, its person's, or the household's
// (docs/design/visual/colour.md). It is put on the page's root element.

import type {
  Bridge,
  DeviceSettingChange,
  DeviceSettings,
  DeviceSettingValue,
  SettingOwner,
} from "@heem/bridge";
import type { AccentChoice } from "@heem/ui";
import { type CSSProperties, useEffect, useState } from "react";
import { accentNameOf, ownAccentStyleOf } from "../tablet/useSpeakerChip";

/** What the Accent page needs to know beside the device's own accent. */
export type FollowedAccent = {
  householdAccentName: string;
  /**
   * What the device shows while it follows the household: the signed-in
   * person's accent when they have one, else the household's.
   */
  accentWhenFollowing: AccentChoice;
};

export type ShownAccent = FollowedAccent & {
  /** The class of a built-in accent, such as `accent-ember`. */
  className?: string;
  /** The colours of an accent of the person's own. */
  style?: CSSProperties;
};

const startingAccent: FollowedAccent = {
  householdAccentName: "tide",
  accentWhenFollowing: { kind: "accent", accent: "tide" },
};

export function shownAccentOf(
  settings: DeviceSettingValue[],
  waitingChanges: DeviceSettingChange[],
  deviceId: string,
  householdDevice: boolean,
): ShownAccent {
  // The newest waiting change wins over the stored value, also when it clears it.
  const accentOf = (isOwner: (owner: SettingOwner) => boolean): unknown => {
    const matches = (kept: { owner: SettingOwner; setting_key: string }) =>
      kept.setting_key === "accent" && isOwner(kept.owner);
    const waiting = waitingChanges.filter(matches).at(-1);
    return waiting ? waiting.value : settings.find(matches)?.value;
  };
  const person = householdDevice
    ? undefined
    : accentOf((owner) => owner.type === "person");
  const device = accentOf(
    (owner) => owner.type === "device" && owner.device === deviceId,
  );
  const household = accentNameOf(
    accentOf((owner) => owner.type === "household"),
  );
  const householdAccentName = household ?? "tide";
  const deviceAccentName = accentNameOf(device);
  const personStyle = ownAccentStyleOf(person);
  const nameWhenFollowing = accentNameOf(person) ?? householdAccentName;
  const followed: FollowedAccent = {
    householdAccentName,
    accentWhenFollowing: personStyle
      ? { kind: "own", colors: coloursOf(personStyle) }
      : { kind: "accent", accent: nameWhenFollowing },
  };
  if (personStyle && !deviceAccentName)
    return { ...followed, style: personStyle };
  return {
    ...followed,
    className: `accent-${deviceAccentName ?? nameWhenFollowing}`,
  };
}

/** The two colours that `ownAccentStyleOf` set. */
function coloursOf(style: CSSProperties): [string, string] {
  const properties = style as Record<string, string>;
  return [properties["--accent"], properties["--accent-2"]];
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
 * accent and what the device shows while it follows. It reads the settings at start, when the server changed one, and
 * when a save of this page is answered.
 */
export function useShownAccent(
  bridge: Bridge,
  deviceOwner: Promise<{ device: string }>,
  householdDevice: boolean,
): FollowedAccent {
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
  return shown ?? startingAccent;
}
