// The pure parts of the launcher foot: which hints a view shows.

/** One key hint: the key or the keys of a chord, and what they do. */
export type FootHint = {
  keys: string | string[];
  label: string;
};

const enter = "↵";

/** The views of the launcher that have their own words for the hints. */
export type FootView = "settings" | "talking";

/**
 * The hints of the settings and of talking, most important first. The settings
 * have no panel of more actions; Esc first clears a typed search, then goes
 * back. Talking has Enter send. A new line (Shift with Enter) gets no hint.
 */
export function hintsOfView(view: FootView, searchTyped = false): FootHint[] {
  if (view === "talking") {
    return [
      { keys: enter, label: "Send" },
      { keys: "Esc", label: "Back" },
    ];
  }
  return [
    { keys: enter, label: "Open" },
    { keys: "Esc", label: searchTyped ? "Clear" : "Back" },
  ];
}

/**
 * How many hints fit, when the hints drop from the end: the least important
 * goes first and the first (Enter) stays. `widths` are the widths of the
 * hints, most important first; `room` is the width they may take.
 */
export function hintsThatFit(
  widths: number[],
  room: number,
  gap: number,
): number {
  let used = 0;
  let count = 0;
  for (const width of widths) {
    used += (count === 0 ? 0 : gap) + width;
    if (used > room) break;
    count += 1;
  }
  return Math.max(count, Math.min(1, widths.length));
}
