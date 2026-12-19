import type { Bridge, DeviceRoomLightReadings } from "@heem/bridge";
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

/**
 * The readings the step is worked out from: the lowest and highest light of
 * each stored hour, and the latest. An hour is dated at its end (never after
 * the latest reading), so a first reading late in an hour does not count as a
 * reading from the start of that hour and a day of readings is not claimed
 * early.
 */
export function readingsOf(
  stored: DeviceRoomLightReadings,
  latest: RoomLightReading,
): RoomLightReading[] {
  return [
    ...stored.readings.flatMap((hour) => {
      const measuredAt = Math.min(
        hour.reading_hour_start_ms + hourMs,
        latest.measured_at_ms,
      );
      return [
        { measured_at_ms: measuredAt, lux: hour.lowest_lux },
        { measured_at_ms: measuredAt, lux: hour.highest_lux },
      ];
    }),
    latest,
  ];
}

/**
 * The step of the room light (day, dusk, night, dark) from the light sensor of
 * the Android shell, read every 30 s. Undefined where there is no sensor (a
 * browser), until a day of readings is kept, or when the light barely changes:
 * the caller then follows the hours.
 *
 * Each reading is saved in the device store (`device_copy.room_light_reading_save`),
 * which keeps the lowest and highest of each hour for seven days and answers
 * with them. The stored hours are read when the hook starts, so a restart
 * keeps the days of readings.
 */
export function useRoomLight(bridge: Bridge): IdleDarkness | undefined {
  const [step, setStep] = useState<IdleDarkness | undefined>();
  useEffect(() => {
    let stopped = false;
    let latest: RoomLightReading | undefined;
    const work = (stored: DeviceRoomLightReadings) => {
      if (stopped || latest === undefined) return;
      setStep(roomLightStep(readingsOf(stored, latest), latest.measured_at_ms));
    };
    const read = () => {
      const lux = window.HeemLight?.currentLux();
      if (lux === undefined || !Number.isFinite(lux)) return;
      latest = { measured_at_ms: Date.now(), lux };
      bridge
        .request("device_copy.room_light_reading_save", { lux })
        .then((answer) => work(answer.body as DeviceRoomLightReadings))
        .catch((error) => console.warn("light: could not save", error));
    };
    // The stored hours are read first, so the step is known before the first save answers.
    bridge
      .request("device_copy.room_light_readings_read", {})
      .then((answer) => {
        const lux = window.HeemLight?.currentLux();
        if (lux === undefined || !Number.isFinite(lux)) return;
        latest = { measured_at_ms: Date.now(), lux };
        work(answer.body as DeviceRoomLightReadings);
      })
      .catch((error) => console.warn("light: could not read", error));
    read();
    const timer = window.setInterval(read, roomLightPollMs);
    return () => {
      stopped = true;
      window.clearInterval(timer);
    };
  }, [bridge]);
  return step;
}
