/**
 * The index an arrow key moves to: the next enabled segment in the direction
 * of `step`, wrapping round at the ends. Stays where it is when every other
 * segment is disabled.
 */
export function nextEnabledIndex(
  disabled: readonly boolean[],
  from: number,
  step: 1 | -1,
): number {
  const count = disabled.length;
  for (let moved = 1; moved <= count; moved++) {
    const index = (((from + step * moved) % count) + count) % count;
    if (!disabled[index]) return index;
  }
  return from;
}
