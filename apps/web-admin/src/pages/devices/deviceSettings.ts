import type { DeviceForm, DeviceKind, SettingValue } from "@heem/bridge";
import { CONVERSATION_MODES } from "../features/features";

/** The value of one device setting: a choice, a switch or a number of seconds. */
export type SettingState = string | boolean | number;
export type SettingsState = Record<string, SettingState>;

export type SettingLine = {
  key: string;
  title: string;
  control: "segmented" | "select" | "switch" | "seconds" | "time";
  options?: { value: string; label: string }[];
  description?: string;
  /** The line shows only while another line has this value. */
  onlyWhen?: { key: string; value: SettingState };
  /** The household has this setting too: a device with no value of its own follows it. */
  followsHousehold?: boolean;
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

/** How a spoken conversation goes on and ends: any device can be spoken to. */
const CONVERSATION_SILENCE: SettingLine = {
  key: "conversation_silence_seconds",
  title: "Closes after a silence of",
  control: "seconds",
  followsHousehold: true,
  fallback: 30,
};

const CONVERSATIONS: SettingGroup = {
  heading: "Spoken conversations",
  lines: [
    {
      key: "conversation_mode",
      title: "After an answer",
      control: "segmented",
      options: CONVERSATION_MODES,
      followsHousehold: true,
      description:
        "Continuous: the device listens on, and anyone can speak without the wake word.",
      fallback: "assistant_decides",
    },
    CONVERSATION_SILENCE,
  ],
};

/** On a personal device only its owner chooses this, and it never follows the household. */
const OWN_CONVERSATION_MODE: SettingLine = {
  key: "conversation_mode",
  title: "After an answer",
  control: "segmented",
  options: CONVERSATION_MODES,
  description:
    "Continuous: the device listens on without the wake word, and checks that it is your voice. It works once you have recorded your voice.",
  fallback: "assistant_decides",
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
        key: "night_starts_at",
        title: "Dark from",
        control: "time",
        onlyWhen: { key: "light_and_dark", value: "time_of_day" },
        fallback: "21:00",
      },
      {
        key: "night_ends_at",
        title: "Light from",
        control: "time",
        onlyWhen: { key: "light_and_dark", value: "time_of_day" },
        fallback: "07:00",
      },
      {
        key: "night_screen",
        title: "Night screen",
        control: "segmented",
        options: [
          { value: "clock", label: "Clock" },
          { value: "figure_asleep", label: "Figure asleep" },
        ],
        fallback: "clock",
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
        fallback: false,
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
  CONVERSATIONS,
  {
    heading: "Cards and figure",
    lines: [
      {
        key: "card_large_seconds",
        title: "Asked-for cards stay large for",
        control: "seconds",
        followsHousehold: true,
        fallback: 10,
      },
      {
        key: "idle_figure_changes",
        title: "Idle figure changes by itself",
        control: "switch",
        followsHousehold: true,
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
  fallback: "off",
};

/**
 * The setting groups of a kind of device. Vibration is only for a phone.
 * Provisional: `devices.record` does not carry the form, so the page passes
 * none yet and a personal device shows no vibration.
 */
export function groupsOf(
  kind: DeviceKind,
  form?: DeviceForm,
  /** The personal device belongs to whoever looks at the page. */
  own = false,
): SettingGroup[] {
  if (kind === "household") return HOUSEHOLD_GROUPS;
  return [
    {
      heading: "Display",
      lines: form === "phone" ? [VIBRATION, CHAT_TEXT_SIZE] : [CHAT_TEXT_SIZE],
    },
    {
      heading: CONVERSATIONS.heading,
      lines: own
        ? [OWN_CONVERSATION_MODE, CONVERSATION_SILENCE]
        : [CONVERSATION_SILENCE],
    },
  ];
}

/**
 * The night screen and its two hours are one server setting, `night_screen`,
 * an object of three fields. The page keeps each field as a line of its own.
 */
const NIGHT_FIELDS = ["night_screen", "night_starts_at", "night_ends_at"];

/** The key the server knows a line by. */
export function wireKey(key: string): string {
  return NIGHT_FIELDS.includes(key) ? "night_screen" : key;
}

/** Every key of the groups, as the server knows it. */
export function keysOf(groups: SettingGroup[]): string[] {
  return [
    ...new Set(
      groups.flatMap((group) => group.lines.map((line) => wireKey(line.key))),
    ),
  ];
}

/** The state from what the server sent. A missing or mistyped value keeps the fallback. */
export function stateOf(
  groups: SettingGroup[],
  values: SettingValue[],
): SettingsState {
  const state: SettingsState = {};
  for (const line of groups.flatMap((group) => group.lines)) {
    const found = values.find(
      (one) => one.setting_key === wireKey(line.key),
    )?.value;
    const sent =
      wireKey(line.key) !== line.key &&
      typeof found === "object" &&
      found !== null
        ? (found as Record<string, unknown>)[line.key]
        : found;
    state[line.key] =
      typeof sent === typeof line.fallback
        ? (sent as SettingState)
        : line.fallback;
  }
  return state;
}

/** Which following lines have a value of their own on the device, by line key. */
export type Following = Record<string, boolean>;

/**
 * The state the page shows and which following lines follow the household.
 * A line with no value of its own on the device shows the household's value.
 */
export function stateWithHousehold(
  groups: SettingGroup[],
  own: SettingValue[],
  household: SettingValue[],
): {
  settings: SettingsState;
  following: Following;
  /** What the household has, for the lines that can follow it. */
  household: SettingsState;
} {
  const ownState = stateOf(groups, own);
  const householdState = stateOf(groups, household);
  const following: Following = {};
  for (const line of groups.flatMap((group) => group.lines)) {
    if (!line.followsHousehold) continue;
    const hasOwn = own.some(
      (one) =>
        one.setting_key === line.key &&
        typeof one.value === typeof line.fallback,
    );
    following[line.key] = !hasOwn;
    if (!hasOwn) ownState[line.key] = householdState[line.key];
  }
  return { settings: ownState, following, household: householdState };
}

/**
 * The values to send: what changed, plus `null` for a line that now follows the
 * household again, and the shown value for a line that stops following it.
 */
export function changedWithFollowing(
  saved: { settings: SettingsState; following: Following },
  draft: { settings: SettingsState; following: Following },
): SettingValue[] {
  const changed = changedValues(saved.settings, draft.settings).filter(
    (one) => !draft.following[one.setting_key],
  );
  for (const key of Object.keys(draft.following)) {
    if (draft.following[key] === saved.following[key]) continue;
    if (draft.following[key]) {
      changed.push({ setting_key: key, value: null });
    } else if (saved.settings[key] === draft.settings[key]) {
      // Stopped following without a new value: the shown value becomes the device's own.
      changed.push({ setting_key: key, value: draft.settings[key] });
    }
  }
  return changed;
}

/** The values that differ from what is saved, to send with `settings.write`. */
export function changedValues(
  saved: SettingsState,
  draft: SettingsState,
): SettingValue[] {
  const differing = Object.keys(draft).filter(
    (key) => saved[key] !== draft[key],
  );
  const changed: SettingValue[] = differing
    .filter((key) => !NIGHT_FIELDS.includes(key))
    .map((key) => ({ setting_key: key, value: draft[key] }));
  // All three fields go together, so one changed field does not blank the others.
  // Night screen is also the server's own key for the group, so it is a field here too.
  if (differing.some((key) => NIGHT_FIELDS.includes(key))) {
    changed.push({
      setting_key: "night_screen",
      value: Object.fromEntries(NIGHT_FIELDS.map((key) => [key, draft[key]])),
    });
  }
  return changed;
}
