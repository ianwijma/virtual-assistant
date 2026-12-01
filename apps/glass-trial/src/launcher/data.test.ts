import { expect, test } from "vitest";
import { filterRows, makeRows, ROW_COUNT } from "./data";

const rows = makeRows();

test("no query lists every row; the area narrows it", () => {
  expect(filterRows(rows, "", -1).length).toBe(ROW_COUNT);
  expect(filterRows(rows, "", 0).length).toBe(ROW_COUNT / 4);
});

test("every word must match, in any order", () => {
  const hits = filterRows(rows, "timer open", -1);
  expect(hits.length).toBeGreaterThan(0);
  for (const i of hits.subarray(0, 50)) {
    expect(rows.hay[i]).toContain("timer");
    expect(rows.hay[i]).toContain("open");
  }
});

test("falls back to letters in order when nothing contains the text", () => {
  expect(filterRows(rows, "oplst", -1).length).toBeGreaterThan(0);
});
