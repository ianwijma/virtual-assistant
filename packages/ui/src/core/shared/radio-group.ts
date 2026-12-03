/**
 * The index an arrow key moves to: the next enabled part in the direction
 * of `step`, wrapping round at the ends. Stays where it is when every other
 * part is disabled.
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

/**
 * Where a key sends the choice of a radio group: arrows step, Home and End
 * jump to the first and last enabled part. `null` for any other key, or when
 * nothing is enabled.
 */
export function radioKeyTarget(
  key: string,
  disabled: readonly boolean[],
  from: number,
): number | null {
  if (key === "Home" || key === "End") {
    const order = disabled.map((_, index) => index);
    if (key === "End") order.reverse();
    return order.find((index) => !disabled[index]) ?? null;
  }
  const step =
    key === "ArrowRight" || key === "ArrowDown"
      ? 1
      : key === "ArrowLeft" || key === "ArrowUp"
        ? -1
        : 0;
  if (step === 0 || disabled.every(Boolean)) return null;
  return nextEnabledIndex(disabled, from, step);
}

/**
 * The index of the chosen part. One is always chosen: when nothing is, or the
 * kept value is gone from the parts, the first part that is not disabled is.
 * `optionDisabled` is each part's own state, not the whole group's, so a
 * disabled group keeps showing its choice. A controlled value is the owner's
 * word and is never replaced.
 */
export function chosenIndexOf(
  values: readonly string[],
  optionDisabled: readonly boolean[],
  kept: string | undefined,
  controlled: boolean,
): number {
  const keptIndex = kept === undefined ? -1 : values.indexOf(kept);
  if (keptIndex >= 0 || controlled) return keptIndex;
  return optionDisabled.indexOf(false);
}

/** The one part that is a Tab stop: the chosen one, or the first enabled. */
export function radioTabStop(
  disabled: readonly boolean[],
  chosenIndex: number,
): number {
  return chosenIndex >= 0 && !disabled[chosenIndex]
    ? chosenIndex
    : disabled.indexOf(false);
}
