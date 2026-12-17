import type { Weekday } from "@heem/bridge";
import { Button, Field, Select, Sheet, SheetLayer } from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import { clockWords, parseClock, weekdays } from "./clock";

/** What the reminder form holds when it is saved. */
export type ReminderForm = {
  label: string;
  minute_of_day: number;
  repeat_days: Weekday[];
  /** A one-off reminder: the moment of the chosen day and time. */
  due_at?: number;
};

/** What the form starts with when a reminder is changed. */
export type ReminderFormStart = {
  label: string;
  minuteOfDay: number;
  repeatDays: readonly Weekday[];
};

export type NewReminderSheetProps = {
  open: boolean;
  onClose: () => void;
  /** The time now, in milliseconds: the days on offer count from it. */
  now: number;
  onSave: (form: ReminderForm) => void;
  /** Changing a reminder: the sheet says "Edit reminder", with no Day. */
  start?: ReminderFormStart;
  editing?: boolean;
};

const repeatOptions = [
  { value: "never", label: "Never" },
  { value: "daily", label: "Every day" },
  { value: "weekdays", label: "Every weekday" },
  { value: "weekly", label: "Every week" },
];

/** The weekday of a date, Monday first. */
function weekdayOf(date: Date): Weekday {
  return weekdays[(date.getDay() + 6) % 7].day;
}

function daysOn(now: number) {
  return Array.from({ length: 7 }, (_, offset) => {
    const date = new Date(now);
    date.setDate(date.getDate() + offset);
    const label =
      offset === 0
        ? "Today"
        : offset === 1
          ? "Tomorrow"
          : date.toLocaleDateString(undefined, {
              weekday: "long",
              day: "numeric",
              month: "short",
            });
    return { value: String(offset), label, date };
  });
}

function repeatOf(
  days: readonly Weekday[],
): "never" | "daily" | "weekdays" | "weekly" {
  if (days.length === 0) return "never";
  if (days.length === 7) return "daily";
  if (days.length === 5 && !days.includes("saturday")) return "weekdays";
  return "weekly";
}

/** The "New reminder" form sheet: what to remember, the day, the time, how it repeats, and Save. */
export function NewReminderSheet({
  open,
  onClose,
  now,
  onSave,
  start,
  editing,
}: NewReminderSheetProps) {
  const [label, setLabel] = useState("");
  const [offset, setOffset] = useState("0");
  const [time, setTime] = useState("");
  const [repeat, setRepeat] = useState("never");
  // The form takes its start when it opens, not when the copy changes under it.
  const startRef = useRef(start);
  startRef.current = start;
  useEffect(() => {
    if (!open) return;
    const first = startRef.current;
    setLabel(first?.label ?? "");
    setOffset("0");
    setTime(first ? clockWords(first.minuteOfDay) : "");
    setRepeat(first ? repeatOf(first.repeatDays) : "never");
  }, [open]);

  const days = daysOn(now);
  const minuteOfDay = parseClock(time);
  const ready = label.trim() !== "" && minuteOfDay !== undefined;
  const save = () => {
    if (!ready || minuteOfDay === undefined) return;
    const day = days.find((one) => one.value === offset) ?? days[0];
    const repeatDays: Weekday[] =
      repeat === "daily"
        ? weekdays.map((one) => one.day)
        : repeat === "weekdays"
          ? weekdays.slice(0, 5).map((one) => one.day)
          : repeat === "weekly"
            ? start && repeatOf(start.repeatDays) === "weekly"
              ? [...start.repeatDays]
              : [weekdayOf(day.date)]
            : [];
    const form: ReminderForm = {
      label: label.trim(),
      minute_of_day: minuteOfDay,
      repeat_days: repeatDays,
    };
    // Only a one-off reminder names its day; a repeating one follows its days.
    if (!editing && repeat === "never") {
      const due = new Date(day.date);
      due.setHours(Math.floor(minuteOfDay / 60), minuteOfDay % 60, 0, 0);
      form.due_at = due.getTime();
    }
    onSave(form);
  };
  return (
    <SheetLayer open={open} onDismiss={onClose}>
      <Sheet
        kind="form"
        title={editing ? "Edit reminder" : "New reminder"}
        onClose={onClose}
        actions={
          <Button kind="primary" disabled={!ready} onClick={save}>
            Save
          </Button>
        }
      >
        <div className="flex flex-col gap-4">
          <Field
            label="Remind me to"
            placeholder="Call the dentist"
            value={label}
            onValueChange={setLabel}
          />
          {editing ? null : (
            <Select
              label="Day"
              value={offset}
              onValueChange={setOffset}
              options={days.map(({ value, label: name }) => ({
                value,
                label: name,
              }))}
            />
          )}
          <Field
            label="Time"
            inputMode="numeric"
            placeholder="9:00"
            value={time}
            error={time !== "" && minuteOfDay === undefined}
            onValueChange={setTime}
            onKeyDown={(event) => {
              if (event.key === "Enter") save();
            }}
          />
          <Select
            label="Repeats"
            value={repeat}
            onValueChange={setRepeat}
            options={repeatOptions}
          />
        </div>
      </Sheet>
    </SheetLayer>
  );
}
