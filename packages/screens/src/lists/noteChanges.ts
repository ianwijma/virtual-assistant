import type { HouseholdList } from "@heem/bridge";

export type LineChange =
  | { what: "edit"; itemId: string; text: string }
  | { what: "remove"; itemId: string }
  | { what: "add"; text: string };

/**
 * The fewest changes that turn a note's lines into the text of its edit form.
 * A line keeps its id while it stays, is reworded in place, or is removed. A new
 * line can only be added at the end, so a line put in between rewords those
 * after it. Empty lines are not kept, as a list holds none.
 */
export function lineChanges(
  lines: Pick<HouseholdList["lines"][number], "item_id" | "item_text">[],
  text: string,
): LineChange[] {
  const wanted = text
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean);
  const before = lines.length;
  const after = wanted.length;
  // cost[i][j]: the changes from old line i on to wanted line j on.
  const cost = Array.from({ length: before + 1 }, () =>
    new Array<number>(after + 1).fill(0),
  );
  const at = (i: number, j: number) => cost[i]?.[j] ?? 0;
  const keep = (i: number, j: number) =>
    at(i + 1, j + 1) + (lines[i]?.item_text === wanted[j] ? 0 : 1);
  for (let i = before; i >= 0; i--) {
    for (let j = after; j >= 0; j--) {
      const row = cost[i] as number[];
      if (i === before) row[j] = after - j;
      else if (j === after) row[j] = before - i;
      else row[j] = Math.min(keep(i, j), at(i + 1, j) + 1);
    }
  }
  const changes: LineChange[] = [];
  let j = 0;
  lines.forEach((line, i) => {
    if (j < after && at(i, j) === keep(i, j)) {
      const next = wanted[j] as string;
      if (next !== line.item_text) {
        changes.push({ what: "edit", itemId: line.item_id, text: next });
      }
      j++;
    } else {
      changes.push({ what: "remove", itemId: line.item_id });
    }
  });
  for (const added of wanted.slice(j)) {
    changes.push({ what: "add", text: added });
  }
  return changes;
}
