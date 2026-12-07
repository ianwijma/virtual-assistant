import { describe, expect, it } from "vitest";
import { leaveSentence } from "./leaveSentence";

describe("leaveSentence", () => {
  it("names one change", () => {
    expect(leaveSentence(["Wake word"])).toBe("Wake word has changed.");
  });

  it("names two changes", () => {
    expect(leaveSentence(["Wake word", "Night dimming"])).toBe(
      "Wake word and Night dimming have changed.",
    );
  });

  it("names the first two and counts the rest", () => {
    expect(leaveSentence(["Wake word", "Night dimming", "A", "B"])).toBe(
      "Wake word, Night dimming and 2 more have changed.",
    );
    expect(leaveSentence(["Wake word", "Night dimming", "A"])).toBe(
      "Wake word, Night dimming and 1 more have changed.",
    );
  });
});
