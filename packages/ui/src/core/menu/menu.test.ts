import { describe, expect, it } from "vitest";
import { matchTyped, nextMenuIndex } from "./menu";

const gap = [false, true, false, false];

describe("nextMenuIndex", () => {
  it("skips disabled items and wraps", () => {
    expect(nextMenuIndex(gap, 0, "ArrowDown")).toBe(2);
    expect(nextMenuIndex(gap, 3, "ArrowDown")).toBe(0);
    expect(nextMenuIndex(gap, 0, "ArrowUp")).toBe(3);
    expect(nextMenuIndex(gap, 2, "ArrowUp")).toBe(0);
  });

  it("starts at the ends from no item", () => {
    expect(nextMenuIndex(gap, -1, "ArrowDown")).toBe(0);
    expect(nextMenuIndex(gap, -1, "ArrowUp")).toBe(3);
  });

  it("goes to the first and last enabled item", () => {
    expect(nextMenuIndex([true, false, false, true], 2, "Home")).toBe(1);
    expect(nextMenuIndex([true, false, false, true], 1, "End")).toBe(2);
  });

  it("stays when nothing can be reached", () => {
    expect(nextMenuIndex([true, true], 1, "ArrowDown")).toBe(1);
    expect(nextMenuIndex([true, true], -1, "Home")).toBe(-1);
  });
});

describe("matchTyped", () => {
  const labels = ["Dutch", "English", "German", "Greek"];
  const none = [false, false, false, false];

  it("finds the next item by its first letters", () => {
    expect(matchTyped(labels, none, 0, "e")).toBe(1);
    expect(matchTyped(labels, none, 0, "gr")).toBe(3);
  });

  it("walks through items with one first letter", () => {
    expect(matchTyped(labels, none, 2, "g")).toBe(3);
    expect(matchTyped(labels, none, 3, "g")).toBe(2);
  });

  it("stays when nothing matches or the match is disabled", () => {
    expect(matchTyped(labels, none, 0, "x")).toBe(0);
    expect(matchTyped(labels, [false, true, false, false], 0, "e")).toBe(0);
  });
});
