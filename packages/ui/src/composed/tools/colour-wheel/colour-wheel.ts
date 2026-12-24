/** The two handles of the wheel: the main colour and the second colour. */
export type WheelHandle = "main" | "second";

/** One press of an arrow key moves a handle this far round the ring, in degrees. */
export const arrowStep = 5;
/** With Shift held, this far. */
export const arrowStepShift = 20;

/** A hue in whole degrees, from 0 up to 359. */
export function wrapHue(hue: number) {
  return ((Math.round(hue) % 360) + 360) % 360;
}

/**
 * The hue under a point, as the ring draws it: 0 at the top, growing
 * clockwise. The point and the centre are in the same coordinates.
 */
export function angleFromPoint(
  centre: { x: number; y: number },
  point: { x: number; y: number },
) {
  const degrees =
    (Math.atan2(point.x - centre.x, centre.y - point.y) * 180) / Math.PI;
  return wrapHue(degrees);
}

/**
 * The hue after an arrow key: 5 degrees, or 20 with Shift. Right and Up go
 * on round the ring, Left and Down go back. Any other key gives `undefined`.
 */
export function hueAfterKey(hue: number, key: string, shift: boolean) {
  const step = shift ? arrowStepShift : arrowStep;
  if (key === "ArrowRight" || key === "ArrowUp") return wrapHue(hue + step);
  if (key === "ArrowLeft" || key === "ArrowDown") return wrapHue(hue - step);
  return undefined;
}

/** The distance between two hues, round the ring: 0 to 180. */
export function hueDistance(first: number, second: number) {
  const apart = Math.abs(wrapHue(first) - wrapHue(second));
  return Math.min(apart, 360 - apart);
}

// Two hues nearer than this are drawn aside, each along the ring.
const closeTogether = 20;
const nudgeDegrees = 12;

/**
 * How far each handle is drawn aside along the ring, in degrees, when the
 * two hues are close together. The hue itself does not change.
 */
export function handleNudges(
  mainHue: number,
  secondHue: number,
): [main: number, second: number] {
  if (hueDistance(mainHue, secondHue) >= closeTogether) return [0, 0];
  const signed = ((wrapHue(secondHue) - wrapHue(mainHue) + 540) % 360) - 180;
  const direction = signed < 0 ? -1 : 1;
  return [-direction * nudgeDegrees, direction * nudgeDegrees];
}

/** One colour of an accent as it is saved: a value for light and one for dark, each `#rrggbb`. */
export type LightAndDarkColour = { light: string; dark: string };

function linearOfOklch(lightness: number, chroma: number, hue: number) {
  const radians = (hue * Math.PI) / 180;
  const a = chroma * Math.cos(radians);
  const b = chroma * Math.sin(radians);
  const l = (lightness + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m = (lightness - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s = (lightness - 0.0894841775 * a - 1.291485548 * b) ** 3;
  return [
    4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
  ];
}

function encodeChannel(linear: number) {
  const clamped = Math.min(1, Math.max(0, linear));
  const encoded =
    clamped <= 0.0031308
      ? 12.92 * clamped
      : 1.055 * clamped ** (1 / 2.4) - 0.055;
  return Math.round(encoded * 255)
    .toString(16)
    .padStart(2, "0");
}

/**
 * An OKLCH colour as `#rrggbb`. A colour outside sRGB is fitted in by
 * lowering its chroma, which keeps its lightness and hue.
 */
export function hexOfOklch(lightness: number, chroma: number, hue: number) {
  const inGamut = (c: number) =>
    linearOfOklch(lightness, c, hue).every((v) => v >= -1e-6 && v <= 1 + 1e-6);
  let fitted = chroma;
  if (!inGamut(chroma)) {
    let low = 0;
    let high = chroma;
    for (let step = 0; step < 24; step++) {
      const middle = (low + high) / 2;
      if (inGamut(middle)) low = middle;
      else high = middle;
    }
    fitted = low;
  }
  return `#${linearOfOklch(lightness, fitted, hue).map(encodeChannel).join("")}`;
}

/** A `#rrggbb` colour in OKLCH: lightness, chroma and the hue in degrees, not rounded. */
export function oklchOfHex(hex: string) {
  const [r, g, b] = [1, 3, 5].map((at) => {
    const channel = Number.parseInt(hex.slice(at, at + 2), 16) / 255;
    return channel <= 0.04045
      ? channel / 12.92
      : ((channel + 0.055) / 1.055) ** 2.4;
  });
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  const a = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
  const second = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
  return {
    lightness: 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    chroma: Math.hypot(a, second),
    hue: (Math.atan2(second, a) * 180) / Math.PI,
  };
}

/** The hue of a `#rrggbb` colour in OKLCH, in whole degrees from 0 up to 359. */
export function hueOfHex(hex: string) {
  return wrapHue(oklchOfHex(hex).hue);
}

/** The main colour made from a hue: light and dark each have their own lightness and strength. */
export function mainColourPair(hue: number): LightAndDarkColour {
  return {
    light: hexOfOklch(0.58, 0.19, hue),
    dark: hexOfOklch(0.76, 0.15, hue),
  };
}

/** The second colour made from a hue. */
export function secondColourPair(hue: number): LightAndDarkColour {
  return {
    light: hexOfOklch(0.8, 0.14, hue),
    dark: hexOfOklch(0.78, 0.13, hue),
  };
}

/** A light and dark colour as one CSS colour. */
export function lightDarkCss(colour: LightAndDarkColour) {
  return `light-dark(${colour.light}, ${colour.dark})`;
}

/** The main colour made from a hue, as CSS: what is drawn is what is saved. */
export function mainColour(hue: number) {
  return lightDarkCss(mainColourPair(hue));
}

/** The second colour made from a hue, as CSS. */
export function secondColour(hue: number) {
  return lightDarkCss(secondColourPair(hue));
}
