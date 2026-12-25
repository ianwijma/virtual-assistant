import type { Bridge, DeviceTimers, HouseholdTimer } from "@heem/bridge";
import { momentText } from "@heem/screens/layouts";
import { useEffect, useState } from "react";

/** A timer that is running, paused or ringing (a done one is not "running now"). */
export function isRunningNow(timer: HouseholdTimer): boolean {
  return timer.state !== "done";
}

/** The time left in milliseconds: none for a ringing timer, or one with no end. */
export function remainingMs(timer: HouseholdTimer, now: number): number {
  if (timer.state === "ringing") return 0;
  if (timer.state === "paused") return timer.remaining_ms ?? 0;
  const due = timer.timer.next_due_at;
  return due === undefined ? 0 : Math.max(0, due - now);
}

/** "07:12", or "1:02:03" from an hour on. Whole seconds, rounded up. */
export function remainingLabel(milliseconds: number): string {
  const total = Math.ceil(milliseconds / 1000);
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const seconds = total % 60;
  const two = (value: number) => String(value).padStart(2, "0");
  return hours > 0
    ? `${hours}:${two(minutes)}:${two(seconds)}`
    : `${two(minutes)}:${two(seconds)}`;
}

/** The time left, or for an alarm or reminder more than a day ahead its day and time. */
export function timeLabel(timer: HouseholdTimer, now: number): string {
  const due = timer.timer.next_due_at;
  const left = remainingMs(timer, now);
  return timer.timer.kind !== "timer" && due !== undefined && left > 86_400_000
    ? momentText(due, now)
    : remainingLabel(left);
}

/**
 * The device's timers, read again each time the core says they changed, and
 * the time now, ticking each second while `active`.
 */
export function useRunningTimers(
  bridge: Bridge,
  active: boolean,
): { timers: HouseholdTimer[]; now: number } {
  const [timers, setTimers] = useState<HouseholdTimer[]>([]);
  const [now, setNow] = useState(Date.now());

  useEffect(() => {
    let stopped = false;
    const read = () => {
      bridge
        .request("device_copy.timers_read", {})
        .then((answer) => {
          // A failed read (`device_copy.read_failed`) has no list: keep the last one.
          if (answer.type !== "device_copy.timers") {
            console.warn("launcher: could not read timers", answer.body);
            return;
          }
          if (!stopped) setTimers((answer.body as DeviceTimers).timers ?? []);
        })
        .catch((error) =>
          console.warn("launcher: could not read timers", error),
        );
    };
    read();
    const stop = bridge.on("device_copy.timers_changed", read);
    return () => {
      stopped = true;
      stop();
    };
  }, [bridge]);

  useEffect(() => {
    if (!active) return;
    setNow(Date.now());
    const tick = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(tick);
  }, [active]);

  return { timers, now };
}
