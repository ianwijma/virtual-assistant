import { describe, expect, it } from "vitest";
import { nextEnabledIndex } from "./segmented";

describe("nextEnabledIndex", () => {
  it("moves one step and wraps round", () => {
    const none = [false, false, false];
    expect(nextEnabledIndex(none, 0, 1)).toBe(1);
    expect(nextEnabledIndex(none, 2, 1)).toBe(0);
    expect(nextEnabledIndex(none, 0, -1)).toBe(2);
  });

  it("skips a disabled segment", () => {
    expect(nextEnabledIndex([false, true, false], 0, 1)).toBe(2);
    expect(nextEnabledIndex([false, true, false], 2, -1)).toBe(0);
  });

  it("stays when nothing else is enabled", () => {
    expect(nextEnabledIndex([false, true, true], 0, 1)).toBe(0);
  });
});
