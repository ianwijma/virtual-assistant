// The unsaved changes of a settings page, as plain functions.
import type {
  RefusedSetting,
  SavedSetting,
  SaveOutcome,
  SettingChange,
  SettingValue,
} from "./store";

/** The changed values by setting key. Empty when nothing has changed. */
export type SettingsDraft = Readonly<Record<string, SettingValue>>;

export function discardDraft(): SettingsDraft {
  return {};
}

/** A setting set back to its saved value leaves the draft. */
export function changeSetting(
  draft: SettingsDraft,
  settingKey: string,
  value: SettingValue,
  saved: SavedSetting[],
): SettingsDraft {
  const savedValue = saved.find(
    (setting) => setting.setting_key === settingKey,
  )?.value;
  if (savedValue === value) {
    const { [settingKey]: _removed, ...rest } = draft;
    return rest;
  }
  return { ...draft, [settingKey]: value };
}

export function changeCount(draft: SettingsDraft): number {
  return Object.keys(draft).length;
}

/** The batch to save: each change says the version it was based on. */
export function buildChanges(
  saved: SavedSetting[],
  draft: SettingsDraft,
): SettingChange[] {
  const changes: SettingChange[] = [];
  for (const [settingKey, value] of Object.entries(draft)) {
    const current = saved.find((setting) => setting.setting_key === settingKey);
    changes.push({
      setting_key: settingKey,
      value,
      based_on_version: current?.version ?? 0,
    });
  }
  return changes;
}

/**
 * Takes the server's answer in: applied values and the current value of
 * every refused one become the saved values, and the draft is empty. The
 * refused changes are handed back so the view can show them.
 */
export function applyOutcome(
  saved: SavedSetting[],
  _draft: SettingsDraft,
  outcome: SaveOutcome,
): { saved: SavedSetting[]; draft: SettingsDraft; refused: RefusedSetting[] } {
  const newest = new Map(
    saved.map((setting) => [setting.setting_key, setting]),
  );
  for (const setting of outcome.applied)
    newest.set(setting.setting_key, setting);
  for (const refused of outcome.refused) {
    newest.set(refused.current.setting_key, refused.current);
  }
  return {
    saved: [...newest.values()],
    draft: discardDraft(),
    refused: outcome.refused,
  };
}
