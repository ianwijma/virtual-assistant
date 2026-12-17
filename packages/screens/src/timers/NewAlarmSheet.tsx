import type { ClipboardSendTarget, Weekday } from "@heem/bridge";
import { Button, ChoiceChip, Field, Sheet, SheetLayer } from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import { clockWords, parseClock, weekdays } from "./clock";
import { RingsOnSelect, ringOnOf, thisDevice } from "./RingsOnSelect";

/** What the alarm form holds when it is saved. */
export type AlarmForm = {
  label: string;
  minute_of_day: number;
  repeat_days: Weekday[];
  ring_on?: string;
};

/** What the form starts with. A new alarm starts at 07:00. */
export type AlarmFormStart = {
  label: string;
  minuteOfDay: number;
  repeatDays: readonly Weekday[];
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
  onSave: (form: AlarmForm) => void;
  /** Changing an alarm: the sheet says "Edit alarm" and starts from this one. */
  start?: AlarmFormStart;
  editing?: boolean;
};

/** The "New alarm" form sheet: the time, seven day chips, an optional name, where it rings, and Save. */
export function NewAlarmSheet({
  open,
  onClose,
  devices,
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
  useEffect(() => {
    if (!open) return;
    const first = startRef.current;
    setTime(clockWords(first.minuteOfDay));
    setDays([...first.repeatDays]);
    setLabel(first.label);
    setRingOn(first.ringOn);
  }, [open]);

  const minuteOfDay = parseClock(time);
  const toggle = (day: Weekday) =>
    setDays((held) =>
      held.includes(day) ? held.filter((one) => one !== day) : [...held, day],
    );
  const save = () => {
    if (minuteOfDay === undefined) return;
    onSave({
      label: label.trim(),
      minute_of_day: minuteOfDay,
      repeat_days: days,
      ring_on: ringOnOf(ringOn),
    });
  };
  return (
    <SheetLayer open={open} onDismiss={onClose}>
      <Sheet
        kind="form"
        title={editing ? "Edit alarm" : "New alarm"}
        onClose={onClose}
        actions={
          <Button
            kind="primary"
            disabled={minuteOfDay === undefined}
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
            onValueChange={setTime}
            onKeyDown={(event) => {
              if (event.key === "Enter") save();
            }}
          />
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
        </div>
      </Sheet>
    </SheetLayer>
  );
}
