// The keyboard of the launcher head: where the keyboard is (the line or a
// chip), and what Tab, Left, Right and Esc do. No DOM here.

/** The keyboard is in the line, or on the chip at this place (All is last). */
export type HeadFocus = "line" | number;

export type HeadKey = "Tab" | "ArrowLeft" | "ArrowRight";

/**
 * Where the keyboard goes for a key, or `undefined` when the key is not the
 * head's. Tab goes from the line to the first chip, on through the chips and
 * from the last one back to the line, or with `goesOn` out of the head, into
 * what is under it. Shift Tab goes back the same way. Left and Right move
 * between the chips and do not wrap.
 */
export function nextFocus(
  from: HeadFocus,
  key: string,
  shift: boolean,
  chipCount: number,
  goesOn = false,
): HeadFocus | undefined {
  if (chipCount < 1) return undefined;
  const last = chipCount - 1;
  if (key === "Tab") {
    if (from === "line") return shift ? undefined : 0;
    if (shift) return from === 0 ? "line" : from - 1;
    if (from === last) return goesOn ? undefined : "line";
    return from + 1;
  }
  if (from === "line") return undefined;
  if (key === "ArrowLeft") return Math.max(0, from - 1);
  if (key === "ArrowRight") return Math.min(last, from + 1);
  return undefined;
}

export type EscapeStep = "clear-words" | "leave-area" | "close";

/** Esc steps back one level: it clears the words, then leaves the area, then closes. */
export function escapeStep(words: string, areaOpen: boolean): EscapeStep {
  if (words !== "") return "clear-words";
  return areaOpen ? "leave-area" : "close";
}
