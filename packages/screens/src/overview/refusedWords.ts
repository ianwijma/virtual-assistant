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
  /** The value that stands. Absent when there is none to show. */
  stands?: string;
  /** Why it was refused, when no value that stands is shown. */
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

/** The parts of a timer, each in words. An absent part is left out. */
function timerParts(
  timer: DeviceTimerValue,
  now: number,
): Partial<Record<keyof DeviceTimerValue, string>> {
  const parts: Partial<Record<keyof DeviceTimerValue, string>> = {};
  if (timer.label !== undefined) parts.label = timer.label || "No name";
  if (timer.duration_ms !== undefined)
    parts.duration_ms = remainingText(timer.duration_ms);
  if (timer.minute_of_day !== undefined)
    parts.minute_of_day = clockWords(timer.minute_of_day);
  const day = timer.due_date && dateFromText(timer.due_date);
  if (day) parts.due_date = dayText(day.getTime(), now);
  if (timer.repeat_days !== undefined)
    parts.repeat_days = repeatText(timer.repeat_days) || "Does not repeat";
  return parts;
}

/**
 * Both timers in words. The parts that are the same on both sides are left out:
 * an edit of an alarm also carries what it did not change.
 */
function timerWords(
  yours: DeviceTimerValue,
  stands: DeviceTimerValue | undefined,
  now: number,
): [string, string] {
  const mine = timerParts(yours, now);
  const theirs = timerParts(stands ?? {}, now);
  const keys = Object.keys({ ...mine, ...theirs }) as (keyof typeof mine)[];
  const differing = keys.filter((key) => mine[key] !== theirs[key]);
  const shown = stands && differing.length > 0 ? differing : keys;
  const words = (parts: typeof mine) =>
    shown.flatMap((key) => parts[key] ?? []).join(" · ") || "None";
  return [words(mine), words(theirs)];
}

function plainWords(value: DeviceChangeValue): string {
  if (value.type === "text") return value.text;
  if (value.type === "list_kind")
    return value.list_kind === "note" ? "Note" : "Checklist";
  return "Removed";
}

/** The words of a refused change's card. */
export function refusedWords(
  change: DeviceRefusedChange,
  now: number,
  settingWords?: SettingWords,
): RefusedWords {
  const { yours, stands, record_kind } = change;
  const setting = (value: DeviceChangeValue | undefined) =>
    value?.type === "setting" && change.setting_key !== undefined
      ? settingWords?.(change.setting_key, value.setting_value)
      : undefined;
  const reason =
    change.refusal === "not_allowed"
      ? notAllowed[record_kind]
      : "This can no longer be changed.";
  const recordName =
    change.record_name ?? setting(yours)?.name ?? unnamed[record_kind];
  let words: [string, string];
  if (yours.type === "setting") {
    words = [
      setting(yours)?.value ?? "Your choice",
      setting(stands)?.value ?? "Another choice",
    ];
  } else if (yours.type === "timer") {
    words = timerWords(
      yours.timer,
      stands?.type === "timer" ? stands.timer : undefined,
      now,
    );
    if (stands?.type === "removed") words[1] = plainWords(stands);
  } else {
    words = [plainWords(yours), ""];
    if (stands?.type === "timer")
      words[1] = timerWords(stands.timer, undefined, now)[0];
    else if (stands) words[1] = plainWords(stands);
  }
  return {
    recordName,
    yours: words[0],
    ...(stands ? { stands: words[1] } : {}),
    reason,
  };
}
