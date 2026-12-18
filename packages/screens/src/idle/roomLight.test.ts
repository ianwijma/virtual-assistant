import { describe, expect, it } from "vitest";
import { type RoomLightReading, roomLightStep } from "./roomLight";

const hour = 60 * 60 * 1000;
const now = 10 * 24 * hour;

/** A night reading and a day reading, `age` hours ago, then the latest. */
function readings(
  oldestHoursAgo: number,
  latestLux: number,
): RoomLightReading[] {
  return [
    { measured_at_ms: now - oldestHoursAgo * hour, lux: 0 },
    { measured_at_ms: now - (oldestHoursAgo / 2) * hour, lux: 999 },
    { measured_at_ms: now, lux: latestLux },
  ];
}

describe("roomLightStep", () => {
  it("is undefined before a day of readings", () => {
    expect(roomLightStep(readings(23, 500), now)).toBeUndefined();
    expect(roomLightStep([], now)).toBeUndefined();
  });

  it("divides the range into day, dusk, night and dark", () => {
    // Range is log(1)..log(1000): quarters at 5.6, 31.6, 177.8 lux.
    expect(roomLightStep(readings(30, 900), now)).toBe("day");
    expect(roomLightStep(readings(30, 100), now)).toBe("dusk");
    expect(roomLightStep(readings(30, 15), now)).toBe("night");
    expect(roomLightStep(readings(30, 2), now)).toBe("dark");
    expect(roomLightStep(readings(30, 0), now)).toBe("dark");
    expect(roomLightStep(readings(30, 999), now)).toBe("day");
  });

  it("is undefined when the range is zero and cannot be divided", () => {
    const flat = [
      { measured_at_ms: now - 30 * hour, lux: 100 },
      { measured_at_ms: now, lux: 100 },
    ];
    expect(roomLightStep(flat, now)).toBeUndefined();
  });

  it("divides a narrow measured range too", () => {
    const narrow = [
      { measured_at_ms: now - 30 * hour, lux: 1 },
      { measured_at_ms: now - 10 * hour, lux: 2 },
      { measured_at_ms: now, lux: 1 },
    ];
    expect(roomLightStep(narrow, now)).toBe("dark");
  });

  it("drops readings older than seven days, so the steps roll", () => {
    const withOldBright = [
      { measured_at_ms: now - 8 * 24 * hour, lux: 10000 },
      { measured_at_ms: now - 30 * hour, lux: 0 },
      { measured_at_ms: now - 20 * hour, lux: 100 },
      { measured_at_ms: now, lux: 100 },
    ];
    // The 10000 lux reading is gone: 100 lux is the top of the range.
    expect(roomLightStep(withOldBright, now)).toBe("day");
    // With it inside the window, the same 100 lux is only dusk or darker.
    const insideWindow = [
      { measured_at_ms: now - 6 * 24 * hour, lux: 10000 },
      ...withOldBright.slice(1),
    ];
    expect(roomLightStep(insideWindow, now)).toBe("dusk");
  });
});
