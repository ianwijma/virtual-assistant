/** A box on the screen, as getBoundingClientRect gives it. */
export type Box = { left: number; top: number; width: number; height: number };

/** Where a layer is in its life: shown, shrinking away, or no longer there. */
export type SheetPhase = "open" | "closing" | "gone";

/**
 * The phase of a layer from what the caller asks (`open`) and whether the
 * closing motion has ended (`finished`). A layer that is asked to close stays
 * until the motion is over; one that is asked to open is there at once.
 */
export function sheetPhase(open: boolean, finished: boolean): SheetPhase {
  if (open) return "open";
  return finished ? "gone" : "closing";
}

/**
 * Where the sheet is when it is not yet there or no longer there: out of the
 * opener it grows from and shrinks to, from below when lower, else a little
 * low and small. It is the first keyframe of the opening, the last of the closing.
 */
export function sheetAwayTransform(options: {
  lower?: boolean;
  /** The card or button that was touched. */
  origin?: Box | null;
  /** The sheet itself, in place. */
  end: Box;
}): string {
  const { lower, origin, end } = options;
  if (origin && end.width > 0 && end.height > 0) {
    const x = origin.left + origin.width / 2 - (end.left + end.width / 2);
    const y = origin.top + origin.height / 2 - (end.top + end.height / 2);
    return `translate(${x}px, ${y}px) scale(${origin.width / end.width}, ${origin.height / end.height})`;
  }
  return lower ? "translateY(100%)" : "translateY(var(--s-3)) scale(.94)";
}
