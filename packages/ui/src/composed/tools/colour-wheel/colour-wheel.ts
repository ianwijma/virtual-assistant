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

/** The main colour made from a hue: light and dark each have their own lightness and strength. */
export function mainColour(hue: number) {
  return `light-dark(oklch(.58 .19 ${hue}), oklch(.76 .15 ${hue}))`;
}

/** The second colour made from a hue. */
export function secondColour(hue: number) {
  return `light-dark(oklch(.80 .14 ${hue}), oklch(.78 .13 ${hue}))`;
}
