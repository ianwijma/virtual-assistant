/** How far a value is along its range, as a number from 0 to 100. */
export function percentOf(value: number, min: number, max: number): number {
  if (max <= min) return 0;
  const along = ((value - min) / (max - min)) * 100;
  return Math.min(100, Math.max(0, along));
}

/**
 * The value a native range input shows: kept between the ends and on a step
 * counted from `min`. With no value it is the middle of the range. An empty
 * range is `min`.
 */
export function normaliseValue(
  value: number | undefined,
  min: number,
  max: number,
  step: number,
): number {
  if (max <= min) return min;
  const wanted =
    value === undefined || Number.isNaN(value) ? min + (max - min) / 2 : value;
  const clamped = Math.min(max, Math.max(min, wanted));
  if (!(step > 0)) return clamped;
  const snapped = min + Math.round((clamped - min) / step) * step;
  // Rounding up may pass the end: the last whole step is the highest value.
  const last = min + Math.floor((max - min) / step) * step;
  const result = Math.min(snapped, last);
  // Trim the float noise of steps such as 0.1.
  return Number(result.toPrecision(12));
}
