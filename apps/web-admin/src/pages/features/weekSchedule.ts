import type { Weekday } from "@heem/bridge";

// Windows of the week, for quiet hours and for when a routing rule holds.

/** A span of the day on some days of the week. */
export type WeekWindow = {
  /** Its name in the draft: what it held when it was read, or `new-1`. */
  windowKey: string;
  /** The days it starts on, in week order. */
  weekdays: Weekday[];
  startMinute: number;
  /** Not after the start: it runs past midnight. The same: 24 hours. */
  endMinute: number;
};

/** A window as the server stores it. */
export type ServerWindow = {
  weekdays: Weekday[];
  start_minute: number;
  end_minute: number;
};

export const DAY_MINUTES = 1440;

export const WEEK: { day: Weekday; letter: string; name: string }[] = [
  { day: "monday", letter: "M", name: "Monday" },
  { day: "tuesday", letter: "T", name: "Tuesday" },
  { day: "wednesday", letter: "W", name: "Wednesday" },
  { day: "thursday", letter: "T", name: "Thursday" },
  { day: "friday", letter: "F", name: "Friday" },
  { day: "saturday", letter: "S", name: "Saturday" },
  { day: "sunday", letter: "S", name: "Sunday" },
];

/** Days in week order, each once. */
export function inWeekOrder(days: readonly Weekday[]): Weekday[] {
  return WEEK.map((one) => one.day).filter((day) => days.includes(day));
}

/** Minutes since midnight as "HH:MM". */
export function timeOfMinute(minute: number): string {
  const wrapped = ((minute % DAY_MINUTES) + DAY_MINUTES) % DAY_MINUTES;
  const hours = String(Math.floor(wrapped / 60)).padStart(2, "0");
  return `${hours}:${String(wrapped % 60).padStart(2, "0")}`;
}

export function minuteOfTime(time: string): number {
  const [hours = "0", minutes = "0"] = time.split(":");
  return (Number(hours) * 60 + Number(minutes)) % DAY_MINUTES;
}

/** What a window holds, as text: the same for two windows that say the same. */
export function windowContent(window: Omit<WeekWindow, "windowKey">): string {
  return `${inWeekOrder(window.weekdays).join("+")}@${window.startMinute}-${window.endMinute}`;
}

/**
 * The windows of a schedule as the page holds them. One that says the same as
 * a window of `known` keeps its key, so the page still knows it after a save.
 */
export function windowsFromServer(
  windows: readonly ServerWindow[],
  known: readonly WeekWindow[] = [],
): WeekWindow[] {
  const taken = new Set(known.map((one) => one.windowKey));
  return windows.map((one) => {
    const window = {
      weekdays: inWeekOrder(one.weekdays),
      startMinute: one.start_minute,
      endMinute: one.end_minute,
    };
    const content = windowContent(window);
    const kept = known.find((other) => windowContent(other) === content);
    if (kept) return { windowKey: kept.windowKey, ...window };
    let windowKey = content;
    while (taken.has(windowKey)) windowKey += "+";
    taken.add(windowKey);
    return { windowKey, ...window };
  });
}

/** How long a window lasts, in minutes. */
function lengthOf(window: { startMinute: number; endMinute: number }): number {
  return (
    (window.endMinute - window.startMinute + DAY_MINUTES) % DAY_MINUTES ||
    DAY_MINUTES
  );
}

/**
 * The windows as the server takes them. It refuses two that start at the same
 * minute of one day: there the longest is kept, which holds the same hours.
 */
export function windowsForServer(
  windows: readonly WeekWindow[],
): ServerWindow[] {
  const kept: ServerWindow[] = [];
  const longestFirst = [...windows].sort(
    (first, second) => lengthOf(second) - lengthOf(first),
  );
  const shadowed = new Map<WeekWindow, Weekday[]>();
  const taken = new Set<string>();
  for (const window of longestFirst) {
    const free = inWeekOrder(window.weekdays).filter(
      (day) => !taken.has(`${day}@${window.startMinute}`),
    );
    for (const day of free) taken.add(`${day}@${window.startMinute}`);
    shadowed.set(window, free);
  }
  for (const window of windows) {
    const weekdays = shadowed.get(window) ?? [];
    if (weekdays.length === 0) continue;
    kept.push({
      weekdays,
      start_minute: window.startMinute,
      end_minute: window.endMinute,
    });
  }
  return kept;
}

const nameOf = (day: Weekday) =>
  WEEK.find((one) => one.day === day)?.name ?? day;

/** Days in words: "Every day", "Monday to Friday", "Saturday and Sunday". */
export function daysInWords(weekdays: readonly Weekday[]): string {
  const days = inWeekOrder(weekdays);
  const first = days[0];
  const last = days.at(-1);
  if (first === undefined || last === undefined) return "No day";
  if (days.length === 7) return "Every day";
  const positions = days.map((day) => WEEK.findIndex((one) => one.day === day));
  const inOneRun =
    (positions.at(-1) ?? 0) - (positions[0] ?? 0) === days.length - 1;
  if (inOneRun && days.length > 2) return `${nameOf(first)} to ${nameOf(last)}`;
  if (days.length === 6) {
    const missing = WEEK.find((one) => !days.includes(one.day));
    return `Every day except ${missing?.name}`;
  }
  if (days.length === 1) return nameOf(first);
  return `${days.slice(0, -1).map(nameOf).join(", ")} and ${nameOf(last)}`;
}

/** The hours in words: "22:30 to 07:00", or "All day". */
export function hoursInWords(window: {
  startMinute: number;
  endMinute: number;
}): string {
  if (window.startMinute === 0 && window.endMinute === 0) return "All day";
  const hours = `${timeOfMinute(window.startMinute)} to ${timeOfMinute(window.endMinute)}`;
  return window.startMinute === window.endMinute
    ? `${hours} the next day`
    : hours;
}

/** One window in words: "Monday to Friday, 09:00 to 17:00". */
function windowInWords(window: WeekWindow): string {
  const hours = hoursInWords(window);
  return `${daysInWords(window.weekdays)}, ${hours === "All day" ? "all day" : hours}`;
}

/** When a rule with these windows holds, in words. */
export function whenInWords(windows: readonly WeekWindow[]): string {
  return windows.length === 0
    ? "Always"
    : windows.map(windowInWords).join("; ");
}

/** The parts of one day that the windows cover, joined where they overlap or touch. */
export function coveredParts(
  windows: readonly WeekWindow[],
  day: Weekday,
): { from: number; to: number }[] {
  const at = WEEK.findIndex((one) => one.day === day);
  const dayBefore = WEEK[(at + 6) % 7]?.day;
  const parts: { from: number; to: number }[] = [];
  for (const window of windows) {
    const end = window.startMinute + lengthOf(window);
    if (window.weekdays.includes(day)) {
      parts.push({ from: window.startMinute, to: Math.min(end, DAY_MINUTES) });
    }
    if (
      end > DAY_MINUTES &&
      dayBefore !== undefined &&
      window.weekdays.includes(dayBefore)
    ) {
      parts.push({ from: 0, to: end - DAY_MINUTES });
    }
  }
  parts.sort((first, second) => first.from - second.from);
  const joined: { from: number; to: number }[] = [];
  for (const part of parts) {
    const last = joined.at(-1);
    if (last && part.from <= last.to) last.to = Math.max(last.to, part.to);
    else joined.push({ ...part });
  }
  return joined;
}
