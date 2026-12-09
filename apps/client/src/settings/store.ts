// The settings of this device, and the store they are saved in.
// There is no settings message in the bridge yet: the view is built against
// this store and the fake below. Names mirror apps/server/src/settings/service.rs.

/** A setting's value: a switch is a boolean, a choice is the word chosen. */
export type SettingValue = boolean | string;

/** A value as it is saved, with the version the server holds. */
export type SavedSetting = {
  setting_key: string;
  value: SettingValue;
  version: number;
};

/** One setting to save, with the version the client saw. */
export type SettingChange = {
  setting_key: string;
  value: SettingValue;
  based_on_version: number;
};

/** A change that was refused because the setting is newer than it was based on. */
export type RefusedSetting = {
  change: SettingChange;
  /** What the setting is now. */
  current: SavedSetting;
};

/** What happened to a batch. Each change is judged on its own. */
export type SaveOutcome = {
  applied: SavedSetting[];
  refused: RefusedSetting[];
};

export interface SettingsStore {
  load(): Promise<SavedSetting[]>;
  save(changes: SettingChange[]): Promise<SaveOutcome>;
}

/** How a setting is shown: a toggle, or a segmented choice. */
export type SettingDefinition = {
  setting_key: string;
  label: string;
  description: string;
  group_id: string;
  choices?: { value: string; label: string }[];
  /** What it starts as, from docs/design/technical/server/settings.md. */
  starts_as: SettingValue;
};

export type SettingsGroupDefinition = { group_id: string; label: string };

// QUESTION: the grouping (Look, Sound, Motion) is not in the docs.
// Suggested answer: keep it for now and let the visual design name the groups.
export const settingsGroups: SettingsGroupDefinition[] = [
  { group_id: "look", label: "Look" },
  { group_id: "sound", label: "Sound" },
  { group_id: "motion", label: "Motion and text" },
];

/** The desktop settings of the device table in settings.md. */
export const settingDefinitions: SettingDefinition[] = [
  {
    setting_key: "light_and_dark",
    label: "Light and dark",
    description: "Follow the device, or always light or dark.",
    group_id: "look",
    choices: [
      { value: "device", label: "Follow device" },
      { value: "light", label: "Light" },
      { value: "dark", label: "Dark" },
    ],
    starts_as: "device",
  },
  {
    setting_key: "density",
    label: "Density",
    description: "How much room a line takes.",
    group_id: "look",
    choices: [
      { value: "compact", label: "Compact" },
      { value: "roomy", label: "Roomy" },
    ],
    starts_as: "compact",
  },
  {
    setting_key: "glass_level",
    label: "Glass level",
    description: "How clear the glass is.",
    group_id: "look",
    choices: [
      { value: "clear", label: "Clear" },
      { value: "thicker", label: "Thicker" },
      { value: "solid", label: "Solid" },
    ],
    starts_as: "clear",
  },
  {
    setting_key: "see_through_launcher",
    label: "See-through launcher",
    description: "For a desktop that cannot blur what is behind the launcher.",
    group_id: "look",
    starts_as: false,
  },
  {
    setting_key: "conversation_sounds",
    label: "Sounds of a conversation",
    description: "Such as the tone when an assistant starts to listen.",
    group_id: "sound",
    starts_as: false,
  },
  {
    setting_key: "other_sounds",
    label: "Other sounds",
    description: "Such as a notification. A timer or alarm always rings.",
    group_id: "sound",
    starts_as: true,
  },
  {
    setting_key: "reduced_motion",
    label: "Reduced motion",
    description: "Less movement on this device.",
    group_id: "motion",
    starts_as: false,
  },
  {
    setting_key: "chat_text_size",
    label: "Chat text size",
    description: "The size of the words in a conversation.",
    group_id: "motion",
    choices: [
      { value: "small", label: "Small" },
      { value: "medium", label: "Medium" },
      { value: "large", label: "Large" },
    ],
    starts_as: "medium",
  },
];

export function startingSettings(): SavedSetting[] {
  return settingDefinitions.map((definition) => ({
    setting_key: definition.setting_key,
    value: definition.starts_as,
    version: 1,
  }));
}

/**
 * A store in memory. A change whose `based_on_version` is not the stored
 * version is refused, with the current value. The rest are applied and bump
 * the version. `setBehindTheBack` plays another device changing a setting.
 */
export function fakeSettingsStore(
  initial: SavedSetting[] = startingSettings(),
): SettingsStore & {
  setBehindTheBack(settingKey: string, value: SettingValue): void;
} {
  const stored = new Map(initial.map((saved) => [saved.setting_key, saved]));
  return {
    async load() {
      return [...stored.values()].map((saved) => ({ ...saved }));
    },
    async save(changes) {
      const outcome: SaveOutcome = { applied: [], refused: [] };
      for (const change of changes) {
        const current = stored.get(change.setting_key);
        const version = current?.version ?? 0;
        if (change.based_on_version !== version) {
          if (current)
            outcome.refused.push({ change, current: { ...current } });
          continue;
        }
        const saved = {
          setting_key: change.setting_key,
          value: change.value,
          version: version + 1,
        };
        stored.set(change.setting_key, saved);
        outcome.applied.push({ ...saved });
      }
      return outcome;
    },
    setBehindTheBack(settingKey, value) {
      const current = stored.get(settingKey);
      stored.set(settingKey, {
        setting_key: settingKey,
        value,
        version: (current?.version ?? 0) + 1,
      });
    },
  };
}
