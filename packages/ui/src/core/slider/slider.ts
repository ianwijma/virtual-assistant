/** How far a value is along its range, as a number from 0 to 100. */
export function percentOf(value: number, min: number, max: number): number {
  if (max <= min) return 0;
  const along = ((value - min) / (max - min)) * 100;
  return Math.min(100, Math.max(0, along));
}
