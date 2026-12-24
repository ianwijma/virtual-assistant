import { describe, expect, it } from "vitest";
import { contrastOf } from "../../../core/shared/on-accent";
import { readyPairs } from "../accent-picker/accent-picker";
import { accentTextColour, accentTextCss } from "./accent-text";
import { hueDistance, hueOfHex, oklchOfHex } from "./colour-wheel";

function mixed(over: string, share: number, under: string) {
  return `#${[1, 3, 5]
    .map((at) =>
      Math.round(
        Number.parseInt(over.slice(at, at + 2), 16) * share +
          Number.parseInt(under.slice(at, at + 2), 16) * (1 - share),
      )
        .toString(16)
        .padStart(2, "0"),
    )
    .join("")}`;
}

// The page, a chip and the chosen row, also under the pointer, for the accent `main`.
function grounds(main: string, mode: "light" | "dark") {
  const page = mixed(main, 0.03, mode === "light" ? "#F4F5F7" : "#0B0D10");
  const glass = mode === "light" ? "#FFFFFF" : "#23262E";
  return [
    page,
    mixed(main, 0.14, page),
    mixed(main, 0.14, glass),
    mixed(main, 0.22, glass),
  ];
}

const worst = (main: string, mode: "light" | "dark") =>
  Math.min(
    ...grounds(main, mode).map((ground) =>
      contrastOf(accentTextColour(main, mode), ground),
    ),
  );

describe("accentTextColour", () => {
  it("lightens a deep colour in dark and keeps its hue", () => {
    const text = accentTextColour("#3B4CCA", "dark");
    expect(oklchOfHex(text).lightness).toBeGreaterThan(
      oklchOfHex("#3B4CCA").lightness,
    );
    expect(worst("#3B4CCA", "dark")).toBeGreaterThanOrEqual(4.5);
    expect(
      hueDistance(hueOfHex(text), hueOfHex("#3B4CCA")),
    ).toBeLessThanOrEqual(2);
  });

  it("reads for every ready pair in light and in dark", () => {
    for (const [main] of readyPairs) {
      expect(worst(main, "light")).toBeGreaterThanOrEqual(4.5);
      expect(worst(main, "dark")).toBeGreaterThanOrEqual(4.5);
    }
  });

  it("leaves a colour that already reads", () => {
    expect(accentTextColour("#86CF94", "dark")).toBe("#86CF94");
  });
});

describe("accentTextCss", () => {
  it("gives light-dark(), and nothing for another notation", () => {
    expect(accentTextCss("light-dark(#3B4CCA, #86CF94)")).toBe(
      `light-dark(${accentTextColour("#3B4CCA", "light")}, #86CF94)`,
    );
    expect(accentTextCss("oklch(.58 .19 5)")).toBeUndefined();
  });
});
