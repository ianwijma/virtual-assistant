import type { HouseholdDeviceName } from "@heem/bridge";
import type { SettingWords } from "@heem/screens";
import { fromWire } from "./bridgeStore";
import { describeValue } from "./SettingNotices";
import { settingDefinitions, withAssistants } from "./store";

/**
 * A setting and one of its values in the words of the settings page, for the
 * card of a refused change. Nothing for a setting that page does not show.
 */
export function refusedSettingWords(
  assistants: { assistantId: string; name: string }[],
  householdDevices: HouseholdDeviceName[] = [],
): SettingWords {
  return (settingKey, value) => {
    const definition = settingDefinitions.find(
      (candidate) => candidate.setting_key === settingKey,
    );
    if (!definition) return undefined;
    const shown = fromWire(settingKey, value);
    return {
      name: definition.label,
      value:
        shown === undefined
          ? "No value"
          : describeValue(
              withAssistants(definition, assistants, shown),
              shown,
              householdDevices,
            ),
    };
  };
}
