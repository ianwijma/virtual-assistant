import type { HouseholdTimer } from "@heem/bridge";

/** One timer or alarm as the layout reads it (`/timers` and `/alarms`). */
export type TimerRowData = {
  timer_id: string;
  label: string;
  /** The time left of a timer, or the time an alarm rings, such as "04:32". */
  time_text: string;
  /** When a running timer rings, such as "18:40". Empty when it does not run. */
  ends_at_text: string;
  /** The days an alarm repeats on, such as "Every weekday". */
  repeat_text: string;
  /** Where it rings. Left empty until the device names are known. */
  place: string;
  state: string;
  enabled: boolean;
};

function twoDigits(value: number): string {
  return String(value).padStart(2, "0");
}

/** "04:32", or "1:04:32" past an hour. */
export function remainingText(milliseconds: number): string {
  const total = Math.max(0, Math.ceil(milliseconds / 1000));
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const seconds = total % 60;
  return hours > 0
    ? `${hours}:${twoDigits(minutes)}:${twoDigits(seconds)}`
    : `${twoDigits(minutes)}:${twoDigits(seconds)}`;
}

function minuteOfDayText(minuteOfDay: number): string {
  return `${twoDigits(Math.floor(minuteOfDay / 60))}:${twoDigits(minuteOfDay % 60)}`;
}

const weekdays = [
  "monday",
  "tuesday",
  "wednesday",
  "thursday",
  "friday",
  "saturday",
  "sunday",
];

/** "Every day", "Every weekday", or the days by name. Empty when it does not repeat. */
export function repeatText(days: readonly string[]): string {
  const set = new Set(days);
  if (set.size === 0) return "";
  if (set.size === 7) return "Every day";
  if (set.size === 5 && weekdays.slice(0, 5).every((day) => set.has(day))) {
    return "Every weekday";
  }
  const names = weekdays
    .filter((day) => set.has(day))
    .map((day) => `${day.charAt(0).toUpperCase()}${day.slice(1, 3)}`);
  return names.join(", ");
}

/** The clock time of a moment, such as "18:40". */
function clockText(moment: number): string {
  const date = new Date(moment);
  return `${twoDigits(date.getHours())}:${twoDigits(date.getMinutes())}`;
}

function rowOf(entry: HouseholdTimer, now: number): TimerRowData {
  const { timer } = entry;
  let timeText = "";
  let endsAtText = "";
  if (timer.kind === "timer") {
    if (entry.state === "paused") {
      timeText = remainingText(entry.remaining_ms ?? timer.duration_ms ?? 0);
    } else if (entry.state === "ringing") {
      timeText = "00:00";
    } else if (timer.next_due_at !== undefined) {
      timeText = remainingText(timer.next_due_at - now);
      endsAtText = clockText(timer.next_due_at);
    }
  } else if (timer.minute_of_day !== undefined) {
    timeText = minuteOfDayText(timer.minute_of_day);
  }
  return {
    timer_id: timer.timer_id,
    label: timer.label,
    time_text: timeText,
    ends_at_text: endsAtText,
    repeat_text: repeatText(timer.repeat_days),
    place: "",
    state: entry.state,
    // An alarm with no next ring is off.
    enabled: timer.next_due_at !== undefined || entry.state === "ringing",
  };
}

/** Maps what `device_copy.timers` holds to the data model of the timers layout. */
export function timersDataModel(
  timers: readonly HouseholdTimer[],
  now: number,
  /** The timers that have a ring notification waiting: they show as ringing. */
  ringing: ReadonlySet<string> = new Set(),
): { timers: TimerRowData[]; alarms: TimerRowData[] } {
  const rows = (kind: string) =>
    timers
      // A ringing one is first.
      .filter((entry) => entry.timer.kind === kind)
      .map((entry) => {
        const row = rowOf(entry, now);
        return ringing.has(entry.timer.timer_id)
          ? { ...row, state: "ringing", enabled: true }
          : row;
      })
      .sort(
        (left, right) =>
          Number(right.state === "ringing") - Number(left.state === "ringing"),
      );
  return { timers: rows("timer"), alarms: rows("alarm") };
}
