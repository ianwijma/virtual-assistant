import { describe, expect, it } from "vitest";
import { callStateLine } from "./callState";

describe("callStateLine", () => {
  it("shows the time only while listening", () => {
    expect(callStateLine("listening", "02:14").time).toBe("02:14");
    expect(callStateLine("speaking", "02:14").time).toBeUndefined();
  });

  it("takes the dot colour from the state", () => {
    expect(callStateLine("thinking").dot).toBe("accent");
    expect(callStateLine("closing").dot).toBe("neutral");
    for (const state of ["muted", "no_microphone", "no_speaker"] as const)
      expect(callStateLine(state).dot).toBe("danger");
  });
});
