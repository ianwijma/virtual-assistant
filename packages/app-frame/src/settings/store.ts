// The settings of this device, and the store they are saved in.
// The real store is bridgeSettingsStore (bridgeStore.ts); the fake below is
// for tests and development. The shapes of a change, a refusal and an
// outcome follow SettingWrite, RefusedSetting and SaveOutcome in
// apps/server/src/settings/service.rs.

import {
  ArrowDown,
  Bell,
  ChatCircle,
  Command,
  House,
  type Icon,
  IdentificationCard,
  Info,
  Microphone,
  Palette,
  Sparkle,
  SpeakerHigh,
  Warning,
} from "@heem/assets/icons";
import type { OwnColours } from "@heem/screens";
import { accentName, builtInAccents } from "@heem/ui";

/** An accent of one's own colours, the one setting that is more than a word. */
export type OwnAccent = { kind: "own_accent"; colours: OwnColours };

/** Some of the household's devices, by id, in a fixed order. */
export type DeviceList = { kind: "device_list"; device_ids: string[] };

/** A list of devices, always in the same order, so two can be compared. */
export function deviceList(deviceIds: Iterable<string>): DeviceList {
  return { kind: "device_list", device_ids: [...new Set(deviceIds)].sort() };
}

/**
 * The switches that differ between two lists, set the same way on a third. Every
 * other device stays as it is there, so none comes on that nobody touched.
 */
export function switchesAgain(
  from: DeviceList,
  to: DeviceList,
  onto: DeviceList,
): DeviceList {
  const before = new Set(from.device_ids);
  const after = new Set(to.device_ids);
  return deviceList([
    ...onto.device_ids.filter((id) => after.has(id) || !before.has(id)),
    ...to.device_ids.filter((id) => !before.has(id)),
  ]);
}

/**
 * A setting's value: a switch is a boolean, a choice is the word chosen. The
 * accent may also be own colours, and one setting is a list of devices.
 */
export type SettingValue = boolean | string | OwnAccent | DeviceList;

/** The ids in a list of devices; none for a value that is no list. */
export function idsOf(value: SettingValue | undefined): string[] {
  return typeof value === "object" && value.kind === "device_list"
    ? value.device_ids
    : [];
}

/**
 * The household devices that may show and say the text of this person's
 * notifications. The one setting here that is the person's, not the device's.
 */
export const sayMoreSetting = "household_devices_that_say_more";

/** A value as it is saved, with the version the server holds. */
export type SavedSetting = {
  setting_key: string;
  value: SettingValue;
  /** Absent for a setting never written: it shows its default. */
  version?: number;
};

/** One setting to save. */
export type SettingChange = {
  /** The id of the change, so a resend is recognised. */
  change: string;
  setting_key: string;
  value: SettingValue;
  /** The version the client saw. Absent when it saw no value. */
  based_on?: number;
};

/** A change that was refused because the setting is newer than it was based on. */
export type RefusedSetting = {
  /** The id of the change that was refused. */
  change: string;
  /** What is left of it to choose, when that is not all that was sent. */
  yours?: SettingValue;
  /** What the setting is now. Absent when it has no value. */
  current?: SettingValue;
  /** The version now. */
  version: number;
};

/**
 * A change that was stored. The server returns the position the change got;
 * the client needs the new version and the stored value, so it carries them.
 */
export type AppliedSetting = {
  change: string;
  setting_key: string;
  value: SettingValue;
  /** Absent for a change still waiting to be sent, on a setting never written. */
  version?: number;
};

/** What happened to a batch. Each change is judged on its own. */
export type SaveOutcome = {
  applied: AppliedSetting[];
  refused: RefusedSetting[];
  /** The ids of the changes the person may not make. */
  denied: string[];
  /** The ids of the changes not sent, or not answered: they stay in the draft. */
  unsent?: string[];
  /** The keys of the settings kept on this device, sent when the server can be reached. */
  waiting?: string[];
};

/** Kept changes the server has since settled: a fresh snapshot, and what was not accepted. */
export type SettledSettings = {
  saved: SavedSetting[];
  /** Keys still kept on the device. */
  waiting: string[];
  refused: { change: SettingChange; current?: SettingValue; version: number }[];
  denied: SettingChange[];
};

export interface SettingsStore {
  load(): Promise<SavedSetting[]>;
  save(changes: SettingChange[]): Promise<SaveOutcome>;
  /** Keys of the settings kept on the device, as of the last load. */
  waiting?(): string[];
  /** Called when changes kept on the device are settled. Returns a stop function. */
  onSettled?(listener: (settled: SettledSettings) => void): () => void;
  /**
   * The person dismissed the refused change of this setting here. The device
   * keeps it for the Overview too, where it then goes as well.
   */
  dismissRefused?(settingKey: string): void;
}

/** How a setting is shown: a toggle, or a segmented choice. */
export type SettingDefinition = {
  setting_key: string;
  label: string;
  description: string;
  group_id: string;
  choices?: { value: string; label: string }[];
  /** Show the choices as a menu (the Select) instead of a segmented choice. */
  menu?: boolean;
  /** What it starts as, from docs/design/technical/server/settings.md. */
  starts_as: SettingValue;
};

export type SettingsGroupDefinition = {
  group_id: string;
  label: string;
  /** Before its name in the side bar of the settings window. */
  icon: Icon;
};

// General, Voice and Account hold settings outside this package (device name,
// hotkey, microphone, ...), so only the two groups of these settings are here.
export const settingsGroups: SettingsGroupDefinition[] = [
  { group_id: "look", label: "Look", icon: Palette },
  // Desktop only, with a page of its own (ShortcutsPage), no definitions.
  { group_id: "shortcuts", label: "Shortcuts", icon: Command },
  // Desktop only, with a page of its own (AssistantWindowPage), no definitions.
  { group_id: "assistant_window", label: "Assistant window", icon: Sparkle },
  // The Voice group has a page of its own (ListeningPage), no definitions.
  { group_id: "voice", label: "Voice", icon: Microphone },
  { group_id: "sound", label: "Sound", icon: SpeakerHigh },
  // Desktop only, with rows of its own (CardTextSettings), no definitions.
  { group_id: "notifications", label: "Notifications", icon: Bell },
  // Shown to a person, where the household has devices of its own.
  { group_id: "household_devices", label: "Household devices", icon: House },
  // Shown to a person, with one row of its own (AboutYouRow), no definitions.
  { group_id: "about_you", label: "About you", icon: IdentificationCard },
  // The Feedback group has rows of its own (FeedbackSettings), no definitions.
  { group_id: "feedback", label: "Feedback", icon: ChatCircle },
  // Desktop only, with rows of its own (UpdateRows), no definitions.
  { group_id: "updates", label: "Updates", icon: ArrowDown },
  // The About group is its own page (the Licences screen), no definitions.
  { group_id: "about", label: "About", icon: Info },
  // Dangerous actions act at once, no definitions; always the last group.
  { group_id: "danger", label: "Dangerous actions", icon: Warning },
];

/** The page Listening of a web app, where the id of a group is asked for or told. */
export const listeningPageId = "voice/listening";

/** The word for "no accent of its own" in the draft; on the wire it is null. */
export const followHousehold = "follow_household";

/** The word for "the last one picked" in the draft; on the wire it is null. */
export const lastPicked = "last_picked";

/** The two settings that name an assistant: their choices grow with the assistants. */
export const assistantSettings = [
  "starting_assistant_id",
  "push_to_talk_assistant_id",
];

const lastPickedChoice = { value: lastPicked, label: "Last one picked" };

/**
 * The definition with the assistants of this device added to its choices. A
 * chosen one that is no longer here stays in the list, so the row says so.
 */
export function withAssistants(
  definition: SettingDefinition,
  assistants: { assistantId: string; name: string }[],
  value?: SettingValue,
): SettingDefinition {
  if (!assistantSettings.includes(definition.setting_key)) return definition;
  const choices = [
    lastPickedChoice,
    ...assistants.map((entry) => ({
      value: entry.assistantId,
      label: entry.name,
    })),
  ];
  if (
    typeof value === "string" &&
    !choices.some((choice) => choice.value === value)
  )
    choices.push({ value, label: "Not on this device" });
  return { ...definition, choices };
}

/** The desktop settings of the device table in settings.md. */
export const settingDefinitions: SettingDefinition[] = [
  {
    // The view shows a switch per device (HouseholdDevicesRows).
    setting_key: sayMoreSetting,
    label: "Household devices",
    description:
      "Which ones may show and say your notifications in full. Only you can change this.",
    group_id: "household_devices",
    starts_as: deviceList([]),
  },
  {
    // A row of the Listening page (the desktop), with several assistants.
    setting_key: "push_to_talk_assistant_id",
    label: "Talks to",
    description: "The assistant that hears you when you hold the key.",
    group_id: "voice",
    choices: [lastPickedChoice],
    menu: true,
    starts_as: lastPicked,
  },
  {
    // The view shows this one as a row that opens a page (DeviceAccentPage).
    setting_key: "accent",
    label: "Accent",
    description: "The colours of this device.",
    group_id: "look",
    choices: [
      { value: followHousehold, label: "Follow the household" },
      ...builtInAccents.map((accent) => ({
        value: accent,
        label: accentName(accent),
      })),
    ],
    starts_as: followHousehold,
  },
  {
    setting_key: "light_and_dark",
    label: "Light and dark",
    description: "Follow the device, or always light or dark.",
    group_id: "look",
    choices: [
      { value: "follow_device", label: "Follow device" },
      { value: "light", label: "Light" },
      { value: "dark", label: "Dark" },
    ],
    starts_as: "follow_device",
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
    // A desktop only (desktopOnlySettings).
    setting_key: "clipboard_arrival_sound",
    label: "Sound of a sent item",
    description:
      "When another device sends you a clipboard item. Needs Other sounds.",
    group_id: "sound",
    starts_as: true,
  },
  {
    // A desktop only (desktopOnlySettings).
    setting_key: "timer_card_click",
    label: "Click on a ringing timer",
    description: "What a click on its card does.",
    group_id: "sound",
    choices: [
      { value: "stop", label: "Stop it" },
      { value: "open_timers", label: "Open Timers" },
    ],
    starts_as: "stop",
  },
  {
    // A phone only: the view hides this row unless `showVibration` is set.
    // The three words are those of the admin panel (deviceSettings.ts).
    setting_key: "vibration",
    label: "Vibration",
    description:
      "When a notification arrives or an assistant starts to listen.",
    group_id: "sound",
    choices: [
      { value: "on", label: "On" },
      { value: "off_in_conversation", label: "Off in a conversation" },
      { value: "off", label: "Off" },
    ],
    menu: true,
    starts_as: "off",
  },
  {
    setting_key: "reduced_motion",
    label: "Reduced motion",
    description: "Less movement on this device.",
    group_id: "look",
    starts_as: false,
  },
  {
    setting_key: "chat_text_size",
    label: "Chat text size",
    description: "The size of the words in a conversation.",
    group_id: "look",
    choices: [
      { value: "small", label: "Small" },
      { value: "medium", label: "Medium" },
      { value: "large", label: "Large" },
    ],
    starts_as: "medium",
  },
  {
    // Shown when the device has several assistants.
    setting_key: "starting_assistant_id",
    label: "Assistant at start",
    description: "The assistant the app starts with.",
    group_id: "look",
    choices: [lastPickedChoice],
    menu: true,
    starts_as: lastPicked,
  },
  {
    // The phone only: the view hides this row unless `showOpeningScreen` is set.
    // The words are the names the tab bar shows (screenAreas in @heem/screens).
    setting_key: "opening_screen",
    label: "Opens on",
    description: "The screen the app opens on.",
    group_id: "look",
    choices: [
      { value: "overview", label: "Overview" },
      { value: "assistant", label: "Assistant" },
      { value: "timeline", label: "Timeline" },
      { value: "chat", label: "Chat" },
    ],
    starts_as: "overview",
  },
];

/** The settings of something only a desktop has: the view hides them on a phone. */
export const desktopOnlySettings: ReadonlySet<string> = new Set([
  "see_through_launcher",
  "clipboard_arrival_sound",
  "timer_card_click",
]);

export function startingSettings(): SavedSetting[] {
  return settingDefinitions.map((definition) => ({
    setting_key: definition.setting_key,
    value: definition.starts_as,
    version: 1,
  }));
}

/** The defaults with no version, and over them the values that were written. */
export function overlayOnDefaults(written: SavedSetting[]): SavedSetting[] {
  const byKey = new Map(
    written.map((setting) => [setting.setting_key, setting]),
  );
  return settingDefinitions.map(
    (definition) =>
      byKey.get(definition.setting_key) ?? {
        setting_key: definition.setting_key,
        value: definition.starts_as,
      },
  );
}

/**
 * A store in memory. A change whose `based_on` is not the stored version is
 * refused, with the current value. The rest are applied and bump the version.
 * No change is ever denied here: the fake has no rules for who may change
 * what. `setBehindTheBack` plays another device changing a setting.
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
      const outcome: SaveOutcome = { applied: [], refused: [], denied: [] };
      for (const change of changes) {
        const current = stored.get(change.setting_key);
        if (change.based_on !== current?.version) {
          outcome.refused.push({
            change: change.change,
            current: current?.value,
            version: current?.version ?? 0,
          });
          continue;
        }
        const saved = {
          setting_key: change.setting_key,
          value: change.value,
          version: (current?.version ?? 0) + 1,
        };
        stored.set(change.setting_key, saved);
        outcome.applied.push({ change: change.change, ...saved });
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
