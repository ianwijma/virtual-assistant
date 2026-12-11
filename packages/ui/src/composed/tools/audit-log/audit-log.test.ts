import { describe, expect, it } from "vitest";
import { canUndo, clearedFilters, hasFilter } from "./audit-log";

describe("undo button", () => {
  it("is on a change and on an undo, not on an undone entry", () => {
    expect(canUndo("change")).toBe(true);
    expect(canUndo("undo")).toBe(true);
    expect(canUndo("undone")).toBe(false);
  });
});

describe("audit log filters", () => {
  const filters = [{ name: "Person", value: "Alex" }, { name: "Any time" }];

  it("shows Clear only while a filter is set", () => {
    expect(hasFilter(filters)).toBe(true);
    expect(hasFilter(clearedFilters(filters))).toBe(false);
  });

  it("keeps the names when cleared", () => {
    expect(clearedFilters(filters).map((f) => f.name)).toEqual([
      "Person",
      "Any time",
    ]);
  });
});
