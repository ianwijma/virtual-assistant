// The unsaved changes of a settings page, as plain functions.
import { isSameAccent } from "@heem/screens";
import type {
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

// Own colours and devices are compared by content, every other value as it is.
function isSameValue(a: SettingValue | undefined, b: SettingValue) {
  if (typeof a !== "object" || typeof b !== "object") return a === b;
  if (a.kind === "device_list" || b.kind === "device_list")
    return (
      a.kind === "device_list" &&
      b.kind === "device_list" &&
      a.device_ids.join() === b.device_ids.join()
    );
  return isSameAccent(
    { name: "own", colours: a.colours },
    { name: "own", colours: b.colours },
  );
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
  if (isSameValue(savedValue, value)) {
    const { [settingKey]: _removed, ...rest } = draft;
    return rest;
  }
  return { ...draft, [settingKey]: value };
}

export function changeCount(draft: SettingsDraft): number {
  return Object.keys(draft).length;
}

/**
 * The batch to save: each change says the version it was based on. That is
 * the version the person saw when they edited (`editedFrom`), or the saved
 * one when none was kept.
 */
export function buildChanges(
  saved: SavedSetting[],
  draft: SettingsDraft,
  editedFrom: Readonly<Record<string, number | undefined>> = {},
): SettingChange[] {
  const changes: SettingChange[] = [];
  for (const [settingKey, value] of Object.entries(draft)) {
    const current = saved.find((setting) => setting.setting_key === settingKey);
    changes.push({
      change: crypto.randomUUID(),
      setting_key: settingKey,
      value,
      based_on:
        settingKey in editedFrom ? editedFrom[settingKey] : current?.version,
    });
  }
  return changes;
}

/** A change that was not saved, and why. */
export type NotSaved =
  | {
      kind: "refused";
      /** What the person tried to save. */
      change: SettingChange;
      /** What the setting is now. Absent when it has no value. */
      current?: SettingValue;
      version: number;
    }
  | { kind: "denied"; change: SettingChange };

/**
 * Takes the server's answer in: applied values and the current value of
 * every refused one become the saved values. The refused and the denied
 * changes are handed back, with what was sent, so the view can show them.
 * The draft is not touched here: see `draftAfterSave`.
 */
export function applyOutcome(
  saved: SavedSetting[],
  sent: SettingChange[],
  outcome: SaveOutcome,
): { saved: SavedSetting[]; notSaved: NotSaved[] } {
  const newest = new Map(
    saved.map((setting) => [setting.setting_key, setting]),
  );
  const sentById = new Map(sent.map((change) => [change.change, change]));
  for (const setting of outcome.applied)
    newest.set(setting.setting_key, {
      setting_key: setting.setting_key,
      value: setting.value,
      version: setting.version,
    });
  const notSaved: NotSaved[] = [];
  for (const refused of outcome.refused) {
    const change = sentById.get(refused.change);
    if (!change) continue;
    if (refused.current !== undefined) {
      newest.set(change.setting_key, {
        setting_key: change.setting_key,
        value: refused.current,
        version: refused.version,
      });
    }
    notSaved.push({
      kind: "refused",
      change:
        refused.yours === undefined
          ? change
          : { ...change, value: refused.yours },
      current: refused.current,
      version: refused.version,
    });
  }
  for (const id of outcome.denied) {
    const change = sentById.get(id);
    if (change) notSaved.push({ kind: "denied", change });
  }
  return { saved: [...newest.values()], notSaved };
}

/**
 * The draft once a save is done: what was sent leaves it, but a setting that
 * was changed again, or first changed, while the save was in flight stays.
 */
export function draftAfterSave(
  sent: SettingChange[],
  current: SettingsDraft,
): SettingsDraft {
  const sentValues = new Map(
    sent.map((change) => [change.setting_key, change.value]),
  );
  const kept: Record<string, SettingValue> = {};
  for (const [settingKey, value] of Object.entries(current)) {
    if (!isSameValue(sentValues.get(settingKey), value))
      kept[settingKey] = value;
  }
  return kept;
}

/**
 * Adds the entries of a save to the ones still unanswered: a new entry
 * replaces an older one for the same setting, the other older ones stay.
 */
export function mergeNotSaved(
  older: NotSaved[],
  added: NotSaved[],
): NotSaved[] {
  const addedKeys = new Set(added.map((entry) => entry.change.setting_key));
  return [
    ...older.filter((entry) => !addedKeys.has(entry.change.setting_key)),
    ...added,
  ];
}

/** The list without the one that names this setting. */
export function dismissNotSaved(
  notSaved: NotSaved[],
  settingKey: string,
): NotSaved[] {
  return notSaved.filter((entry) => entry.change.setting_key !== settingKey);
}
