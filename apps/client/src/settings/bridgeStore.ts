// The settings store over the bridge: the page asks the core for the copy of
// the settings this device holds, and saves a change through the core, which
// sends it to the server. Messages: crates/protocol/src/device_copy.rs.

import type {
  Bridge,
  DeviceSettingSaved,
  DeviceSettings,
  SettingOwner,
} from "@heem/bridge";
import type {
  SavedSetting,
  SaveOutcome,
  SettingChange,
  SettingsStore,
  SettingValue,
} from "./store";

function isSettingValue(value: unknown): value is SettingValue {
  return typeof value === "boolean" || typeof value === "string";
}

/**
 * The settings of the bridge's device. `owner` is whose settings are saved
 * when a key was not read first; a key that was read is saved with the owner
 * it came with.
 */
export function bridgeSettingsStore(
  bridge: Bridge,
  owner: SettingOwner = { type: "household" },
): SettingsStore {
  const owners = new Map<string, SettingOwner>();
  return {
    async load() {
      const reply = await bridge.request("device_copy.settings_read", {});
      const { settings } = reply.body as DeviceSettings;
      const saved: SavedSetting[] = [];
      for (const setting of settings) {
        if (!isSettingValue(setting.value)) continue;
        owners.set(setting.setting_key, setting.owner);
        saved.push({
          setting_key: setting.setting_key,
          value: setting.value,
          version: setting.version,
        });
      }
      return saved;
    },
    async save(changes: SettingChange[]) {
      const outcome: SaveOutcome = { applied: [], refused: [], denied: [] };
      // One at a time, so a later change of a setting sees the earlier one.
      for (const change of changes) {
        const reply = await bridge.request("device_copy.setting_save", {
          owner: owners.get(change.setting_key) ?? owner,
          setting_key: change.setting_key,
          value: change.value,
          based_on_version: change.based_on,
        });
        const result = (reply.body as DeviceSettingSaved).outcome;
        if (result.type === "applied") {
          outcome.applied.push({
            change: change.change,
            setting_key: change.setting_key,
            value: change.value,
            version: result.version,
          });
        } else if (result.type === "refused") {
          outcome.refused.push({
            change: change.change,
            current: isSettingValue(result.current_value)
              ? result.current_value
              : undefined,
            version: result.current_version,
          });
        } else {
          outcome.denied.push(change.change);
        }
      }
      return outcome;
    },
  };
}
