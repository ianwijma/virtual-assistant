import type { HouseholdTimer } from "@heem/bridge";

/** One timer or alarm as the layout reads it (`/timers` and `/alarms`). */
export type TimerRowData = {
  timer_id: string;
  label: string;
  /** The time left of a timer, or the time an alarm rings, such as "04:32". */
  time_text: string;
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

function rowOf(entry: HouseholdTimer, now: number): TimerRowData {
  const { timer } = entry;
  let timeText = "";
  if (timer.kind === "timer") {
    if (entry.state === "paused") {
      timeText = remainingText(entry.remaining_ms ?? timer.duration_ms ?? 0);
    } else if (entry.state === "ringing") {
      timeText = "00:00";
    } else if (timer.next_due_at !== undefined) {
      timeText = remainingText(timer.next_due_at - now);
    }
  } else if (timer.minute_of_day !== undefined) {
    timeText = minuteOfDayText(timer.minute_of_day);
  }
  return {
    timer_id: timer.timer_id,
    label: timer.label,
    time_text: timeText,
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
