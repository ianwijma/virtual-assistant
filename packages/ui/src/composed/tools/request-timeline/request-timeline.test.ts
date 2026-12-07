import { describe, expect, it } from "vitest";
import {
  axisTicks,
  barPlace,
  type RequestStep,
  slowestStepIndex,
  stripShare,
} from "./request-timeline";

const steps: RequestStep[] = [
  { name: "Wake word", start: 0, duration: 40 },
  { name: "AI model", start: 380, duration: 720 },
  { name: "Tools called", start: 1060, duration: 45 },
];

describe("slowestStepIndex", () => {
  it("finds the longest step", () => {
    expect(slowestStepIndex(steps)).toBe(1);
  });
  it("leaves out a failed step", () => {
    const failed = [
      ...steps,
      { name: "x", start: 0, duration: 5000, failed: true },
    ];
    expect(slowestStepIndex(failed)).toBe(1);
    expect(slowestStepIndex([])).toBe(-1);
  });
});

describe("barPlace", () => {
  it("puts the bar on the line of time", () => {
    expect(barPlace({ start: 380, duration: 720 }, 1420)).toEqual({
      from: 26.76,
      value: 50.7,
    });
  });
});

describe("axisTicks", () => {
  it("names 0, every half second and the end", () => {
    expect(axisTicks(1420).map((tick) => tick.label)).toEqual([
      "0",
      "0.5 s",
      "1 s",
      "1.42 s",
    ]);
    expect(axisTicks(850).map((tick) => tick.at)).toEqual([0, 58.82, 100]);
  });
  it("widens the gap so a long request stays readable", () => {
    expect(axisTicks(2800).map((tick) => tick.label)).toEqual([
      "0",
      "1 s",
      "2 s",
      "2.80 s",
    ]);
    expect(axisTicks(12000).map((tick) => tick.label)).toEqual([
      "0",
      "5 s",
      "10 s",
      "12.00 s",
    ]);
  });
});

describe("stripShare", () => {
  it("is the time against the longest, never above 1", () => {
    expect(stripShare(710, 2800)).toBeCloseTo(0.25, 1);
    expect(stripShare(3000, 2800)).toBe(1);
  });
});
