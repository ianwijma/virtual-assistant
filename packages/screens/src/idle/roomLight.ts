import type { IdleDarkness } from "./darkness";

/** One measure of the light in the room, in lux. */
export type RoomLightReading = { measured_at_ms: number; lux: number };

const hourMs = 60 * 60 * 1000;

/** Readings older than this drop out: the lowest and highest are of the last seven days. */
export const roomLightWindowMs = 7 * 24 * hourMs;

/** The tablet follows the hours until its oldest kept reading is this old. */
export const roomLightMinimumSpanMs = 24 * hourMs;

/**
 * The highest light must be at least this many times the lowest (both as
 * lux + 1) to be divided into four steps. A closer range has no day and night
 * to tell apart, so the hours are followed.
 */
export const roomLightMinimumRatio = 2;

/** From the top of the range: day, dusk, night, dark. */
const stepsFromBrightest: IdleDarkness[] = ["day", "dusk", "night", "dark"];

/**
 * How dark the room is, by the light measured over the last seven days. The
 * range from the lowest to the highest light is divided into four equal parts
 * on a logarithmic scale (log of lux + 1): the brightest part is day, then
 * dusk, night, and the lowest part is dark. The latest reading picks the step.
 * The window rolls, so the steps are worked out again with every call.
 *
 * Returns undefined when the caller should follow the hours: before a day of
 * readings, or when the range is too narrow to divide.
 */
export function roomLightStep(
  readings: readonly RoomLightReading[],
  nowMs: number,
): IdleDarkness | undefined {
  const kept = readings.filter(
    (reading) =>
      Number.isFinite(reading.lux) &&
      reading.lux >= 0 &&
      reading.measured_at_ms > nowMs - roomLightWindowMs &&
      reading.measured_at_ms <= nowMs,
  );
  if (kept.length === 0) return undefined;
  const oldest = Math.min(...kept.map((reading) => reading.measured_at_ms));
  if (nowMs - oldest < roomLightMinimumSpanMs) return undefined;

  const scale = kept.map((reading) => Math.log(reading.lux + 1));
  const lowest = Math.min(...scale);
  const highest = Math.max(...scale);
  if (highest - lowest < Math.log(roomLightMinimumRatio)) return undefined;

  const latest = kept.reduce((newest, reading) =>
    reading.measured_at_ms > newest.measured_at_ms ? reading : newest,
  );
  const position = (Math.log(latest.lux + 1) - lowest) / (highest - lowest);
  const fromBrightest = Math.min(
    stepsFromBrightest.length - 1,
    Math.floor((1 - position) * stepsFromBrightest.length),
  );
  return stepsFromBrightest[fromBrightest];
}
