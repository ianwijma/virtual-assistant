import { Bell } from "@heem/assets/icons";
import { expect, test } from "vitest";
import { buildTimelineRows, type TimelineEntry } from "./entries";

// Wednesday 9 December 2026, noon, local time.
const now = new Date(2026, 11, 9, 12, 0).getTime();
const hour = 60 * 60 * 1000;
const day = 24 * hour;

function entry(entryId: string, at: number): TimelineEntry {
  return { entryId, at, title: entryId, icon: Bell };
}

const shape = (rows: ReturnType<typeof buildTimelineRows>) =>
  rows.map((row) =>
    row.type === "day" ? row.label : row.type === "now" ? "NOW" : row.id,
  );

test("coming is above Now, happened below, each newest first, with day labels", () => {
  const rows = buildTimelineRows(
    [
      entry("old", now - hour),
      entry("soon", now + hour),
      entry("later", now + 3 * hour),
      entry("tomorrow", now + day),
      entry("yesterday", now - day),
    ],
    now,
    () => null,
  );
  expect(shape(rows)).toEqual([
    "Tomorrow",
    "tomorrow",
    "Today",
    "later",
    "soon",
    "NOW",
    "old",
    "Yesterday",
    "yesterday",
  ]);
});

test("Today has a label even with nothing coming", () => {
  const rows = buildTimelineRows([entry("old", now - hour)], now, () => null);
  expect(shape(rows)).toEqual(["Today", "NOW", "old"]);
});

test("times are marked coming or happened", () => {
  const rows = buildTimelineRows(
    [entry("soon", now + hour), entry("old", now - hour)],
    now,
    () => null,
  );
  const whens = rows.flatMap((row) => (row.type === "item" ? [row.when] : []));
  expect(whens).toEqual(["coming", "happened"]);
});
