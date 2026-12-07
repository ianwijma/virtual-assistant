import { describe, expect, it } from "vitest";
import { sheetAwayTransform, sheetFrames, sheetPhase } from "./sheet-motion";

describe("sheetFrames", () => {
  const away = {
    transform: "translate(0px, 200px) scale(0.2, 0.1)",
    opacity: 1,
  };
  const inPlace = { transform: "none", opacity: 1 };

  it("goes from away to in place and back", () => {
    expect(sheetFrames({ opening: true, reduced: false, away })).toEqual([
      away,
      inPlace,
    ]);
    expect(sheetFrames({ opening: false, reduced: false, away })).toEqual([
      inPlace,
      away,
    ]);
  });

  it("starts a replacing motion where the sheet is on screen", () => {
    const shown = { transform: "matrix(0.6, 0, 0, 0.5, 0, 80)", opacity: 1 };
    expect(
      sheetFrames({ opening: false, reduced: false, away, shown }),
    ).toEqual([shown, away]);
    expect(sheetFrames({ opening: true, reduced: false, away, shown })).toEqual(
      [shown, inPlace],
    );
  });

  it("only fades with reduced motion, from the opacity on screen", () => {
    expect(sheetFrames({ opening: true, reduced: true, away })).toEqual([
      { opacity: 0 },
      { opacity: 1 },
    ]);
    const shown = { transform: "none", opacity: 0.4 };
    expect(sheetFrames({ opening: false, reduced: true, away, shown })).toEqual(
      [{ opacity: 0.4 }, { opacity: 0 }],
    );
  });
});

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
