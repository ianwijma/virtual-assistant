import { Alarm, Bell, type Icon, Timer } from "@heem/assets/icons";
import type {
  Bridge,
  DeviceTimers,
  HouseholdTimer,
  TimerKind,
} from "@heem/bridge";
import type { TimelineEntry } from "@heem/screens";
import { useEffect, useState } from "react";

const kindIcons: Record<TimerKind, Icon> = {
  timer: Timer,
  alarm: Alarm,
  reminder: Bell,
};
const kindWords: Record<TimerKind, string> = {
  timer: "Timer",
  alarm: "Alarm",
  reminder: "Reminder",
};

/** A timer, alarm or reminder that will ring, as a Timeline entry. */
export function timerEntry(item: HouseholdTimer): TimelineEntry | undefined {
  const at = item.timer.next_due_at;
  if (at === undefined) return undefined;
  return {
    entryId: `timer-${item.timer.timer_id}`,
    at,
    title: item.timer.label || kindWords[item.timer.kind],
    text: kindWords[item.timer.kind],
    icon: kindIcons[item.timer.kind],
  };
}

/**
 * The device's timers, alarms and reminders as Timeline entries. Read at
 * start and again each time the core says they changed.
 */
export function useTimerEntries(bridge: Bridge): TimelineEntry[] {
  const [entries, setEntries] = useState<TimelineEntry[]>([]);
  useEffect(() => {
    let stopped = false;
    const read = () => {
      bridge
        .request("device_copy.timers_read", {})
        .then((answer) => {
          if (stopped) return;
          const body = answer.body as DeviceTimers;
          setEntries(
            body.timers
              .map(timerEntry)
              .filter((entry): entry is TimelineEntry => entry !== undefined),
          );
        })
        .catch((error) => console.warn("timers: could not read", error));
    };
    read();
    const stop = bridge.on("device_copy.timers_changed", read);
    return () => {
      stopped = true;
      stop();
    };
  }, [bridge]);
  return entries;
}
