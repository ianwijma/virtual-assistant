export type MenuMoveKey = "ArrowDown" | "ArrowUp" | "Home" | "End";

/**
 * The item a key moves to. `from` is the item that has the focus, or -1 when
 * none has. Arrows wrap round at the ends, Home and End go to the first and
 * last enabled item. Stays where it is when every item is disabled.
 */
export function nextMenuIndex(
  disabled: readonly boolean[],
  from: number,
  key: MenuMoveKey,
): number {
  const count = disabled.length;
  const enabled = (index: number) => !disabled[index];
  if (key === "Home") {
    const first = disabled.findIndex((_, index) => enabled(index));
    return first === -1 ? from : first;
  }
  if (key === "End") {
    for (let index = count - 1; index >= 0; index--) {
      if (enabled(index)) return index;
    }
    return from;
  }
  const step = key === "ArrowDown" ? 1 : -1;
  // From no item, the first arrow lands on the first (down) or last (up) one.
  const start = from === -1 ? (step === 1 ? -1 : count) : from;
  for (let moved = 1; moved <= count; moved++) {
    const index = (((start + step * moved) % count) + count) % count;
    if (enabled(index)) return index;
  }
  return from;
}

/**
 * The item a typed letter, or a few typed letters, moves to: the next enabled
 * item whose label starts with them, ignoring capitals. One letter typed again
 * and again walks through the items that start with it. Stays where it is when
 * nothing matches.
 */
export function matchTyped(
  labels: readonly string[],
  disabled: readonly boolean[],
  from: number,
  typed: string,
): number {
  const count = labels.length;
  const word = typed.toLowerCase();
  const repeated = word.length > 1 && [...word].every((c) => c === word[0]);
  const prefix = repeated ? word[0] : word;
  // A longer word may keep the item it is on; one letter moves on.
  const first = prefix.length > 1 ? 0 : 1;
  for (let moved = first; moved <= count; moved++) {
    const index = (((from + moved) % count) + count) % count;
    if (!disabled[index] && labels[index].toLowerCase().startsWith(prefix)) {
      return index;
    }
  }
  return from;
}
