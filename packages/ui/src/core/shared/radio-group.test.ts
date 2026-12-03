import { describe, expect, it } from "vitest";
import {
  chosenIndexOf,
  nextEnabledIndex,
  radioKeyTarget,
  radioTabStop,
} from "./radio-group";

describe("chosenIndexOf", () => {
  const values = ["a", "b", "c"];

  it("keeps the kept value", () => {
    expect(chosenIndexOf(values, [false, false, false], "b", false)).toBe(1);
  });

  it("falls back to the first enabled part when uncontrolled", () => {
    expect(chosenIndexOf(values, [true, false, false], undefined, false)).toBe(
      1,
    );
    expect(chosenIndexOf(values, [false, false, false], "gone", false)).toBe(0);
  });

  it("leaves a controlled value alone", () => {
    expect(chosenIndexOf(values, [false, false, false], "gone", true)).toBe(-1);
  });
});

describe("nextEnabledIndex", () => {
  it("moves one step and wraps round", () => {
    const none = [false, false, false];
    expect(nextEnabledIndex(none, 0, 1)).toBe(1);
    expect(nextEnabledIndex(none, 2, 1)).toBe(0);
    expect(nextEnabledIndex(none, 0, -1)).toBe(2);
  });

  it("skips a disabled part", () => {
    expect(nextEnabledIndex([false, true, false], 0, 1)).toBe(2);
    expect(nextEnabledIndex([false, true, false], 2, -1)).toBe(0);
  });

  it("stays when nothing else is enabled", () => {
    expect(nextEnabledIndex([false, true, true], 0, 1)).toBe(0);
  });
});

describe("radioKeyTarget", () => {
  const off = [true, false, false, true];

  it("steps with the arrows, skipping disabled parts", () => {
    expect(radioKeyTarget("ArrowRight", off, 2)).toBe(1);
    expect(radioKeyTarget("ArrowLeft", off, 1)).toBe(2);
  });

  it("jumps with Home and End to an enabled part", () => {
    expect(radioKeyTarget("Home", off, 2)).toBe(1);
    expect(radioKeyTarget("End", off, 1)).toBe(2);
  });

  it("ignores other keys and a fully disabled group", () => {
    expect(radioKeyTarget("a", off, 1)).toBeNull();
    expect(radioKeyTarget("ArrowRight", [true, true], 0)).toBeNull();
    expect(radioKeyTarget("Home", [true, true], 0)).toBeNull();
  });
});

describe("radioTabStop", () => {
  it("is the chosen part, or the first enabled one", () => {
    expect(radioTabStop([false, false, false], 2)).toBe(2);
    expect(radioTabStop([true, false, false], -1)).toBe(1);
    expect(radioTabStop([true, false, false], 0)).toBe(1);
  });
});
