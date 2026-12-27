import type { ClipboardSendTarget, Weekday } from "@heem/bridge";
import {
  Button,
  ChoiceChip,
  changedNames,
  Field,
  Sheet,
  SheetLayer,
} from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import { useFormSave } from "../saving/useFormSave";
import { clockWords, parseClock, weekdays } from "./clock";
import { DaySelect, passedMessage, useDayChoice } from "./DaySelect";
import { RingsOnSelect, ringOnOf, thisDevice } from "./RingsOnSelect";

/** What the alarm form holds when it is saved. */
export type AlarmForm = {
  label: string;
  minute_of_day: number;
  repeat_days: Weekday[];
  /** The day it rings, such as "2027-01-15"; for one that repeats, its first day. */
  due_date?: string;
  ring_on?: string;
};

/** What the form starts with. A new alarm starts at 07:00. */
export type AlarmFormStart = {
  label: string;
  minuteOfDay: number;
  repeatDays: readonly Weekday[];
  /** The day it has, such as "2027-01-15". */
  dueDate?: string;
  /** A device id, or `thisDevice`. */
  ringOn: string;
};

export const newAlarmStart: AlarmFormStart = {
  label: "",
  minuteOfDay: 7 * 60,
  repeatDays: [],
  ringOn: thisDevice,
};

export type NewAlarmSheetProps = {
  open: boolean;
  onClose: () => void;
  devices: readonly ClipboardSendTarget[];
  /** The time now, in milliseconds: the days on offer count from it. */
  now: number;
  /** True once it is saved: then the sheet closes. */
  onSave: (form: AlarmForm) => Promise<boolean>;
  /** Changing an alarm: the sheet says "Edit alarm" and starts from this one. */
  start?: AlarmFormStart;
  editing?: boolean;
};

/** The "New alarm" form sheet: the time, the day, seven day chips, an optional name, where it rings, and Save. */
export function NewAlarmSheet({
  open,
  onClose,
  devices,
  now,
  onSave,
  start = newAlarmStart,
  editing,
}: NewAlarmSheetProps) {
  const [time, setTime] = useState("");
  const [days, setDays] = useState<Weekday[]>([]);
  const [label, setLabel] = useState("");
  const [ringOn, setRingOn] = useState(thisDevice);
  // The form takes its start when it opens, not when the copy changes under it.
  const startRef = useRef(start);
  startRef.current = start;
  const [before, setBefore] = useState(start);
  useEffect(() => {
    if (!open) return;
    const first = startRef.current;
    setBefore(first);
    setTime(clockWords(first.minuteOfDay));
    setDays([...first.repeatDays]);
    setLabel(first.label);
    setRingOn(first.ringOn);
  }, [open]);

  const minuteOfDay = parseClock(time);
  const choice = useDayChoice(
    open,
    now,
    minuteOfDay,
    start.dueDate,
    start.minuteOfDay,
  );
  const repeats = days.length > 0;
  const passed = !repeats && choice.passed;
  const ready =
    minuteOfDay !== undefined && choice.day !== undefined && !passed;
  const toggle = (day: Weekday) =>
    setDays((held) =>
      held.includes(day) ? held.filter((one) => one !== day) : [...held, day],
    );
  const saving = useFormSave({
    open,
    onClose,
    form: [time, days, label, ringOn, choice.chosenDay, choice.typedDate],
  });
  const save = () => {
    if (!ready || minuteOfDay === undefined) return;
    const form: AlarmForm = {
      label: label.trim(),
      minute_of_day: minuteOfDay,
      repeat_days: days,
      // One that repeats follows its days, from the day a person chose if any. A
      // change that leaves the day and the time alone names no day: a new name on
      // an alarm that has rung does not set it again.
      due_date:
        editing && !choice.touched && minuteOfDay === start.minuteOfDay
          ? undefined
          : repeats
            ? choice.chosenDay
            : choice.day,
      ring_on: ringOnOf(ringOn),
    };
    saving.run(() => onSave(form));
  };
  const unsaved = changedNames(
    {
      Time: clockWords(before.minuteOfDay),
      Day: false,
      "Repeats on": [...before.repeatDays].sort(),
      Name: before.label,
      "Rings on": before.ringOn,
    },
    {
      Time: time,
      Day: choice.changed,
      "Repeats on": [...days].sort(),
      Name: label,
      "Rings on": ringOn,
    },
  );
  return (
    <SheetLayer open={open} onDismiss={onClose}>
      <Sheet
        kind="form"
        title={editing ? "Edit alarm" : "New alarm"}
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
            label="Time"
            inputMode="numeric"
            placeholder="07:00"
            value={time}
            error={time !== "" && minuteOfDay === undefined}
            message={passed ? passedMessage : undefined}
            onValueChange={setTime}
            onKeyDown={(event) => {
              if (event.key === "Enter") save();
            }}
          />
          <DaySelect choice={choice} now={now} repeats={repeats} />
          <div className="flex flex-col gap-2">
            <span className="type-label text-text-2">Repeats on</span>
            <div className="flex justify-between gap-1">
              {weekdays.map(({ day, letter, name }) => (
                <ChoiceChip
                  key={day}
                  aria-label={name}
                  chosen={days.includes(day)}
                  className="size-control-sm flex-none! justify-center px-[0]!"
                  onClick={() => toggle(day)}
                >
                  {letter}
                </ChoiceChip>
              ))}
            </div>
          </div>
          <Field
            label="Name"
            placeholder="Optional"
            value={label}
            onValueChange={setLabel}
          />
          <RingsOnSelect
            devices={devices}
            value={ringOn}
            onValueChange={setRingOn}
          />
          {saving.notice}
        </div>
      </Sheet>
    </SheetLayer>
  );
}
