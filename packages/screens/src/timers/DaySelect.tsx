import { Field, Select } from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import { dateFromText, dayText, isoDay } from "../../layouts";

/** The entry of the list that opens the date field. */
const anotherDate = "another";

/** The days on offer: today and the six after it. */
function weekFrom(now: number): string[] {
  return Array.from({ length: 7 }, (_, offset) => {
    const date = new Date(now);
    date.setDate(date.getDate() + offset);
    return isoDay(date);
  });
}

/** Whether the clock has passed this minute of the day on `day`. */
function hasPassed(day: string, minuteOfDay: number, now: number): boolean {
  const moment = dateFromText(day);
  if (!moment) return false;
  moment.setHours(Math.floor(minuteOfDay / 60), minuteOfDay % 60, 0, 0);
  return moment.getTime() <= now;
}

export type DayChoice = {
  /** What the list shows as chosen. */
  value: string;
  /** What the date field holds, such as "2027-01-15". */
  typedDate: string;
  /** The chosen day. None while "Another date" has no date yet. */
  day: string | undefined;
  /** The day a person chose, now or when it was set. None: the list's own first choice. */
  chosenDay: string | undefined;
  /** The day was chosen since the form opened. */
  touched: boolean;
  /**
   * Another day than the form opened with, or a date that is half typed. False
   * while it is the same day.
   */
  changed: string | false;
  /** The time has passed on the chosen day. */
  passed: boolean;
  pick: (value: string) => void;
  typeDate: (day: string) => void;
};

/**
 * The day of an alarm or a reminder in its form. Until a person picks one it is
 * today, or tomorrow once the time has passed today.
 */
export function useDayChoice(
  open: boolean,
  now: number,
  minuteOfDay: number | undefined,
  /** The day it already has, when one is changed. */
  startDay: string | undefined,
  /** The time it already has, in minutes since midnight. */
  startMinute: number | undefined,
): DayChoice {
  const [picked, setPicked] = useState<string | undefined>();
  const [typedDate, setTypedDate] = useState("");
  const [touched, setTouched] = useState(false);
  const [before, setBefore] = useState<{ picked?: string; typedDate: string }>({
    typedDate: "",
  });
  // The form takes its start when it opens, not when the clock or the copy moves on.
  const startRef = useRef({ startDay, startMinute, now });
  startRef.current = { startDay, startMinute, now };
  useEffect(() => {
    if (!open) return;
    const { startDay: day, startMinute: minute, now: at } = startRef.current;
    // One that has rung has no day ahead: it starts as a new one does.
    const ahead = day !== undefined && !hasPassed(day, minute ?? 0, at);
    const listed = ahead && weekFrom(at).includes(day);
    const start = {
      picked: !ahead ? undefined : listed ? day : anotherDate,
      typedDate: ahead && !listed ? day : "",
    };
    setPicked(start.picked);
    setTypedDate(start.typedDate);
    setBefore(start);
    setTouched(false);
  }, [open]);

  const [today, tomorrow] = weekFrom(now);
  const first =
    minuteOfDay !== undefined && hasPassed(today, minuteOfDay, now)
      ? tomorrow
      : today;
  const typed = dateFromText(typedDate) ? typedDate : undefined;
  const chosenDay = picked === anotherDate ? typed : picked;
  const day = picked === undefined ? first : chosenDay;
  return {
    value: picked ?? first,
    typedDate,
    day,
    chosenDay,
    touched,
    changed:
      touched &&
      // The list's own first choice, picked by hand, is the same day.
      ((picked ?? first) !== (before.picked ?? first) ||
        (picked === anotherDate && typedDate !== before.typedDate)) &&
      `${picked} ${typedDate}`,
    passed:
      day !== undefined &&
      minuteOfDay !== undefined &&
      hasPassed(day, minuteOfDay, now),
    pick: (value) => {
      setPicked(value);
      setTouched(true);
    },
    typeDate: (value) => {
      setTypedDate(value);
      setTouched(true);
    },
  };
}

/**
 * The list of days of the alarm and the reminder form: today, tomorrow, the
 * days after them, and "Another date", which opens a date field under it.
 */
export function DaySelect({
  choice,
  now,
  repeats,
}: {
  choice: DayChoice;
  now: number;
  /** One that repeats has no single day: this is the first day it may ring. */
  repeats: boolean;
}) {
  const label = repeats ? "Starts on" : "Day";
  return (
    <div className="flex flex-col gap-2">
      <Select
        label={label}
        value={choice.value}
        onValueChange={choice.pick}
        options={[
          ...weekFrom(now).map((day) => ({
            value: day,
            label: dayText(dateFromText(day)?.getTime() ?? now, now),
          })),
          { value: anotherDate, label: "Another date" },
        ]}
      />
      {choice.value === anotherDate ? (
        <Field
          aria-label="Date"
          type="date"
          min={isoDay(new Date(now))}
          value={choice.typedDate}
          onValueChange={choice.typeDate}
        />
      ) : null}
    </div>
  );
}

/** What the time field says when the time has passed on the chosen day. */
export const passedMessage =
  "This time has passed. Pick a later time or another day.";
