import type {
  AdminAccessEntry,
  LogFilter,
  LogPagePosition,
  RequestTimelineEntry,
  RequestTimelineScreen,
  RequestTimelineToolCall,
  RequestToolOutcome,
  SettingChangeLogEntry,
  SummoningDecisionEntry,
  SummoningDecisionScore,
} from "@heem/bridge";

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
): { key: string; label: string; entries: T[] }[] {
  const days: { key: string; label: string; entries: T[] }[] = [];
  for (const entry of entries) {
    const at = new Date(atOf(entry));
    // The full local date: the label has no year, so it cannot be the key.
    const key = `${at.getFullYear()}-${at.getMonth() + 1}-${at.getDate()}`;
    const last = days[days.length - 1];
    if (last && last.key === key) last.entries.push(entry);
    else
      days.push({ key, label: dayLabel(at.getTime(), now), entries: [entry] });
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

/** What the page of a request says of a tool that did not simply do its work. */
const TOOL_NOTES: Record<RequestToolOutcome, string | undefined> = {
  done: undefined,
  failed: "It gave an error.",
  refused: "It was not allowed.",
  timed_out: "It took too long.",
  approval_needed: "It needed an approval, and did not run in this request.",
  cut_off: "The request ended first.",
};

/** A tool an assistant used, as a bar of its own. */
export type ToolStep = RequestStep & {
  tool: string;
  failed: boolean;
  note?: string;
};

export function toolStepsOf(calls: RequestTimelineToolCall[]): ToolStep[] {
  return calls.map((call) => ({
    name: "Tool call",
    tool: call.tool_name,
    start: call.started_at_ms,
    duration: call.ended_at_ms - call.started_at_ms,
    failed: ["failed", "timed_out", "cut_off"].includes(call.outcome),
    note: TOOL_NOTES[call.outcome],
  }));
}

/**
 * Who asked. Without a person it was a guest. A request from before the words
 * were kept does not say who it was on a household device.
 */
export function whoAsked(
  one: Pick<RequestTimelineEntry, "person" | "words" | "was_typed">,
  nameOf: (person: string) => string,
): string {
  if (one.person) return nameOf(one.person);
  return one.words || one.was_typed ? "Guest" : "Unknown";
}

/** "0.71 s". */
export function secondsLabel(milliseconds: number): string {
  return `${(milliseconds / 1000).toFixed(2)} s`;
}

/** "Composed a screen at 0.82 s, written 2 times". */
export function screenLabel(screen: RequestTimelineScreen): string {
  const shown = `Composed a screen at ${secondsLabel(screen.shown_at_ms)}`;
  return screen.rounds_needed > 1
    ? `${shown}, written ${screen.rounds_needed} times`
    : shown;
}

/**
 * The cards shown during each step, one list for each step. A card shown
 * after the last step, as when speech failed, is with the last one.
 */
export function screensByStep(
  steps: RequestStep[],
  screens: RequestTimelineScreen[],
): RequestTimelineScreen[][] {
  return steps.map((step, place) => {
    const next = steps[place + 1];
    return screens.filter(
      (one) =>
        (place === 0 || one.shown_at_ms >= step.start) &&
        (!next || one.shown_at_ms < next.start),
    );
  });
}

/** The kinds of thing a setting belongs to, as the server and the chip say. */
export const SETTING_KINDS = [
  { scope: "household", label: "Household" },
  { scope: "person", label: "People" },
  { scope: "device", label: "Devices" },
] as const;
export type SettingScope = (typeof SETTING_KINDS)[number]["scope"];

export const TIME_RANGES = [
  "Any time",
  "Today",
  "Last 7 days",
  "Last 30 days",
  "Custom range…",
] as const;
export type TimeRange = (typeof TIME_RANGES)[number];

/** The two days of a custom range, each as "yyyy-mm-dd" or empty. */
export type CustomRange = { from: string; to: string };

/** The local day of a "yyyy-mm-dd" value, or nothing when it is empty. */
function dayOf(value: string): Date | undefined {
  const [year, month, day] = value.split("-").map(Number);
  if (!year || !month || !day) return undefined;
  return new Date(year, month - 1, day);
}

/** "3 Dec" for a "yyyy-mm-dd" value. */
function shortDay(value: string): string {
  const date = dayOf(value);
  if (!date) return "";
  const month = date.toLocaleDateString("en-GB", { month: "short" });
  return `${date.getDate()} ${month}`;
}

/** What the time chip shows: "3 Dec – 10 Dec", "From 3 Dec", "Until 10 Dec". */
export function rangeLabel(
  range: TimeRange,
  custom: CustomRange,
): string | undefined {
  if (range === "Any time") return undefined;
  if (range !== "Custom range…") return range;
  const from = shortDay(custom.from);
  const to = shortDay(custom.to);
  if (from && to) return `${from} – ${to}`;
  if (from) return `From ${from}`;
  if (to) return `Until ${to}`;
  return range;
}

/** The `since` of a time range, or nothing for any time. */
export function sinceOf(range: TimeRange, now: number): number | undefined {
  if (range === "Today") return startOfDay(now);
  if (range === "Last 7 days") return now - 7 * DAY;
  if (range === "Last 30 days") return now - 30 * DAY;
  return undefined;
}

/** The filter the server takes, from what the chips hold. */
export function filterOf(
  chosen: {
    person?: string;
    device?: string;
    range: TimeRange;
    custom?: CustomRange;
  },
  now: number,
): LogFilter {
  const filter: LogFilter = {};
  if (chosen.range === "Custom range…") {
    // From is the start of its local day. `until` is inclusive, so To is
    // the last millisecond before the next local day starts.
    const from = dayOf(chosen.custom?.from ?? "");
    const to = dayOf(chosen.custom?.to ?? "");
    if (from) filter.since = from.getTime();
    if (to) {
      filter.until =
        new Date(to.getFullYear(), to.getMonth(), to.getDate() + 1).getTime() -
        1;
    }
  }
  const since = sinceOf(chosen.range, now);
  if (since !== undefined) filter.since = since;
  if (chosen.person) filter.person = chosen.person;
  if (chosen.device) filter.device = chosen.device;
  return filter;
}

/** The position of a row in its log: what the next, older page starts after. */
export function positionOf(
  view: "requests",
  row: RequestTimelineEntry,
): LogPagePosition;
export function positionOf(
  view: "summoning",
  row: SummoningDecisionEntry,
): LogPagePosition;
export function positionOf(
  view: "audit",
  row: SettingChangeLogEntry,
): LogPagePosition;
export function positionOf(
  view: "access",
  row: AdminAccessEntry,
): LogPagePosition;
export function positionOf(view: string, row: unknown): LogPagePosition {
  if (view === "requests") {
    const one = row as RequestTimelineEntry;
    return { at: one.finished_at, entry_id: one.request_timeline_id };
  }
  if (view === "summoning") {
    const one = row as SummoningDecisionEntry;
    return { at: one.decided_at, entry_id: one.decision_id };
  }
  if (view === "audit") {
    const one = row as SettingChangeLogEntry;
    return { at: one.changed_at, entry_id: one.setting_change_id };
  }
  const one = row as AdminAccessEntry;
  return { at: one.accessed_at, entry_id: one.admin_access_entry_id };
}

/** How close a wake word or a voice was: `heard “hey chef”, 68% alike, 80% needed`. */
export function scoreText(score: SummoningDecisionScore): string {
  const close = `${score.score_percent}% alike, ${score.needed_percent}% needed`;
  return score.heard_words ? `heard “${score.heard_words}”, ${close}` : close;
}

/** A setting value as short text. */
export function valueText(value: unknown): string {
  if (value === null || value === undefined) return "Not set";
  if (typeof value === "string") return value;
  if (typeof value === "boolean") return value ? "On" : "Off";
  return JSON.stringify(value);
}
