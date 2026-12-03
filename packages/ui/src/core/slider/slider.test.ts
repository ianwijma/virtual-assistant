import { describe, expect, it } from "vitest";
import { normaliseValue, percentOf } from "./slider";

describe("normaliseValue", () => {
  it("defaults to the middle of the range, on a step", () => {
    expect(normaliseValue(undefined, 0, 100, 1)).toBe(50);
    expect(normaliseValue(undefined, 0, 10, 1)).toBe(5);
    expect(normaliseValue(undefined, 0, 5, 1)).toBe(3);
  });

  it("keeps the value between the ends", () => {
    expect(normaliseValue(-4, 0, 10, 1)).toBe(0);
    expect(normaliseValue(40, 0, 10, 1)).toBe(10);
  });

  it("snaps to a step counted from min and never passes max", () => {
    expect(normaliseValue(7, 2, 20, 5)).toBe(7);
    expect(normaliseValue(8, 2, 20, 5)).toBe(7);
    expect(normaliseValue(20, 2, 20, 5)).toBe(17);
    expect(normaliseValue(0.3, 0, 1, 0.1)).toBe(0.3);
  });

  it("is exact at a decimal end", () => {
    expect(normaliseValue(0.3, 0, 0.3, 0.1)).toBe(0.3);
    expect(normaliseValue(0.9, 0, 0.3, 0.1)).toBe(0.3);
    expect(normaliseValue(0.7, 0.1, 0.7, 0.2)).toBe(0.7);
  });

  it("rounds a half step up through float noise", () => {
    expect(normaliseValue(0.15, 0, 1, 0.1)).toBe(0.2);
    expect(normaliseValue(-0.05, -1, 1, 0.1)).toBeCloseTo(0, 10);
  });

  it("is min for an empty range", () => {
    expect(normaliseValue(9, 4, 4, 1)).toBe(4);
  });
});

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
