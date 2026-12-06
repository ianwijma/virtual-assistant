import { describe, expect, it } from "vitest";
import { sheetAwayTransform, sheetPhase } from "./sheet-motion";

const end = { left: 100, top: 100, width: 200, height: 100 };

describe("sheetPhase", () => {
  it("stays until the closing motion has ended", () => {
    expect(sheetPhase(true, false)).toBe("open");
    expect(sheetPhase(false, false)).toBe("closing");
    expect(sheetPhase(false, true)).toBe("gone");
  });

  it("opens at once, even if the last closing had ended", () => {
    expect(sheetPhase(true, true)).toBe("open");
  });
});

describe("sheetAwayTransform", () => {
  it("goes into the opener when there is one", () => {
    const origin = { left: 0, top: 0, width: 100, height: 50 };
    expect(sheetAwayTransform({ origin, end })).toBe(
      "translate(-150px, -125px) scale(0.5, 0.5)",
    );
  });

  it("goes below when lower, else down a little and small", () => {
    expect(sheetAwayTransform({ lower: true, end })).toBe("translateY(100%)");
    expect(sheetAwayTransform({ end })).toBe(
      "translateY(var(--s-3)) scale(.94)",
    );
  });

  it("ignores an opener when the sheet has no size", () => {
    const origin = { left: 0, top: 0, width: 100, height: 50 };
    const empty = { left: 0, top: 0, width: 0, height: 0 };
    expect(sheetAwayTransform({ origin, end: empty })).toBe(
      "translateY(var(--s-3)) scale(.94)",
    );
  });
});
