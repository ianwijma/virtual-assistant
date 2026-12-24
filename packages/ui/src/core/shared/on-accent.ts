// The colour of text and icons on an accent of one's own: white or near-black,
// for light and for dark each, whichever reads better (decision 2105). The
// built-in accents have theirs in the tokens.

const textColours = ["#FFFFFF", "#0E1014"] as const;

/** The WCAG relative luminance of `#rrggbb`. */
function luminanceOf(hex: string) {
  const [r, g, b] = [1, 3, 5].map((at) => {
    const channel = Number.parseInt(hex.slice(at, at + 2), 16) / 255;
    return channel <= 0.04045
      ? channel / 12.92
      : ((channel + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** The WCAG contrast of two `#rrggbb` colours, from 1 to 21. */
export function contrastOf(first: string, second: string) {
  const [darker, lighter] = [luminanceOf(first), luminanceOf(second)].sort(
    (a, b) => a - b,
  );
  return (lighter + 0.05) / (darker + 0.05);
}

/** The colour of text on one `#rrggbb` colour: white or near-black. */
export function onAccentColour(main: string) {
  const [white, nearBlack] = textColours;
  return contrastOf(main, white) >= contrastOf(main, nearBlack)
    ? white
    : nearBlack;
}

/**
 * `--on-accent` for the main colour of an own accent as CSS: `#rrggbb`, or
 * `light-dark()` of two of those. Undefined for another notation: the tokens'
 * colour then stays.
 */
export function onAccentCss(mainCss: string): string | undefined {
  const [light, dark = light] = mainCss.match(/#[0-9a-f]{6}\b/gi) ?? [];
  return light && dark
    ? `light-dark(${onAccentColour(light)}, ${onAccentColour(dark)})`
    : undefined;
}
