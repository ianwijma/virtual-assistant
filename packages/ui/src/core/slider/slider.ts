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
  // Count in steps with a small epsilon, so 0.3 / 0.1 is 3 and not 2.99999.
  const epsilon = 1e-9;
  const count = Math.round((clamped - min) / step + epsilon);
  // Rounding up may pass the end: the last whole step is the highest value.
  const lastCount = Math.floor((max - min) / step + epsilon);
  const steps = Math.min(count, lastCount);
  // Round to the decimals of the step, the min and the step count together.
  const decimals = Math.max(decimalsOf(step), decimalsOf(min));
  return Number((min + steps * step).toFixed(Math.min(decimals, 12)));
}

function decimalsOf(number: number): number {
  const [mantissa = "", exponent] = String(number).split("e");
  const fraction = (mantissa.split(".")[1] ?? "").length;
  return Math.max(0, fraction - Number(exponent ?? 0));
}
