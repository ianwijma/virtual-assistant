import type { ClipboardSendTarget } from "@heem/bridge";
import { Button, changedNames, Field, Sheet, SheetLayer } from "@heem/ui";
import { useEffect, useState } from "react";
import { useFormSave } from "../saving/useFormSave";
import { RingsOnSelect, ringOnOf, thisDevice } from "./RingsOnSelect";

/** What the timer form holds when it is saved. */
export type TimerForm = {
  label: string;
  duration_ms: number;
  /** The device it rings on. Absent: this device. */
  ring_on?: string;
};

export type NewTimerSheetProps = {
  open: boolean;
  onClose: () => void;
  devices: readonly ClipboardSendTarget[];
  /** True once it is saved: then the sheet closes. */
  onSave: (form: TimerForm) => Promise<boolean>;
};

const digits = (value: string) => value.replace(/\D/g, "").slice(0, 3);

/** The "New timer" form sheet: minutes, seconds, an optional name, where it rings, and Start. */
export function NewTimerSheet({
  open,
  onClose,
  devices,
  onSave,
}: NewTimerSheetProps) {
  const [minutes, setMinutes] = useState("10");
  const [seconds, setSeconds] = useState("00");
  const [label, setLabel] = useState("");
  const [ringOn, setRingOn] = useState(thisDevice);
  useEffect(() => {
    if (!open) return;
    setMinutes("10");
    setSeconds("00");
    setLabel("");
    setRingOn(thisDevice);
  }, [open]);

  const durationMs = (Number(minutes) * 60 + Number(seconds)) * 1000;
  const saving = useFormSave({
    open,
    onClose,
    form: [minutes, seconds, label, ringOn],
  });
  const save = () => {
    if (!(durationMs > 0)) return;
    saving.run(() =>
      onSave({
        label: label.trim(),
        duration_ms: durationMs,
        ring_on: ringOnOf(ringOn),
      }),
    );
  };
  return (
    <SheetLayer open={open} onDismiss={onClose}>
      <Sheet
        kind="form"
        title="New timer"
        onClose={onClose}
        unsaved={changedNames(
          {
            Minutes: "10",
            Seconds: "00",
            Name: "",
            "Rings on": thisDevice,
          },
          {
            Minutes: minutes,
            Seconds: seconds,
            Name: label,
            "Rings on": ringOn,
          },
        )}
        save={saving.state}
        actions={
          <Button
            kind="primary"
            disabled={!(durationMs > 0)}
            waiting={saving.waiting}
            onClick={save}
          >
            Start
          </Button>
        }
      >
        <div className="flex flex-col gap-4">
          <div className="grid grid-cols-2 gap-3">
            <Field
              label="Minutes"
              type="number"
              inputMode="numeric"
              value={minutes}
              onValueChange={(value) => setMinutes(digits(value))}
              onKeyDown={(event) => {
                if (event.key === "Enter") save();
              }}
            />
            <Field
              label="Seconds"
              type="number"
              inputMode="numeric"
              value={seconds}
              onValueChange={(value) => setSeconds(digits(value))}
              onKeyDown={(event) => {
                if (event.key === "Enter") save();
              }}
            />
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
