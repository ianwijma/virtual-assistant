import type { ReactNode } from "react";

/** An item on the rail: what is coming (above Now) or what happened (below). */
export type TimelineItemRow = {
  type: "item";
  id: string;
  /** Coming items are at full strength, happened ones are dimmed. */
  when: "coming" | "happened";
  /** The time at the left, such as "19:30". */
  time: string;
  /** The card of the item. Cards are another part's. */
  card: ReactNode;
  /**
   * A change that waits to be sent, while home cannot be reached. It sits
   * among what happened, at the time it was made, and is not dimmed.
   */
  waiting?: boolean;
};

/** The label of a day, in the card column. */
export type TimelineDayRow = {
  type: "day";
  id: string;
  /** "Tomorrow", "Today", "Yesterday", or the date. */
  label: string;
};

/** The Now mark. A card of what is running now takes the place of its thin line. */
export type TimelineNowRow = {
  type: "now";
  id: string;
  running?: ReactNode;
};

export type TimelineRow = TimelineItemRow | TimelineDayRow | TimelineNowRow;

export const nothingToday =
  "Nothing has happened today, and nothing is coming.";
export const nothingYet = "Nothing has happened yet today.";

/**
 * The sentence under Now. Both sides empty: one sentence for both. Only what
 * happened empty: "Nothing has happened yet today." Only what is coming
 * empty, or neither: nothing is said. Today is what lies between the day
 * labels around Now.
 */
export function emptyDayLine(rows: TimelineRow[]): string | null {
  const nowAt = rows.findIndex((row) => row.type === "now");
  if (nowAt < 0) return null;
  const hasItem = (part: TimelineRow[]) =>
    part.some((row) => row.type === "item");
  let from = nowAt;
  while (from > 0 && rows[from - 1].type !== "day") from -= 1;
  // The label of Today itself is the day row just before the coming items.
  let to = nowAt + 1;
  while (to < rows.length && rows[to].type !== "day") to += 1;
  const comingEmpty = !hasItem(rows.slice(from, nowAt));
  const happenedEmpty = !hasItem(rows.slice(nowAt + 1, to));
  if (!happenedEmpty) return null;
  return comingEmpty ? nothingToday : nothingYet;
}
