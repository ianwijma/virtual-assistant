import { describe, expect, it } from "vitest";
import {
  angleFromPoint,
  handleNudges,
  hueAfterKey,
  wrapHue,
} from "./colour-wheel";

describe("colour wheel", () => {
  it("reads the hue under a point: 0 at the top, clockwise", () => {
    const centre = { x: 100, y: 100 };
    expect(angleFromPoint(centre, { x: 100, y: 20 })).toBe(0);
    expect(angleFromPoint(centre, { x: 180, y: 100 })).toBe(90);
    expect(angleFromPoint(centre, { x: 100, y: 180 })).toBe(180);
    expect(angleFromPoint(centre, { x: 20, y: 100 })).toBe(270);
  });

  it("moves 5 degrees on an arrow key and 20 with Shift", () => {
    expect(hueAfterKey(5, "ArrowRight", false)).toBe(10);
    expect(hueAfterKey(5, "ArrowUp", false)).toBe(10);
    expect(hueAfterKey(5, "ArrowLeft", false)).toBe(0);
    expect(hueAfterKey(5, "ArrowRight", true)).toBe(25);
    expect(hueAfterKey(5, "ArrowDown", true)).toBe(345);
    expect(hueAfterKey(5, "a", false)).toBeUndefined();
  });

  it("goes round the ring", () => {
    expect(wrapHue(360)).toBe(0);
    expect(wrapHue(-5)).toBe(355);
    expect(hueAfterKey(358, "ArrowRight", false)).toBe(3);
  });

  it("draws two close handles aside, and leaves far ones", () => {
    expect(handleNudges(20, 30)).toEqual([-12, 12]);
    expect(handleNudges(30, 20)).toEqual([12, -12]);
    expect(handleNudges(5, 75)).toEqual([0, 0]);
  });
});
