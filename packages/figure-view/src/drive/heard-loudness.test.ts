import { describe, expect, it } from "vitest";
import { HeardLoudness } from "./heard-loudness";

const RATE = 16000;

describe("HeardLoudness", () => {
  it("gives the loudness of the 20 ms just heard", () => {
    const loudness = new HeardLoudness();
    // From 1.00 s: loud, a pause, loud.
    loudness.report(16000, [0.4, 0, 0.2]);
    expect(loudness.at(1.02, RATE)).toBe(0.4);
    expect(loudness.at(1.04, RATE)).toBe(0);
    expect(loudness.at(1.06, RATE)).toBe(0.2);
  });

  it("is silent before and after what the device told", () => {
    const loudness = new HeardLoudness();
    expect(loudness.at(0, RATE)).toBe(0);
    loudness.report(16000, [0.4]);
    expect(loudness.at(0.9, RATE)).toBe(0);
    expect(loudness.at(1.2, RATE)).toBe(0);
  });

  it("tells a cut from the stop after an answer heard to its end", () => {
    const loudness = new HeardLoudness();
    loudness.report(16000, new Array(20).fill(0.4));
    // The voice state changes before the device reports its stop.
    loudness.clear();
    expect(loudness.isCutAt(17600)).toBe(true);
    expect(loudness.isCutAt(16000 + 20 * 320)).toBe(false);
  });

  it("forgets the speech when it is cleared", () => {
    const loudness = new HeardLoudness();
    loudness.report(0, [0.4]);
    loudness.clear();
    expect(loudness.at(0.02, RATE)).toBe(0);
  });
});
