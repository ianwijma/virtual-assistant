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

  it("runs until the next report is late or playback stops", () => {
    const clock = new HeardSpeechClock();
    expect(clock.isRunning(0)).toBe(false);
    clock.report(16000, 16000, 1000);
    expect(clock.isRunning(1100)).toBe(true);
    expect(clock.isRunning(1000 + MAX_AHEAD_MS)).toBe(false);
    clock.report(17600, 16000, 1200);
    expect(clock.isRunning(1210)).toBe(true);
    clock.clear();
    expect(clock.isRunning(1210)).toBe(false);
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

  it("never goes back within one answer when a report comes late", () => {
    const clock = new HeardSpeechClock();
    clock.report(16000, 16000, 0);
    // Ran on 150 ms past the report, to 1.15 s.
    expect(clock.positionSeconds(150)).toBeCloseTo(1.15);
    // The next report says 1.1 s: lower than the clock gave.
    clock.report(17600, 16000, 200);
    expect(clock.positionSeconds(200)).toBeCloseTo(1.15);
    expect(clock.positionSeconds(250)).toBeCloseTo(1.15);
    // It goes on once the clock passes the floor.
    expect(clock.positionSeconds(300)).toBeCloseTo(1.2);
  });

  it("restarts low on a smaller report despite the floor", () => {
    const clock = new HeardSpeechClock();
    clock.report(48000, 16000, 0);
    expect(clock.positionSeconds(150)).toBeCloseTo(3.15);
    clock.report(1600, 16000, 200);
    expect(clock.positionSeconds(200)).toBeCloseTo(0.1);
  });
});
