import {
  type IdleDarkness,
  type RoomLightReading,
  roomLightStep,
} from "@heem/screens";
import { useEffect, useState } from "react";

declare global {
  interface Window {
    /** Added by the Android shell (MainActivity). Absent in a browser. */
    HeemLight?: { currentLux(): number };
  }
}

/** How often the light sensor is read. */
export const roomLightPollMs = 30_000;

const hourMs = 60 * 60 * 1000;
const weekMs = 7 * 24 * hourMs;

/** The lowest and highest light of one hour, each with when it was measured. */
type HourOfLight = {
  hour_starts_at_ms: number;
  lowest: RoomLightReading;
  highest: RoomLightReading;
};

/** Adds one measure to the hours kept; drops the hours older than a week (at most 169 stay). */
export function addToHours(
  hours: readonly HourOfLight[],
  reading: RoomLightReading,
): HourOfLight[] {
  const hourStart = Math.floor(reading.measured_at_ms / hourMs) * hourMs;
  const kept = hours.filter(
    (hour) => hour.hour_starts_at_ms > reading.measured_at_ms - weekMs - hourMs,
  );
  const last = kept[kept.length - 1];
  if (last === undefined || last.hour_starts_at_ms !== hourStart) {
    return [
      ...kept,
      { hour_starts_at_ms: hourStart, lowest: reading, highest: reading },
    ];
  }
  return [
    ...kept.slice(0, -1),
    {
      ...last,
      lowest: reading.lux < last.lowest.lux ? reading : last.lowest,
      highest: reading.lux > last.highest.lux ? reading : last.highest,
    },
  ];
}

/** The readings the step is worked out from: each hour's lowest and highest, and the latest. */
export function readingsOf(
  hours: readonly HourOfLight[],
  latest: RoomLightReading,
): RoomLightReading[] {
  return [...hours.flatMap((hour) => [hour.lowest, hour.highest]), latest];
}

/**
 * The step of the room light (day, dusk, night, dark) from the light sensor of
 * the Android shell, read every 30 s. Undefined where there is no sensor (a
 * browser), until a day of readings is kept, or when the light barely changes:
 * the caller then follows the hours.
 *
 * The hours are kept in memory, forgotten on restart; the table for it waits
 * for the owner (see architect QUESTION). A restart so starts the day of
 * readings again, and the hours are followed meanwhile.
 */
export function useRoomLight(): IdleDarkness | undefined {
  const [step, setStep] = useState<IdleDarkness | undefined>();
  useEffect(() => {
    let hours: HourOfLight[] = [];
    const read = () => {
      const lux = window.HeemLight?.currentLux();
      if (lux === undefined || !Number.isFinite(lux)) return;
      const reading = { measured_at_ms: Date.now(), lux };
      hours = addToHours(hours, reading);
      setStep(
        roomLightStep(readingsOf(hours, reading), reading.measured_at_ms),
      );
    };
    read();
    const timer = window.setInterval(read, roomLightPollMs);
    return () => window.clearInterval(timer);
  }, []);
  return step;
}
