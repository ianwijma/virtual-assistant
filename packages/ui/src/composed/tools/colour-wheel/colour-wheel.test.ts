import { describe, expect, it } from "vitest";
import {
  angleFromPoint,
  handleNudges,
  hexOfOklch,
  hueAfterKey,
  hueDistance,
  hueOfHex,
  lightDarkCss,
  mainColour,
  mainColourPair,
  secondColourPair,
  wrapHue,
} from "./colour-wheel";

const hexPattern = /^#[0-9a-f]{6}$/;

describe("colour wheel hex colours", () => {
  it("gives valid hex for every hue, both pairs", () => {
    for (let hue = 0; hue < 360; hue++) {
      for (const pair of [mainColourPair(hue), secondColourPair(hue)]) {
        expect(pair.light).toMatch(hexPattern);
        expect(pair.dark).toMatch(hexPattern);
      }
    }
  });

  it("keeps the hue through the hex", () => {
    for (let hue = 0; hue < 360; hue++) {
      expect(
        hueDistance(hueOfHex(mainColourPair(hue).light), hue),
      ).toBeLessThanOrEqual(2);
    }
  });

  it("converts a known in-gamut colour", () => {
    const close = (hex: string, expected: number[]) => {
      for (const [i, at] of [1, 3, 5].entries()) {
        const channel = Number.parseInt(hex.slice(at, at + 2), 16);
        expect(Math.abs(channel - expected[i])).toBeLessThanOrEqual(1);
      }
    };
    close(hexOfOklch(1, 0, 0), [255, 255, 255]);
    close(hexOfOklch(0.628, 0.2577, 29.23), [255, 0, 0]);
  });

  it("draws what is saved", () => {
    const pair = mainColourPair(40);
    expect(mainColour(40)).toBe(lightDarkCss(pair));
    expect(lightDarkCss(pair)).toBe(`light-dark(${pair.light}, ${pair.dark})`);
  });
});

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
