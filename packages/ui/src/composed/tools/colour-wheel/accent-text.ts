// Words and icons drawn in an accent of one's own: the main colour, or the
// nearest lighter or darker form of it that reads. The tokens hold what this
// gives for the built-in accents (`--accent-text`).

import { contrastOf } from "../../../core/shared/on-accent";
import { hexOfOklch, oklchOfHex } from "./colour-wheel";

// `bg` and `glass-solid` of the tokens.
const surfaces = {
  light: { bg: "#F4F5F7", glass: "#FFFFFF" },
  dark: { bg: "#0B0D10", glass: "#23262E" },
} as const;

/** `share` of one `#rrggbb` colour over another, mixed in sRGB as the tokens do. */
function mixed(over: string, share: number, under: string) {
  const channels = [1, 3, 5].map((at) => {
    const top = Number.parseInt(over.slice(at, at + 2), 16);
    const bottom = Number.parseInt(under.slice(at, at + 2), 16);
    return Math.round(top * share + bottom * (1 - share))
      .toString(16)
      .padStart(2, "0");
  });
  return `#${channels.join("")}`;
}

/**
 * The colour of words drawn in the accent `main`: `main` itself when it has
 * 4.5 to 1 on the page, on a chip and on the chosen row, also under the
 * pointer (22%), else its lightness stepped down (in light) or up (in dark)
 * until it has.
 */
export function accentTextColour(main: string, mode: "light" | "dark"): string {
  const { bg, glass } = surfaces[mode];
  const page = mixed(main, 0.03, bg);
  const grounds = [
    page,
    mixed(main, 0.14, page),
    mixed(main, 0.14, glass),
    mixed(main, 0.22, glass),
  ];
  const reads = (colour: string) =>
    grounds.every((ground) => contrastOf(colour, ground) >= 4.5);
  const { lightness, chroma, hue } = oklchOfHex(main);
  const step = mode === "light" ? -0.01 : 0.01;
  let colour = main;
  for (let next = lightness + step; !reads(colour); next += step) {
    const clamped = Math.min(1, Math.max(0, next));
    colour = hexOfOklch(clamped, chroma, hue);
    if (clamped !== next) break;
  }
  return colour;
}

/**
 * `--accent-text` for the main colour of an own accent as CSS: `#rrggbb`, or
 * `light-dark()` of two of those. Undefined for another notation: the tokens'
 * colour then stays.
 */
export function accentTextCss(mainCss: string): string | undefined {
  const [light, dark = light] = mainCss.match(/#[0-9a-f]{6}\b/gi) ?? [];
  return light && dark
    ? `light-dark(${accentTextColour(light, "light")}, ${accentTextColour(dark, "dark")})`
    : undefined;
}
