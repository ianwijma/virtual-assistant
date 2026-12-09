import { describe, expect, it } from "vitest";
import { callTimeLabel } from "./callTime";

describe("callTimeLabel", () => {
  it("shows minutes and seconds in two figures each", () => {
    expect(callTimeLabel(0)).toBe("00:00");
    expect(callTimeLabel(134_000)).toBe("02:14");
  });

  it("adds hours past the hour", () => {
    expect(callTimeLabel(3_734_000)).toBe("1:02:14");
  });
});
