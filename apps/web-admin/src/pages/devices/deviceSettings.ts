import type { DeviceForm, DeviceKind, SettingValue } from "@heem/bridge";

/** The value of one device setting: a choice, a switch or a number of seconds. */
export type SettingState = string | boolean | number;
export type SettingsState = Record<string, SettingState>;

export type SettingLine = {
  key: string;
  title: string;
  control: "segmented" | "select" | "switch" | "seconds";
  options?: { value: string; label: string }[];
  description?: string;
  /**
   * Provisional: what the line shows while the server keeps no value for the
   * key. The docs name no default; these follow the mockup.
   */
  fallback: SettingState;
};

export type SettingGroup = {
  heading: string;
  sentence?: string;
  lines: SettingLine[];
};

const CHAT_TEXT_SIZE: SettingLine = {
  key: "chat_text_size",
  title: "Chat text size",
  control: "segmented",
  options: [
    { value: "small", label: "Small" },
    { value: "medium", label: "Medium" },
    { value: "large", label: "Large" },
  ],
  fallback: "medium",
};

/** The device-scope keys of the catalogue the page shows for a household device. */
const HOUSEHOLD_GROUPS: SettingGroup[] = [
  {
    heading: "Display",
    lines: [
      {
        key: "density",
        title: "Density",
        control: "segmented",
        options: [
          { value: "compact", label: "Compact" },
          { value: "roomy", label: "Roomy" },
        ],
        fallback: "roomy",
      },
      {
        key: "light_and_dark",
        title: "Light and dark",
        control: "select",
        options: [
          { value: "follow_device", label: "Follow device" },
          { value: "light", label: "Light" },
          { value: "dark", label: "Dark" },
          { value: "time_of_day", label: "By time" },
          { value: "room_light", label: "By room light" },
        ],
        fallback: "follow_device",
      },
      {
        key: "glass_level",
        title: "Glass",
        control: "segmented",
        options: [
          { value: "clear", label: "Clear" },
          { value: "thicker", label: "Thicker" },
          { value: "solid", label: "Solid" },
        ],
        description:
          "Clear is the glass as designed. Solid follows reduced transparency.",
        fallback: "clear",
      },
      CHAT_TEXT_SIZE,
    ],
  },
  {
    heading: "Sound and motion",
    sentence:
      "Notifications use the other sounds. An alarm or a timer that a person set always rings.",
    lines: [
      {
        key: "conversation_sounds",
        title: "Conversation sounds",
        control: "switch",
        fallback: true,
      },
      {
        key: "other_sounds",
        title: "Other sounds",
        control: "switch",
        fallback: true,
      },
      {
        key: "reduced_motion",
        title: "Reduced motion",
        control: "switch",
        fallback: false,
      },
    ],
  },
  {
    heading: "Cards and figure",
    lines: [
      {
        key: "card_large_seconds",
        title: "Asked-for cards stay large for",
        control: "seconds",
        fallback: 10,
      },
      {
        key: "idle_figure_changes",
        title: "Idle figure changes by itself",
        control: "switch",
        description: "Every 10 to 15 minutes when on.",
        fallback: false,
      },
    ],
  },
];

const VIBRATION: SettingLine = {
  key: "vibration",
  title: "Vibration",
  control: "select",
  options: [
    { value: "on", label: "On" },
    { value: "off_in_conversation", label: "Off in a conversation" },
    { value: "off", label: "Off" },
  ],
  fallback: "on",
};

/**
 * The setting groups of a kind of device. Vibration is only for a phone.
 * Provisional: `devices.record` does not carry the form, so the page passes
 * none yet and a personal device shows only the chat text size.
 */
export function groupsOf(kind: DeviceKind, form?: DeviceForm): SettingGroup[] {
  if (kind === "household") return HOUSEHOLD_GROUPS;
  return [
    {
      heading: "Display",
      lines: form === "phone" ? [VIBRATION, CHAT_TEXT_SIZE] : [CHAT_TEXT_SIZE],
    },
  ];
}

/** Every key of the groups. */
export function keysOf(groups: SettingGroup[]): string[] {
  return groups.flatMap((group) => group.lines.map((line) => line.key));
}

/** The state from what the server sent. A missing or mistyped value keeps the fallback. */
export function stateOf(
  groups: SettingGroup[],
  values: SettingValue[],
): SettingsState {
  const state: SettingsState = {};
  for (const line of groups.flatMap((group) => group.lines)) {
    const sent = values.find((one) => one.setting_key === line.key)?.value;
    state[line.key] =
      typeof sent === typeof line.fallback
        ? (sent as SettingState)
        : line.fallback;
  }
  return state;
}

/** The values that differ from what is saved, to send with `settings.write`. */
export function changedValues(
  saved: SettingsState,
  draft: SettingsState,
): SettingValue[] {
  return Object.keys(draft)
    .filter((key) => saved[key] !== draft[key])
    .map((key) => ({ setting_key: key, value: draft[key] }));
}
