import type { Bridge, SettingsValues, SettingsWritten } from "@heem/bridge";
import { ask } from "./ask";
import { BUILT_IN_WAY_OF_TALKING, type HomeSettings } from "./features";
import { PartialSaveError } from "./useDraft";

const ZONE_KEY = "household_time_zone";
const TALKING_KEY = "assistant_way_of_talking";

/** The Household page's settings on the real server. */
export function createHomeSettings(bridge: Bridge) {
  const owner = { type: "household" } as const;
  const loadHome = async (): Promise<HomeSettings> => {
    const { values } = (await ask(
      bridge,
      "settings.read",
      { owner, setting_keys: [ZONE_KEY, TALKING_KEY] } as never,
      "settings.values",
    )) as SettingsValues;
    const stored = (key: string) => {
      const value = values.find((one) => one.setting_key === key)?.value;
      return typeof value === "string" ? value : "";
    };
    return {
      timeZone: stored(ZONE_KEY),
      wayOfTalking: stored(TALKING_KEY).trim() || BUILT_IN_WAY_OF_TALKING,
    };
  };
  return {
    loadHome,
    async saveHome({ timeZone, wayOfTalking }: HomeSettings) {
      const words = wayOfTalking.trim();
      const { denied } = (await ask(
        bridge,
        "settings.write",
        {
          owner,
          values: [
            { setting_key: ZONE_KEY, value: timeZone || null },
            {
              setting_key: TALKING_KEY,
              // The built-in words are not stored, so better ones in a later
              // version still reach this household.
              value:
                words === "" || words === BUILT_IN_WAY_OF_TALKING
                  ? null
                  : words,
            },
          ],
        } as never,
        "settings.written",
      )) as SettingsWritten;
      const now = await loadHome();
      if (denied.length > 0) {
        throw new PartialSaveError(
          "The server did not save every change.",
          now,
        );
      }
      return now;
    },
  };
}
