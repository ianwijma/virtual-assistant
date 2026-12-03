import { describe, expect, it } from "vitest";
import { percentOf } from "./slider";

describe("percentOf", () => {
  it("gives the place of a value in its range", () => {
    expect(percentOf(60, 0, 100)).toBe(60);
    expect(percentOf(5, 0, 10)).toBe(50);
    expect(percentOf(-10, -20, 20)).toBe(25);
  });

  it("stays between 0 and 100", () => {
    expect(percentOf(-5, 0, 100)).toBe(0);
    expect(percentOf(140, 0, 100)).toBe(100);
  });

  it("is 0 for an empty range", () => {
    expect(percentOf(3, 3, 3)).toBe(0);
  });
});
