import type { DeviceForm, DeviceKind, SettingValue } from "@heem/bridge";
import { keysToPinnedAreas, pinnedAreasToKeys } from "@heem/screens";
import {
  COUNTS_WHEN_IDLE,
  DEFAULT_TURN_END_MS,
  INTERRUPTION_KEY,
  type InterruptionTexts,
  interruptionTexts,
  interruptionToWire,
  TURN_END_KEY,
} from "../../turnTaking/turnTaking";
import { CONVERSATION_MODES } from "../features/features";

/**
 * The value of one device setting: a choice, a switch, a number, the keys of
 * the pinned areas by place ("" is a place with nothing picked), or the three
 * interruption numbers.
 */
export type SettingState =
  | string
  | boolean
  | number
  | string[]
  | InterruptionTexts;
export type SettingsState = Record<string, SettingState>;

export type SettingLine = {
  key: string;
  title: string;
  control:
    | "segmented"
    | "select"
    | "switch"
    | "seconds"
    | "time"
    | "pinned_areas"
    | "turn_end"
    | "interruption_numbers";
  options?: { value: string; label: string }[];
  description?: string;
  /** The least and the most that a number of seconds can be. */
  secondsRange?: { min: number; max: number };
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

/** When a person is done talking, and when they talk over an answer. */
const TURN_TAKING: SettingGroup = {
  heading: "Taking turns",
  sentence: COUNTS_WHEN_IDLE,
  lines: [
    {
      key: TURN_END_KEY,
      title: "How long Heem waits when you pause",
      control: "turn_end",
      followsHousehold: true,
      fallback: DEFAULT_TURN_END_MS,
    },
    {
      key: INTERRUPTION_KEY,
      title: "When you talk over an answer",
      control: "interruption_numbers",
      followsHousehold: true,
      fallback: interruptionTexts(undefined),
    },
  ],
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

/** A person's own computer listens on until they turn it off. */
const OWN_COMPUTER_CONVERSATION_MODE: SettingLine = {
  ...OWN_CONVERSATION_MODE,
  description:
    "Continuous: the computer listens on without the wake word until it is quiet, and takes every voice as yours. It works once you have recorded your voice.",
  fallback: "continuous",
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
  TURN_TAKING,
  {
    heading: "Cards and figure",
    lines: [
      {
        key: "card_large_seconds",
        title: "Asked-for cards stay large for",
        control: "seconds",
        secondsRange: { min: 1, max: 300 },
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

/** What the device is, as its own screens name it: "this phone". */
export function formWord(form?: DeviceForm): string {
  return form === "phone"
    ? "phone"
    : form === "desktop"
      ? "computer"
      : "tablet";
}

/** Whether a household device is held in the app: a computer and a web app never are. */
function kioskGroup(form?: DeviceForm): SettingGroup {
  return {
    heading: "Kiosk mode",
    lines: [
      {
        key: "kiosk_mode",
        title: "Kiosk mode",
        control: "switch",
        description: `Switch off: the ${formWord(form)} leaves kiosk mode within seconds.`,
        fallback: true,
      },
    ],
  };
}

/** The four on the bar of a household device, of any form. */
const PINNED_AREAS: SettingGroup = {
  heading: "Pinned areas",
  lines: [
    {
      key: "pinned_areas",
      title: "Shown on its bar",
      control: "pinned_areas",
      fallback: ["assistant", "lists", "timeline", "chat"],
    },
  ],
};

/** A browser has no light sensor. */
function withoutRoomLight(group: SettingGroup): SettingGroup {
  return {
    ...group,
    lines: group.lines.map((line) =>
      line.key === "light_and_dark"
        ? {
            ...line,
            options: line.options?.filter(
              ({ value }) => value !== "room_light",
            ),
          }
        : line,
    ),
  };
}

/**
 * The setting groups of a kind of device. Vibration is only for a phone, a
 * household one too. A device that never said its form counts as a tablet when
 * it is the household's.
 */
export function groupsOf(
  kind: DeviceKind,
  form?: DeviceForm,
  /** The personal device belongs to whoever looks at the page. */
  own = false,
): SettingGroup[] {
  if (kind === "household") {
    return [
      ...HOUSEHOLD_GROUPS.map((group) =>
        form === "phone" && group.heading === "Sound and motion"
          ? { ...group, lines: [VIBRATION, ...group.lines] }
          : form === "web_app"
            ? withoutRoomLight(group)
            : group,
      ),
      PINNED_AREAS,
      ...(form === "desktop" || form === "web_app" ? [] : [kioskGroup(form)]),
    ];
  }
  return [
    {
      heading: "Display",
      lines: form === "phone" ? [VIBRATION, CHAT_TEXT_SIZE] : [CHAT_TEXT_SIZE],
    },
    {
      heading: CONVERSATIONS.heading,
      lines: own
        ? [
            // An admin panel keeps the settings of a computer (decision 2610).
            form === "desktop" || form === "admin_panel"
              ? OWN_COMPUTER_CONVERSATION_MODE
              : OWN_CONVERSATION_MODE,
            CONVERSATION_SILENCE,
          ]
        : [CONVERSATION_SILENCE],
    },
    TURN_TAKING,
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
    if (line.control === "pinned_areas") {
      const keys = pinnedAreasToKeys(found);
      // Four places always, so one that holds nothing can be filled.
      state[line.key] = keys
        ? [0, 1, 2, 3].map((at) => keys[at] ?? "")
        : line.fallback;
      continue;
    }
    if (line.control === "interruption_numbers") {
      state[line.key] = interruptionTexts(found);
      continue;
    }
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
    } else if (isSameState(saved.settings[key], draft.settings[key])) {
      // Stopped following without a new value: the shown value becomes the device's own.
      changed.push({ setting_key: key, value: toWire(draft.settings[key]) });
    }
  }
  return changed;
}

/** Whether two values of a line are the same, a list or the numbers by what they hold. */
export function isSameState(
  one: SettingState | undefined,
  other: SettingState | undefined,
): boolean {
  return JSON.stringify(one) === JSON.stringify(other);
}

/** The value of a line as the server takes it. */
function toWire(value: SettingState): unknown {
  if (Array.isArray(value)) return keysToPinnedAreas(value);
  return typeof value === "object" ? interruptionToWire(value) : value;
}

/** The values that differ from what is saved, to send with `settings.write`. */
export function changedValues(
  saved: SettingsState,
  draft: SettingsState,
): SettingValue[] {
  const differing = Object.keys(draft).filter(
    (key) => !isSameState(saved[key], draft[key]),
  );
  const changed: SettingValue[] = differing
    .filter((key) => !NIGHT_FIELDS.includes(key))
    .map((key) => ({ setting_key: key, value: toWire(draft[key]) }));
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
