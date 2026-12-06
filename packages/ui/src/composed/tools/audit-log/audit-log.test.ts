import { describe, expect, it } from "vitest";
import { clearedFilters, hasFilter } from "./audit-log";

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
