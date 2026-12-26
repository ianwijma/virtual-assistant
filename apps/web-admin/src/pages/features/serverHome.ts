import type { Bridge, SettingsValues, SettingsWritten } from "@heem/bridge";
import { TIME_ZONE_NOT_KNOWN } from "../../setup/firstRun";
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
      if (draft.timeZone !== saved.timeZone) {
        // The server takes the mark "from a device" away with it.
        values.push({ setting_key: ZONE_KEY, value: draft.timeZone || null });
      } else if (draft.zoneFromDevice !== saved.zoneFromDevice) {
        // "This is right" takes only the mark away. The zone is not sent: another
        // admin may have corrected it meanwhile.
        values.push({ setting_key: FROM_DEVICE_KEY, value: false });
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
        const zoneRefused = denied.includes(ZONE_KEY);
        throw new PartialSaveError(
          zoneRefused
            ? TIME_ZONE_NOT_KNOWN
            : "The server did not save every change.",
          now,
          // What was refused stays in its field, to be corrected.
          {
            ...now,
            ...(zoneRefused ? { timeZone: draft.timeZone } : {}),
            ...(denied.includes(TALKING_KEY)
              ? { wayOfTalking: draft.wayOfTalking }
              : {}),
          },
        );
      }
      return now;
    },
  };
}
