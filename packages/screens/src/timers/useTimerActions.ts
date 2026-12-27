// What the Timers screen and a timer's card read and do: the rows of the
// copy's timers, and the messages their buttons send.

import type {
  Bridge,
  HouseholdTimer,
  Messages,
  Notification,
} from "@heem/bridge";
import { useCallback, useMemo } from "react";
import {
  type TimerRowData,
  type TimersData,
  timersDataModel,
} from "../../layouts";
import { isSnoozed } from "../overview/sections";
import { useQuiet } from "../quiet/QuietProvider";
import { requestSave } from "../saving/useFormSave";
import type { TimerSheetAction } from "./TimerSheet";
import type { TimersCopy } from "./useTimersCopy";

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

/** The four rows of the layout that can hold a timer's row. */
export function allRows(model: TimersData): TimerRowData[] {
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
 * The timers of the copy as rows, with where each rings. A reminder with a ring
 * notification waiting shows as ringing.
 */
export function useTimerRows(
  copy: TimersCopy,
  now: number,
  notifications: readonly Notification[],
) {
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

  const { isWaiting } = useQuiet();
  const model = useMemo(() => {
    const ringing = new Set<string>();
    for (const entry of rings) {
      const id = entry.timer_ring?.timer_id;
      if (id && byId.get(id)?.timer.kind === "reminder") ringing.add(id);
    }
    const built = timersDataModel(copy.timers, now, ringing);
    const marked = (rows: TimerRowData[]) =>
      rows.map((row) => ({
        ...row,
        waiting: isWaiting((key) => key === `timer:${row.timer_id}`),
      }));
    const placed = (rows: TimerRowData[]) =>
      marked(rows).map((row) => ({
        ...row,
        place: placeOf(byId.get(row.timer_id)),
      }));
    return {
      ...built,
      ringing_timers: placed(built.ringing_timers),
      ringing_alarms: placed(built.ringing_alarms),
      ringing_reminders: marked(built.ringing_reminders),
      timers: placed(built.timers),
      alarms: placed(built.alarms),
      reminders: marked(built.reminders),
    };
  }, [copy.timers, now, rings, byId, placeOf, isWaiting]);

  return { model, byId, rings };
}

/** The writes of a timer's buttons, to the core's copy or a ring notification. */
export function useTimerActions(
  bridge: Bridge,
  byId: ReadonlyMap<string, HouseholdTimer>,
  rings: readonly Notification[],
) {
  const write = useCallback(
    (type: Parameters<Bridge["send"]>[0], body: unknown) => {
      bridge.send(type, body as never);
    },
    [bridge],
  );

  /** What a form saves: true once the core says so. */
  const save = (type: keyof Messages, body: unknown) =>
    requestSave(bridge, type, body);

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

  /** A button of a timer. Edit opens a form, which is the screen's own. */
  const perform = (
    action: Exclude<TimerSheetAction, "edit">,
    timerId: string,
  ) => {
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
        break;
      case "stop":
      case "snooze":
        answerRing(action, timerId);
        break;
    }
  };

  /** The toggle of an alarm: on becomes off and off becomes on. */
  const switchAlarm = (timerId: string) => {
    const entry = byId.get(timerId);
    if (entry?.timer.kind === "alarm") {
      write("device_copy.timer_change", {
        timer_id: timerId,
        switched_on: !entry.switched_on,
      });
    }
  };

  return { save, perform, switchAlarm };
}
