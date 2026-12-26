import type { Bridge, SettingsValues, SettingsWritten } from "@heem/bridge";
import { ask } from "./ask";
import { BUILT_IN_WAY_OF_TALKING, type HomeSettings } from "./features";
import { PartialSaveError } from "./useDraft";

const ZONE_KEY = "household_time_zone";
const FROM_DEVICE_KEY = "household_time_zone_from_device";
const TALKING_KEY = "assistant_way_of_talking";

/** The Household page's settings on the real server. */
export function createHomeSettings(bridge: Bridge) {
  const owner = { type: "household" } as const;
  const loadHome = async (): Promise<HomeSettings> => {
    const { values } = (await ask(
      bridge,
      "settings.read",
      {
        owner,
        setting_keys: [ZONE_KEY, FROM_DEVICE_KEY, TALKING_KEY],
      } as never,
      "settings.values",
    )) as SettingsValues;
    const stored = (key: string) =>
      values.find((one) => one.setting_key === key)?.value;
    const textOf = (key: string) => {
      const value = stored(key);
      return typeof value === "string" ? value : "";
    };
    return {
      timeZone: textOf(ZONE_KEY),
      zoneFromDevice: stored(FROM_DEVICE_KEY) === true,
      wayOfTalking: textOf(TALKING_KEY).trim() || BUILT_IN_WAY_OF_TALKING,
    };
  };
  return {
    loadHome,
    /** Sends only what was edited: another admin may have changed the rest. */
    async saveHome(draft: HomeSettings, saved: HomeSettings) {
      const values: { setting_key: string; value: unknown }[] = [];
      // Saving the zone, also the same one, says that somebody chose it.
      if (
        draft.timeZone !== saved.timeZone ||
        draft.zoneFromDevice !== saved.zoneFromDevice
      ) {
        values.push({ setting_key: ZONE_KEY, value: draft.timeZone || null });
      }
      if (draft.wayOfTalking !== saved.wayOfTalking) {
        const words = draft.wayOfTalking.trim();
        values.push({
          setting_key: TALKING_KEY,
          // The built-in words are not stored, so better ones in a later
          // version still reach this household.
          value:
            words === "" || words === BUILT_IN_WAY_OF_TALKING ? null : words,
        });
      }
      const { denied } = (await ask(
        bridge,
        "settings.write",
        { owner, values } as never,
        "settings.written",
      )) as SettingsWritten;
      const now = await loadHome();
      if (denied.length > 0) {
        throw new PartialSaveError(
          denied.includes(ZONE_KEY)
            ? "The server does not know this time zone. Choose another one."
            : "The server did not save every change.",
          now,
        );
      }
      return now;
    },
  };
}
