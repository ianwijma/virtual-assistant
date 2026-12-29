import type { DeviceRoomLightReadings } from "@heem/bridge";
import { roomLightStep } from "@heem/screens";
import { expect, test } from "vitest";
import { readingsOf } from "./useRoomLight";

const hour = 60 * 60 * 1000;

function stored(starts: number[]): DeviceRoomLightReadings {
  return {
    readings: starts.map((start) => ({
      reading_hour_start_ms: start,
      lowest_lux: 5,
      highest_lux: 500,
    })),
  } as DeviceRoomLightReadings;
}

test("an hour is counted from its end, so a day of readings is not claimed early", () => {
  const start = 12 * hour;
  // The first reading came at 12:59; now is 23 h later, at 11:59 the next day.
  const now = start + 59 * 60_000 + 23 * hour;
  const latest = { measured_at_ms: now, lux: 5 };
  const hours = Array.from({ length: 24 }, (_, index) => start + index * hour);
  expect(roomLightStep(readingsOf(stored(hours), latest), now)).toBeUndefined();
  // A day after the end of the first hour, the step is known.
  const later = start + hour + 24 * hour;
  const laterLatest = { measured_at_ms: later, lux: 5 };
  expect(
    roomLightStep(readingsOf(stored(hours), laterLatest), later),
  ).toBeDefined();
});
