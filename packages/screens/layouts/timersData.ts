import type { HouseholdTimer } from "@heem/bridge";

/** One timer or alarm as the layout reads it (`/timers` and `/alarms`). */
export type TimerRowData = {
  timer_id: string;
  label: string;
  /** The time left of a timer, or the time an alarm rings, such as "04:32". */
  time_text: string;
  /** When a running timer rings, such as "18:40". Empty when it does not run. */
  ends_at_text: string;
  /** The days an alarm repeats on, such as "Every weekday", or the day it rings once. */
  repeat_text: string;
  /** The day of a reminder, such as "Today", with how it repeats. */
  when_text: string;
  /** Where it rings. Left empty until the device names are known. */
  place: string;
  state: string;
  enabled: boolean;
  /** A change of it waits to be sent. */
  waiting?: boolean;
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
    .map((day) => `${day.charAt(0).toUpperCase()}${day.slice(1)}`);
  return names.join(", ");
}

/** The clock time of a moment, such as "18:40". */
function clockText(moment: number): string {
  const date = new Date(moment);
  return `${twoDigits(date.getHours())}:${twoDigits(date.getMinutes())}`;
}

/** A day as the messages write it, such as "2027-01-15". */
export function isoDay(date: Date): string {
  const year = String(date.getFullYear()).padStart(4, "0");
  return `${year}-${twoDigits(date.getMonth() + 1)}-${twoDigits(date.getDate())}`;
}

/** The start of a day such as "2027-01-15" here. Nothing for a day that does not exist. */
export function dateFromText(text: string): Date | undefined {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(text);
  if (!match) return undefined;
  const date = new Date(
    Number(match[1]),
    Number(match[2]) - 1,
    Number(match[3]),
  );
  return isoDay(date) === text ? date : undefined;
}

/** How many days on the calendar a moment is after today. */
function daysAhead(moment: number, now: number): number {
  const startOfDay = (value: number) => {
    const date = new Date(value);
    date.setHours(0, 0, 0, 0);
    return date.getTime();
  };
  return Math.round((startOfDay(moment) - startOfDay(now)) / 86_400_000);
}

/** "Today", "Tomorrow", or the day by name, of a moment. Far ahead it has its year. */
export function dayText(moment: number, now: number): string {
  const days = daysAhead(moment, now);
  if (days <= 0) return "Today";
  if (days === 1) return "Tomorrow";
  return new Date(moment).toLocaleDateString(undefined, {
    weekday: "long",
    day: "numeric",
    month: "long",
    ...(days > 300 ? { year: "numeric" } : {}),
  });
}

/** The clock time of a moment, with its day once it is more than a day ahead: "15 Jan 07:00". */
export function momentText(moment: number, now: number): string {
  if (moment - now <= 86_400_000) return clockText(moment);
  const day = new Date(moment).toLocaleDateString(undefined, {
    day: "numeric",
    month: "short",
  });
  return `${day} ${clockText(moment)}`;
}

/**
 * The second line of an alarm: the day of one that rings once, or the days it
 * repeats on, with the first day while that is still ahead.
 */
function alarmDaysText(timer: HouseholdTimer["timer"], now: number): string {
  const repeat = repeatText(timer.repeat_days);
  const moment = timer.due_date
    ? dateFromText(timer.due_date)?.getTime()
    : timer.next_due_at;
  const ahead = moment === undefined ? -1 : daysAhead(moment, now);
  if (moment === undefined || ahead < 0) return repeat;
  if (repeat === "") return dayText(moment, now);
  return timer.due_date && ahead > 0
    ? `${repeat} · from ${dayText(moment, now)}`
    : repeat;
}

function rowOf(entry: HouseholdTimer, now: number): TimerRowData {
  const { timer } = entry;
  let timeText = "";
  let endsAtText = "";
  let whenText = "";
  if (timer.kind === "reminder") {
    if (timer.minute_of_day !== undefined) {
      timeText = minuteOfDayText(timer.minute_of_day);
    } else if (timer.next_due_at !== undefined) {
      timeText = clockText(timer.next_due_at);
    }
    whenText = [
      timer.next_due_at !== undefined ? dayText(timer.next_due_at, now) : "",
      repeatText(timer.repeat_days),
    ]
      .filter(Boolean)
      .join(" · ");
  } else if (timer.kind === "timer") {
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
  // One that rang and is over has no day any more.
  let repeat =
    entry.state === "done" && timer.repeat_days.length === 0
      ? ""
      : alarmDaysText(timer, now);
  let state: string = entry.state;
  // A snoozed ring says so in its second line, and is not ringing until it returns.
  const snoozed =
    entry.snoozed_until !== undefined &&
    entry.state !== "ringing" &&
    entry.state !== "paused" &&
    timer.kind !== "reminder";
  if (snoozed && entry.snoozed_until !== undefined) {
    const snoozedText = `Snoozed until ${clockText(entry.snoozed_until)}`;
    if (timer.kind === "timer") {
      state = "running";
      timeText = "00:00";
      endsAtText = snoozedText;
    } else {
      repeat = snoozedText;
    }
  }
  return {
    timer_id: timer.timer_id,
    label: timer.label,
    time_text: timeText,
    ends_at_text: endsAtText,
    repeat_text: repeat,
    when_text: whenText,
    place: "",
    state,
    // An alarm that was switched off is off; the others are on while they will ring.
    enabled:
      timer.kind === "alarm"
        ? entry.switched_on
        : snoozed ||
          timer.next_due_at !== undefined ||
          entry.state === "ringing",
  };
}

/**
 * The data model of the timers layout. In each section a ringing one is
 * first (board T2), with no label of its own. A heading is one entry while
 * its section has rows, so an empty section draws nothing. The empty line shows while there is nothing at all.
 */
export type TimersData = {
  ringing_timers: TimerRowData[];
  ringing_alarms: TimerRowData[];
  ringing_reminders: TimerRowData[];
  timers_heading: Record<string, never>[];
  timers: TimerRowData[];
  alarms_heading: Record<string, never>[];
  alarms: TimerRowData[];
  reminders_heading: Record<string, never>[];
  reminders: TimerRowData[];
  empty_line: { text: string }[];
};

/** Maps what `device_copy.timers` holds to the data model of the timers layout. */
export function timersDataModel(
  timers: readonly HouseholdTimer[],
  now: number,
  /** The timers that have a ring notification waiting: they show as ringing. */
  ringing: ReadonlySet<string> = new Set(),
): TimersData {
  const rows = (kind: string, ringingOnes: boolean) =>
    timers
      .filter((entry) => entry.timer.kind === kind)
      .map((entry) => {
        const row = rowOf(entry, now);
        return ringing.has(entry.timer.timer_id)
          ? { ...row, state: "ringing", enabled: true }
          : row;
      })
      .filter((row) => (row.state === "ringing") === ringingOnes);
  const ringingTimers = rows("timer", true);
  const ringingAlarms = rows("alarm", true);
  const ringingReminders = rows("reminder", true);
  const quiet = {
    timers: rows("timer", false),
    alarms: rows("alarm", false),
    reminders: rows("reminder", false),
  };
  const heading = (held: readonly unknown[]) => (held.length > 0 ? [{}] : []);
  return {
    ringing_timers: ringingTimers,
    ringing_alarms: ringingAlarms,
    ringing_reminders: ringingReminders,
    timers_heading: heading([...ringingTimers, ...quiet.timers]),
    timers: quiet.timers,
    alarms_heading: heading([...ringingAlarms, ...quiet.alarms]),
    alarms: quiet.alarms,
    reminders_heading: heading([...ringingReminders, ...quiet.reminders]),
    reminders: quiet.reminders,
    empty_line: timers.length === 0 ? [{ text: "No timers yet." }] : [],
  };
}
