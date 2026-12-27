import type { Messages, TimerKind, TimerSet } from "@heem/bridge";
import { isoDay } from "../../layouts";
import { NewAlarmSheet } from "./NewAlarmSheet";
import { NewReminderSheet } from "./NewReminderSheet";
import { NewTimerSheet } from "./NewTimerSheet";
import { thisDevice } from "./RingsOnSelect";
import type { TimersCopy } from "./useTimersCopy";

/** What the form sheets are for: a new one of a kind, or a change to one. */
export type FormTarget = { kind: TimerKind; timerId?: string };

/** The device a form shows as chosen: none or this device is "This device". */
function ringOnStart(ringOn: string | undefined, deviceId: string | undefined) {
  return ringOn === undefined || ringOn === deviceId ? thisDevice : ringOn;
}

/** The day an alarm or reminder has. One that rings once and was set without a day has that of its due time. */
function dayOf(timer: TimerSet): string | undefined {
  if (timer.due_date !== undefined) return timer.due_date;
  return timer.repeat_days.length === 0 && timer.next_due_at !== undefined
    ? isoDay(new Date(timer.next_due_at))
    : undefined;
}

export type TimerFormsProps = {
  /** None keeps the sheets closed. */
  form: FormTarget | undefined;
  /** The timer the form changes; none for a new one. */
  editing: TimerSet | undefined;
  copy: TimersCopy;
  now: number;
  /** Sends a write. True once the core says it is saved. */
  save: (type: keyof Messages, body: unknown) => Promise<boolean>;
  /** Also called once a form is saved. */
  onClose: () => void;
};

/** The sheets that make a new timer, alarm or reminder, or change one. */
export function TimerForms({
  form,
  editing,
  copy,
  now,
  save,
  onClose,
}: TimerFormsProps) {
  const ringOnForSave = (ringOn: string | undefined) =>
    ringOn ?? (editing ? copy.deviceId : undefined);
  return (
    <>
      <NewTimerSheet
        open={form?.kind === "timer"}
        onClose={onClose}
        devices={copy.otherDevices}
        onSave={(values) =>
          save("device_copy.timer_set", {
            timer_kind: "timer",
            label: values.label,
            duration_ms: values.duration_ms,
            repeat_days: [],
            ring_on: values.ring_on,
          })
        }
      />
      <NewAlarmSheet
        open={form?.kind === "alarm"}
        onClose={onClose}
        devices={copy.otherDevices}
        now={now}
        editing={editing !== undefined}
        start={
          editing
            ? {
                label: editing.label,
                minuteOfDay: editing.minute_of_day ?? 0,
                repeatDays: editing.repeat_days,
                dueDate: dayOf(editing),
                ringOn: ringOnStart(editing.ring_on, copy.deviceId),
              }
            : undefined
        }
        onSave={(values) =>
          editing
            ? save("device_copy.timer_change", {
                timer_id: editing.timer_id,
                label: values.label,
                minute_of_day: values.minute_of_day,
                repeat_days: values.repeat_days,
                due_date: values.due_date,
                ring_on: ringOnForSave(values.ring_on),
              })
            : save("device_copy.timer_set", {
                timer_kind: "alarm",
                label: values.label,
                minute_of_day: values.minute_of_day,
                repeat_days: values.repeat_days,
                due_date: values.due_date,
                ring_on: values.ring_on,
              })
        }
      />
      <NewReminderSheet
        open={form?.kind === "reminder"}
        onClose={onClose}
        now={now}
        editing={editing !== undefined}
        start={
          editing
            ? {
                label: editing.label,
                minuteOfDay: editing.minute_of_day ?? 0,
                repeatDays: editing.repeat_days,
                dueDate: dayOf(editing),
              }
            : undefined
        }
        onSave={(values) =>
          editing
            ? save("device_copy.timer_change", {
                timer_id: editing.timer_id,
                label: values.label,
                minute_of_day: values.minute_of_day,
                repeat_days: values.repeat_days,
                due_date: values.due_date,
              })
            : save("device_copy.timer_set", {
                timer_kind: "reminder",
                label: values.label,
                minute_of_day: values.minute_of_day,
                repeat_days: values.repeat_days,
                due_date: values.due_date,
              })
        }
      />
    </>
  );
}
