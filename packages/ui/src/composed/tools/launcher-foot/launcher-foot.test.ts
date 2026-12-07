import { describe, expect, it } from "vitest";
import { hintsOfView, hintsThatFit } from "./launcher-foot";

describe("launcher foot hints", () => {
  it("drops from the end and keeps Enter", () => {
    // Enter, Ctrl K, Esc: 70, 90 and 70 wide, 16 between.
    const widths = [70, 90, 70];
    expect(hintsThatFit(widths, 400, 16)).toBe(3);
    expect(hintsThatFit(widths, 200, 16)).toBe(2);
    expect(hintsThatFit(widths, 100, 16)).toBe(1);
    expect(hintsThatFit(widths, 20, 16)).toBe(1);
  });

  it("gives Esc the word of the view", () => {
    expect(hintsOfView("settings")[1]?.label).toBe("Back");
    expect(hintsOfView("settings", true)[1]?.label).toBe("Clear");
    expect(hintsOfView("talking").map((hint) => hint.label)).toEqual([
      "Send",
      "Back",
    ]);
  });
});
