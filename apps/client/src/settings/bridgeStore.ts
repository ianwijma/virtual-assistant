// The settings store over the bridge: the page asks the core for the copy of
// the settings this device holds, and saves a change through the core, which
// sends it to the server. Messages: crates/protocol/src/device_copy.rs.

import type {
  Bridge,
  DeviceSettings,
  DeviceSettingsSaved,
  SettingOwner,
} from "@heem/bridge";
import {
  overlayOnDefaults,
  type SavedSetting,
  type SaveOutcome,
  type SettingChange,
  type SettingsStore,
  type SettingValue,
} from "./store";

function isSettingValue(value: unknown): value is SettingValue {
  return typeof value === "boolean" || typeof value === "string";
}

type DeviceOwner = Extract<SettingOwner, { type: "device" }>;

/**
 * The settings of one device. `owner` is that device, or a promise of it for
 * when the id is not known yet: load and save wait for it, only its settings
 * are read, and every save is made for it.
 */
export function bridgeSettingsStore(
  bridge: Bridge,
  device: DeviceOwner | Promise<DeviceOwner>,
): SettingsStore {
  return {
    async load() {
      const owner = await device;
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
      return overlayOnDefaults(saved);
    },
    async save(changes: SettingChange[]) {
      const outcome: SaveOutcome = { applied: [], refused: [], denied: [] };
      if (changes.length === 0) return outcome;
      const owner = await device;
      // One batch for the whole Save.
      let results: DeviceSettingsSaved["results"];
      try {
        const reply = await bridge.request("device_copy.settings_save", {
          changes: changes.map((change) => ({
            owner,
            setting_key: change.setting_key,
            value: change.value,
            based_on_version: change.based_on,
          })),
        });
        results = (reply.body as DeviceSettingsSaved).results;
      } catch {
        outcome.unsent = changes.map((c) => c.change);
        return outcome;
      }
      const unsent: string[] = [];
      for (const change of changes) {
        const result = results.find(
          (r) => r.setting_key === change.setting_key,
        )?.outcome;
        if (!result) {
          unsent.push(change.change);
        } else if (result.type === "applied") {
          outcome.applied.push({
            change: change.change,
            setting_key: change.setting_key,
            value: change.value,
            version: result.version,
          });
        } else if (result.type === "waiting") {
          // Kept on the device and sent when the server can be reached: shown
          // as saved, at the version the person saw.
          outcome.applied.push({
            change: change.change,
            setting_key: change.setting_key,
            value: change.value,
            version: change.based_on,
          });
          outcome.waiting = [...(outcome.waiting ?? []), change.setting_key];
        } else if (result.type === "stale") {
          outcome.refused.push({
            change: change.change,
            current: isSettingValue(result.current_value)
              ? result.current_value
              : undefined,
            version: result.current_version,
          });
        } else {
          // Invalid or denied: the reason is in the result.
          outcome.denied.push(change.change);
        }
      }
      if (unsent.length > 0) outcome.unsent = unsent;
      return outcome;
    },
  };
}
