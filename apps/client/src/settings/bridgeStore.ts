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
 * The settings of one device. `owner` is that device: only its settings are
 * read, and every save is made for it.
 */
export function bridgeSettingsStore(
  bridge: Bridge,
  owner: Extract<SettingOwner, { type: "device" }>,
): SettingsStore {
  return {
    async load() {
      const reply = await bridge.request("device_copy.settings_read", {});
      const { settings } = reply.body as DeviceSettings;
      const saved: SavedSetting[] = [];
      for (const setting of settings) {
        if (setting.owner.type !== "device") continue;
        if (setting.owner.device !== owner.device) continue;
        if (!isSettingValue(setting.value)) continue;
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
      for (const [index, change] of changes.entries()) {
        let result: DeviceSettingSaved["outcome"];
        try {
          const reply = await bridge.request("device_copy.setting_save", {
            owner,
            setting_key: change.setting_key,
            value: change.value,
            based_on_version: change.based_on,
          });
          result = (reply.body as DeviceSettingSaved).outcome;
        } catch {
          // Keep what was answered; this change and the rest are retried.
          outcome.unsent = changes.slice(index).map((c) => c.change);
          break;
        }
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
