import { describe, expect, it } from "vitest";
import { HeardSpeechClock, MAX_AHEAD_MS } from "./heard-clock";

describe("HeardSpeechClock", () => {
  it("has no position before a report", () => {
    expect(new HeardSpeechClock().positionSeconds(0)).toBeNull();
  });

  it("goes on from a report on the page's own clock", () => {
    const clock = new HeardSpeechClock();
    clock.report(16000, 16000, 1000);
    expect(clock.positionSeconds(1000)).toBeCloseTo(1.0);
    expect(clock.positionSeconds(1060)).toBeCloseTo(1.06);
  });

  it("holds at the most ahead when no report comes", () => {
    const clock = new HeardSpeechClock();
    clock.report(16000, 16000, 1000);
    const held = 1 + MAX_AHEAD_MS / 1000;
    expect(clock.positionSeconds(1000 + MAX_AHEAD_MS)).toBeCloseTo(held);
    expect(clock.positionSeconds(5000)).toBeCloseTo(held);
  });

  it("has no position once cleared", () => {
    const clock = new HeardSpeechClock();
    clock.report(8000, 16000, 0);
    clock.clear();
    expect(clock.positionSeconds(10)).toBeNull();
  });

  it("restarts from a smaller count, a new answer", () => {
    const clock = new HeardSpeechClock();
    clock.report(48000, 16000, 0);
    clock.report(1600, 16000, 100);
    expect(clock.positionSeconds(100)).toBeCloseTo(0.1);
  });
});
