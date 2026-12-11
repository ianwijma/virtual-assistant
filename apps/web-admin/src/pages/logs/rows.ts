import type { LogFilter } from "@heem/bridge";

const DAY = 86_400_000;

function startOfDay(at: number): number {
  const date = new Date(at);
  date.setHours(0, 0, 0, 0);
  return date.getTime();
}

/** "Today", "Yesterday", else "Monday 23 November". */
export function dayLabel(at: number, now: number): string {
  const today = startOfDay(now);
  const day = startOfDay(at);
  if (day === today) return "Today";
  const yesterday = new Date(today);
  yesterday.setDate(yesterday.getDate() - 1);
  if (day === yesterday.getTime()) return "Yesterday";
  const date = new Date(at);
  const weekday = date.toLocaleDateString("en-GB", { weekday: "long" });
  const month = date.toLocaleDateString("en-GB", { month: "long" });
  return `${weekday} ${date.getDate()} ${month}`;
}

/** "09:05". */
export function timeLabel(at: number): string {
  const date = new Date(at);
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

/** Groups newest-first entries under their day label, keeping the order. */
export function groupByDay<T>(
  entries: T[],
  atOf: (entry: T) => number,
  now: number,
): { label: string; entries: T[] }[] {
  const days: { label: string; entries: T[] }[] = [];
  for (const entry of entries) {
    const label = dayLabel(atOf(entry), now);
    const last = days[days.length - 1];
    if (last && last.label === label) last.entries.push(entry);
    else days.push({ label, entries: [entry] });
  }
  return days;
}

export type RequestStep = { name: string; start: number; duration: number };

/** The steps of a timeline as bars: each lasts until the next one starts. */
export function stepsOf(
  steps: { step_kind: string; at_ms: number }[],
): RequestStep[] {
  return steps.map((step, place) => {
    const next = steps[place + 1];
    const words = step.step_kind.replace(/_/g, " ");
    return {
      name: words.charAt(0).toUpperCase() + words.slice(1),
      start: step.at_ms,
      duration: next ? next.at_ms - step.at_ms : 0,
    };
  });
}

/** "0.71 s". */
export function secondsLabel(milliseconds: number): string {
  return `${(milliseconds / 1000).toFixed(2)} s`;
}

export const TIME_RANGES = [
  "Any time",
  "Today",
  "Last 7 days",
  "Last 30 days",
] as const;
export type TimeRange = (typeof TIME_RANGES)[number];

/** The `since` of a time range, or nothing for any time. */
export function sinceOf(range: TimeRange, now: number): number | undefined {
  if (range === "Today") return startOfDay(now);
  if (range === "Last 7 days") return now - 7 * DAY;
  if (range === "Last 30 days") return now - 30 * DAY;
  return undefined;
}

/** The filter the server takes, from what the chips hold. */
export function filterOf(
  chosen: { person?: string; device?: string; range: TimeRange },
  now: number,
): LogFilter {
  const filter: LogFilter = {};
  const since = sinceOf(chosen.range, now);
  if (since !== undefined) filter.since = since;
  if (chosen.person) filter.person = chosen.person;
  if (chosen.device) filter.device = chosen.device;
  return filter;
}

/** A setting value as short text. */
export function valueText(value: unknown): string {
  if (value === null || value === undefined) return "Not set";
  if (typeof value === "string") return value;
  if (typeof value === "boolean") return value ? "On" : "Off";
  return JSON.stringify(value);
}
