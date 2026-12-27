import type { Weekday } from "@heem/bridge";
import {
  Button,
  changedNames,
  Field,
  Select,
  Sheet,
  SheetLayer,
} from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import { dateFromText } from "../../layouts";
import { useFormSave } from "../saving/useFormSave";
import { clockWords, parseClock, weekdays } from "./clock";
import { DaySelect, passedMessage, useDayChoice } from "./DaySelect";

/** What the reminder form holds when it is saved. */
export type ReminderForm = {
  label: string;
  minute_of_day: number;
  repeat_days: Weekday[];
  /** The day it is due, such as "2027-01-15"; for one that repeats, its first day. */
  due_date?: string;
};

/** What the form starts with when a reminder is changed. */
export type ReminderFormStart = {
  label: string;
  minuteOfDay: number;
  repeatDays: readonly Weekday[];
  /** The day it has, such as "2027-01-15". */
  dueDate?: string;
};

export type NewReminderSheetProps = {
  open: boolean;
  onClose: () => void;
  /** The time now, in milliseconds: the days on offer count from it. */
  now: number;
  /** True once it is saved: then the sheet closes. */
  onSave: (form: ReminderForm) => Promise<boolean>;
  /** Changing a reminder: the sheet says "Edit reminder" and starts from this one. */
  start?: ReminderFormStart;
  editing?: boolean;
};

const repeatOptions = [
  { value: "never", label: "Never" },
  { value: "daily", label: "Every day" },
  { value: "weekdays", label: "Every weekday" },
  { value: "weekly", label: "Every week" },
];

/** The weekday of a day such as "2027-01-15", Monday first. */
function weekdayOf(day: string): Weekday {
  const date = dateFromText(day) ?? new Date();
  return weekdays[(date.getDay() + 6) % 7].day;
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
  const [time, setTime] = useState("");
  const [repeat, setRepeat] = useState("never");
  // The form takes its start when it opens, not when the copy changes under it.
  const startRef = useRef(start);
  startRef.current = start;
  const [before, setBefore] = useState({
    label: "",
    time: "",
    repeat: "never",
  });
  useEffect(() => {
    if (!open) return;
    const first = startRef.current;
    const opened = {
      label: first?.label ?? "",
      time: first ? clockWords(first.minuteOfDay) : "",
      repeat: first ? repeatOf(first.repeatDays) : "never",
    };
    setBefore(opened);
    setLabel(opened.label);
    setTime(opened.time);
    setRepeat(opened.repeat);
  }, [open]);

  const minuteOfDay = parseClock(time);
  const choice = useDayChoice(
    open,
    now,
    minuteOfDay,
    start?.dueDate,
    start?.minuteOfDay,
  );
  const repeats = repeat !== "never";
  const passed = !repeats && choice.passed;
  const ready =
    label.trim() !== "" &&
    minuteOfDay !== undefined &&
    choice.day !== undefined &&
    !passed;
  const saving = useFormSave({
    open,
    onClose,
    form: [label, time, repeat, choice.chosenDay, choice.typedDate],
  });
  const save = () => {
    const { day } = choice;
    if (!ready || minuteOfDay === undefined || day === undefined) return;
    const repeatDays: Weekday[] =
      repeat === "daily"
        ? weekdays.map((one) => one.day)
        : repeat === "weekdays"
          ? weekdays.slice(0, 5).map((one) => one.day)
          : repeat === "weekly"
            ? start &&
              repeatOf(start.repeatDays) === "weekly" &&
              !choice.touched
              ? [...start.repeatDays]
              : [weekdayOf(day)]
            : [];
    const form: ReminderForm = {
      label: label.trim(),
      minute_of_day: minuteOfDay,
      repeat_days: repeatDays,
      // One that repeats follows its days, from the day a person chose if any. A
      // change that leaves the day and the time alone names no day: new words on
      // a reminder that has rung do not set it again.
      due_date:
        editing && !choice.touched && minuteOfDay === start?.minuteOfDay
          ? undefined
          : repeats
            ? choice.chosenDay
            : day,
    };
    saving.run(() => onSave(form));
  };
  const unsaved = changedNames(
    {
      "Remind me to": before.label,
      Day: false,
      Time: before.time,
      Repeats: before.repeat,
    },
    {
      "Remind me to": label,
      Day: choice.changed,
      Time: time,
      Repeats: repeat,
    },
  );
  return (
    <SheetLayer open={open} onDismiss={onClose}>
      <Sheet
        kind="form"
        title={editing ? "Edit reminder" : "New reminder"}
        onClose={onClose}
        unsaved={unsaved}
        save={saving.state}
        actions={
          <Button
            kind="primary"
            disabled={!ready}
            waiting={saving.waiting}
            onClick={save}
          >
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
          <DaySelect choice={choice} now={now} repeats={repeats} />
          <Field
            label="Time"
            inputMode="numeric"
            placeholder="9:00"
            value={time}
            error={time !== "" && minuteOfDay === undefined}
            message={passed ? passedMessage : undefined}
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
          {saving.notice}
        </div>
      </Sheet>
    </SheetLayer>
  );
}
