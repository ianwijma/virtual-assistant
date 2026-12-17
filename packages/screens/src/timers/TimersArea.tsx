import { Timer } from "@heem/assets/icons";
import type {
  Bridge,
  HouseholdTimer,
  Notification,
  TimerKind,
} from "@heem/bridge";
import { Icon, IconBox, PageHead, TopBar } from "@heem/ui";
import { useCallback, useMemo, useState } from "react";
import {
  BundledLayoutScreen,
  type TimerRowData,
  type TimersData,
  timersDataModel,
} from "../../layouts";
import { NarrowPage } from "../layout/NarrowPage";
import type { WidthClass } from "../layout/width";
import { isSnoozed } from "../overview/sections";
import { useNotifications } from "../overview/useNotifications";
import { NewAlarmSheet } from "./NewAlarmSheet";
import { NewMenu } from "./NewMenu";
import { NewReminderSheet } from "./NewReminderSheet";
import { NewTimerSheet } from "./NewTimerSheet";
import { thisDevice } from "./RingsOnSelect";
import { TimerSheet, type TimerSheetAction } from "./TimerSheet";
import { useTimersCopy } from "./useTimersCopy";

export type TimersAreaProps = {
  bridge: Bridge;
  /** The time now, in milliseconds. Without it the area reads the clock. */
  now?: number;
  widthClass: WidthClass;
};

/** What the form sheets are for: a new one of a kind, or a change to one. */
type FormTarget = { kind: TimerKind; timerId?: string };

/** How long "+1 minute" adds. */
const ONE_MINUTE_MS = 60_000;

/** The ring notifications of reminders that still wait: not settled and not snoozed. */
function waitingRings(notifications: readonly Notification[], now: number) {
  return notifications.filter(
    (entry) =>
      entry.timer_ring !== undefined &&
      entry.section !== "settled" &&
      !isSnoozed(entry, now),
  );
}

/** The device a form shows as chosen: none or this device is "This device". */
function ringOnStart(ringOn: string | undefined, deviceId: string | undefined) {
  return ringOn === undefined || ringOn === deviceId ? thisDevice : ringOn;
}

/** The four rows of the layout that can hold a timer's row. */
function allRows(model: TimersData): TimerRowData[] {
  return [
    ...model.ringing_timers,
    ...model.ringing_alarms,
    ...model.ringing_reminders,
    ...model.timers,
    ...model.alarms,
    ...model.reminders,
  ];
}

/**
 * The timers area: the timers, alarms and reminders in one stream, a ringing
 * one first, and the one "New" button. A touch on one lifts it into its sheet.
 * Every write goes to the core's copy through the bridge. A ringing timer or
 * alarm is read from the copy of this device; a due reminder arrives as a
 * notification and is answered through it.
 */
export function TimersArea({
  bridge,
  now: nowGiven,
  widthClass,
}: TimersAreaProps) {
  const copy = useTimersCopy(bridge);
  const now = nowGiven ?? copy.now;
  const notifications = useNotifications(bridge);
  const [sheetId, setSheetId] = useState<string | undefined>();
  const [sheetOpen, setSheetOpen] = useState(false);
  const [form, setForm] = useState<FormTarget | undefined>();
  const wide = widthClass === "wide";

  const byId = useMemo(
    () => new Map(copy.timers.map((entry) => [entry.timer.timer_id, entry])),
    [copy.timers],
  );
  const rings = useMemo(
    () => waitingRings(notifications, now),
    [notifications, now],
  );
  const deviceNames = useMemo(
    () =>
      new Map(
        copy.otherDevices.map((device) => [
          device.device_id,
          device.device_name,
        ]),
      ),
    [copy.otherDevices],
  );

  /** Where a timer rings, for its second line. */
  const placeOf = useCallback(
    (entry: HouseholdTimer | undefined) => {
      const ringOn = entry?.timer.ring_on;
      if (!entry || ringOn === undefined) return "";
      if (ringOn === copy.deviceId) {
        // An alarm that rings here says nothing; a timer says "This device".
        return entry.timer.kind === "timer" ? "This device" : "";
      }
      return deviceNames.get(ringOn) ?? "";
    },
    [copy.deviceId, deviceNames],
  );

  const model = useMemo(() => {
    // A reminder with a ring notification waiting shows as ringing.
    const ringing = new Set<string>();
    for (const entry of rings) {
      const id = entry.timer_ring?.timer_id;
      if (id && byId.get(id)?.timer.kind === "reminder") ringing.add(id);
    }
    const built = timersDataModel(copy.timers, now, ringing);
    const placed = (rows: TimerRowData[]) =>
      rows.map((row) => ({ ...row, place: placeOf(byId.get(row.timer_id)) }));
    return {
      ...built,
      ringing_timers: placed(built.ringing_timers),
      ringing_alarms: placed(built.ringing_alarms),
      timers: placed(built.timers),
      alarms: placed(built.alarms),
    };
  }, [copy.timers, now, rings, byId, placeOf]);

  const anyRinging =
    model.ringing_timers.length +
      model.ringing_alarms.length +
      model.ringing_reminders.length >
    0;
  const sheetRow = allRows(model).find((row) => row.timer_id === sheetId);
  const sheetKind = sheetId ? byId.get(sheetId)?.timer.kind : undefined;

  const write = useCallback(
    (type: Parameters<Bridge["send"]>[0], body: unknown) => {
      bridge.send(type, body as never);
    },
    [bridge],
  );

  /** Stop or Snooze on a ringing timer, alarm or reminder. */
  const answerRing = (action: "stop" | "snooze", timerId: string) => {
    const entry = byId.get(timerId);
    if (!entry) return;
    if (entry.timer.kind === "reminder") {
      // A due reminder is a notification: Done acknowledges, Snooze names no time.
      let ring: Notification | undefined;
      for (const one of rings) {
        if (one.timer_ring?.timer_id !== timerId) continue;
        if (
          !ring ||
          (one.timer_ring.due_at ?? 0) > (ring.timer_ring?.due_at ?? 0)
        ) {
          ring = one;
        }
      }
      if (!ring) return;
      write("notifications.acted", {
        notification_id: ring.notification_id,
        action:
          action === "stop" ? { type: "acknowledge" } : { type: "snooze" },
      });
      return;
    }
    // This device rings from its own copy: the occurrence is the time it was due.
    // The occurrence that rang here, which a repeat has already moved past.
    const dueAt = entry.rang_due_at;
    if (entry.state !== "ringing" || dueAt === undefined) return;
    write(
      action === "stop" ? "device_copy.timer_stop" : "device_copy.timer_snooze",
      { timer_id: timerId, due_at: dueAt },
    );
  };

  const perform = (action: TimerSheetAction, timerId: string) => {
    switch (action) {
      case "pause":
        write("device_copy.timer_pause", { timer_id: timerId });
        break;
      case "resume":
        write("device_copy.timer_resume", { timer_id: timerId });
        break;
      case "extend":
        write("device_copy.timer_extend", {
          timer_id: timerId,
          added_ms: ONE_MINUTE_MS,
        });
        break;
      case "restart":
        write("device_copy.timer_restart", { timer_id: timerId });
        break;
      case "cancel":
        write("device_copy.timer_cancel", { timer_id: timerId });
        setSheetOpen(false);
        break;
      case "stop":
      case "snooze":
        answerRing(action, timerId);
        setSheetOpen(false);
        break;
      case "edit": {
        const kind = byId.get(timerId)?.timer.kind;
        if (kind) {
          setSheetOpen(false);
          setForm({ kind, timerId });
        }
        break;
      }
    }
  };

  const act = (name: string, context: Record<string, unknown>) => {
    const timerId = String(context.timer_id ?? "");
    if (name === "timer.open") {
      setSheetId(timerId);
      setSheetOpen(true);
      return;
    }
    if (name === "timer.switch") {
      // The toggle of an alarm: on becomes off and off becomes on.
      const entry = byId.get(timerId);
      if (entry?.timer.kind === "alarm") {
        write("device_copy.timer_change", {
          timer_id: timerId,
          switched_on: !entry.switched_on,
        });
      }
      return;
    }
    const action = name.replace(/^timer\./, "") as TimerSheetAction;
    if (
      action === "pause" ||
      action === "resume" ||
      action === "stop" ||
      action === "snooze"
    ) {
      perform(action, timerId);
    }
  };

  const closeForm = () => setForm(undefined);
  const editing = form?.timerId ? byId.get(form.timerId)?.timer : undefined;
  const ringOnForSave = (ringOn: string | undefined) =>
    ringOn ?? (editing ? copy.deviceId : undefined);

  const sheets = (
    <>
      <TimerSheet
        open={sheetOpen}
        row={sheetRow}
        kind={sheetKind}
        onClose={() => setSheetOpen(false)}
        onAction={(action) => {
          if (sheetId) perform(action, sheetId);
        }}
      />
      <NewTimerSheet
        open={form?.kind === "timer"}
        onClose={closeForm}
        devices={copy.otherDevices}
        onSave={(values) => {
          write("device_copy.timer_set", {
            timer_kind: "timer",
            label: values.label,
            duration_ms: values.duration_ms,
            repeat_days: [],
            ring_on: values.ring_on,
          });
          closeForm();
        }}
      />
      <NewAlarmSheet
        open={form?.kind === "alarm"}
        onClose={closeForm}
        devices={copy.otherDevices}
        editing={editing !== undefined}
        start={
          editing
            ? {
                label: editing.label,
                minuteOfDay: editing.minute_of_day ?? 0,
                repeatDays: editing.repeat_days,
                ringOn: ringOnStart(editing.ring_on, copy.deviceId),
              }
            : undefined
        }
        onSave={(values) => {
          if (editing) {
            write("device_copy.timer_change", {
              timer_id: editing.timer_id,
              label: values.label,
              minute_of_day: values.minute_of_day,
              repeat_days: values.repeat_days,
              ring_on: ringOnForSave(values.ring_on),
            });
          } else {
            write("device_copy.timer_set", {
              timer_kind: "alarm",
              label: values.label,
              minute_of_day: values.minute_of_day,
              repeat_days: values.repeat_days,
              ring_on: values.ring_on,
            });
          }
          closeForm();
        }}
      />
      <NewReminderSheet
        open={form?.kind === "reminder"}
        onClose={closeForm}
        now={now}
        editing={editing !== undefined}
        start={
          editing
            ? {
                label: editing.label,
                minuteOfDay: editing.minute_of_day ?? 0,
                repeatDays: editing.repeat_days,
              }
            : undefined
        }
        onSave={(values) => {
          if (editing) {
            write("device_copy.timer_change", {
              timer_id: editing.timer_id,
              label: values.label,
              minute_of_day: values.minute_of_day,
              repeat_days: values.repeat_days,
            });
          } else {
            write("device_copy.timer_set", {
              timer_kind: "reminder",
              label: values.label,
              minute_of_day: values.minute_of_day,
              repeat_days: values.repeat_days,
              due_at: values.due_at,
            });
          }
          closeForm();
        }}
      />
    </>
  );

  const screen = (
    <BundledLayoutScreen
      screen="timers"
      bridge={bridge}
      dataModel={{ ...model }}
      onAction={act}
    />
  );

  if (wide) {
    return (
      <div className="relative h-full min-h-[0] overflow-y-auto p-5">
        <div className="flex max-w-[640px] flex-col gap-2">
          <div className="flex items-start gap-4">
            <PageHead
              className="min-w-[0] flex-1"
              leading={
                <IconBox large>
                  <Icon icon={Timer} />
                </IconBox>
              }
              title="Timers"
              sentence="Timers, alarms and reminders of the household."
            />
            <NewMenu
              wide
              quiet={anyRinging}
              onPick={(kind) => setForm({ kind })}
            />
          </div>
          {screen}
        </div>
        {sheets}
      </div>
    );
  }

  return (
    <div className="absolute inset-[0px]">
      <NarrowPage bar={<TopBar title="Timers" />}>{screen}</NarrowPage>
      <NewMenu
        quiet={anyRinging}
        onPick={(kind) => setForm({ kind })}
        className="absolute! right-[calc(0.75rem+var(--safe-right,0px))] bottom-[calc(var(--s-16)+var(--s-8)+var(--safe-bottom,0px))]"
      />
      {sheets}
    </div>
  );
}
