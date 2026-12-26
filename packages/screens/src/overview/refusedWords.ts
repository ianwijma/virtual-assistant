import type {
  DeviceChangeValue,
  DeviceRefusedChange,
  DeviceTimerValue,
} from "@heem/bridge";
import {
  dateFromText,
  dayText,
  remainingText,
  repeatText,
} from "../../layouts/timersData";
import { clockWords } from "../timers/clock";

/** The name of a setting and one of its values, in words. */
export type SettingWords = (
  settingKey: string,
  value: unknown,
) => { name: string; value: string } | undefined;

/** What a refused change says on its card. */
export type RefusedWords = {
  recordName: string;
  yours: string;
  /** The value that stands. Absent when there is no choice to make. */
  stands?: string;
  /** Why it was refused, when there is no choice to make. */
  reason: string;
};

const unnamed = {
  list: "A list",
  list_item: "An item",
  timer: "A timer",
  setting: "A setting",
} as const;

const notAllowed = {
  list: "You may no longer change this list.",
  list_item: "You may no longer change this list.",
  timer: "You may no longer change this timer.",
  setting: "You may not change this setting.",
} as const;

/** The parts of a value in words, by name. An absent part is left out. */
type Parts = Record<string, string>;

function timerParts(timer: DeviceTimerValue, now: number): Parts {
  const parts: Parts = {};
  if (timer.label !== undefined) parts.label = timer.label || "No name";
  if (timer.duration_ms !== undefined)
    parts.duration = remainingText(timer.duration_ms);
  if (timer.minute_of_day !== undefined)
    parts.clock = clockWords(timer.minute_of_day);
  const day = timer.due_date && dateFromText(timer.due_date);
  if (day) parts.day = dayText(day.getTime(), now);
  if (timer.repeat_days !== undefined)
    parts.repeat = repeatText(timer.repeat_days) || "Does not repeat";
  return parts;
}

function partsOf(
  value: DeviceChangeValue,
  now: number,
  setting: (value: unknown) => string,
): Parts {
  switch (value.type) {
    case "text":
      return { text: value.text };
    case "list": {
      const parts: Parts = {};
      if (value.list_name !== undefined) parts.name = value.list_name;
      if (value.list_kind !== undefined)
        parts.kind = value.list_kind === "note" ? "Note" : "Checklist";
      return parts;
    }
    case "timer":
      return timerParts(value.timer, now);
    case "setting":
      return { value: setting(value.setting_value) };
    case "removed":
      return { removed: "Removed" };
  }
}

const inWords = (parts: Parts) => Object.values(parts).join(" · ") || "None";

/** The words of a refused change's card. */
export function refusedWords(
  change: DeviceRefusedChange,
  now: number,
  settingWords?: SettingWords,
): RefusedWords {
  const { yours, stands, record_kind } = change;
  const setting = (value: unknown) =>
    change.setting_key === undefined
      ? undefined
      : settingWords?.(change.setting_key, value);
  const name =
    change.record_name ??
    (yours.type === "setting" ? setting(yours.setting_value)?.name : undefined);
  const mine = partsOf(
    yours,
    now,
    (value) => setting(value)?.value ?? "Your choice",
  );
  const words = {
    recordName: name ?? unnamed[record_kind],
    yours: inWords(mine),
  };
  if (stands === undefined || !change.can_use_mine) {
    let reason = "This can no longer be changed.";
    if (change.refusal === "not_allowed") reason = notAllowed[record_kind];
    else if (record_kind === "list_item" && stands?.type === "removed")
      reason = "This list is gone.";
    return { ...words, reason };
  }
  return {
    ...words,
    stands: inWords(
      partsOf(
        stands,
        now,
        (value) => setting(value)?.value ?? "Another choice",
      ),
    ),
    reason: "",
  };
}
