import { describe, expect, it } from "vitest";
import { type StretchOptions, stretchFrames } from "./tab-line";

const base: StretchOptions = {
  from: 20,
  to: 120,
  width: 16,
  pass: 4,
  fast: 0.14,
  base: 0.24,
  ease: [0.2, 0, 0, 1],
};

const left = (transform: string) =>
  Number(transform.replace("translateX(", "").replace("px)", ""));

describe("stretchFrames", () => {
  it("starts on the old place and ends on the new one at its own width", () => {
    for (const options of [base, { ...base, from: 120, to: 20 }]) {
      const frames = stretchFrames(options);
      const first = frames[0];
      const last = frames[frames.length - 1];
      expect(left(first.transform)).toBeCloseTo(options.from);
      expect(Number.parseFloat(first.width)).toBeCloseTo(16, 5);
      expect(left(last.transform)).toBeCloseTo(options.to, 1);
      expect(Number.parseFloat(last.width)).toBeCloseTo(16, 1);
    }
  });

  it("starts from the width it has when interrupted and settles at its own", () => {
    for (const options of [base, { ...base, from: 120, to: 20 }]) {
      const frames = stretchFrames({ ...options, fromWidth: 40 });
      const first = frames[0];
      const last = frames[frames.length - 1];
      expect(left(first.transform)).toBeCloseTo(options.from);
      expect(Number.parseFloat(first.width)).toBeCloseTo(40, 5);
      expect(left(last.transform)).toBeCloseTo(options.to, 1);
      expect(Number.parseFloat(last.width)).toBeCloseTo(16, 1);
    }
  });

  it("stretches in between and its head passes the new place", () => {
    const frames = stretchFrames(base);
    const widest = Math.max(...frames.map((f) => Number.parseFloat(f.width)));
    expect(widest).toBeGreaterThan(16 + 40);
    const headReach = Math.max(
      ...frames.map((f) => left(f.transform) + Number.parseFloat(f.width)),
    );
    expect(headReach).toBeGreaterThan(base.to + base.width);
  });
});
