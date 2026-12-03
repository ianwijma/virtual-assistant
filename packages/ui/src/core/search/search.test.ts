import { describe, expect, it } from "vitest";
import { splitMatches } from "./search";

describe("splitMatches", () => {
  it("marks the matched part and keeps the text", () => {
    expect(splitMatches("Wake words", "wake")).toEqual([
      { text: "Wake", matched: true },
      { text: " words", matched: false },
    ]);
  });

  it("marks every match, ignoring capitals", () => {
    const parts = splitMatches("Quiet at night (stops the wake word)", "WAKE");
    expect(parts.filter((part) => part.matched)).toEqual([
      { text: "wake", matched: true },
    ]);
    expect(parts.map((part) => part.text).join("")).toBe(
      "Quiet at night (stops the wake word)",
    );
  });

  it("marks nothing for an empty query or no match", () => {
    expect(splitMatches("Settings", "  ")).toEqual([
      { text: "Settings", matched: false },
    ]);
    expect(splitMatches("Settings", "x")).toEqual([
      { text: "Settings", matched: false },
    ]);
  });
});
