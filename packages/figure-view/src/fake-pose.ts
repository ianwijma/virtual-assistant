import type { Pose } from "@heem/bridge";

const BLINK_EVERY_SECONDS = 3;
const BLINK_SECONDS = 0.18;

/** A rotation about the x axis, as x, y, z, w. */
function aboutX(angle: number): [number, number, number, number] {
  return [Math.sin(angle / 2), 0, 0, Math.cos(angle / 2)];
}

/** A rotation about the y axis, as x, y, z, w. */
function aboutY(angle: number): [number, number, number, number] {
  return [0, Math.sin(angle / 2), 0, Math.cos(angle / 2)];
}

/**
 * The rest pose with a slow sway of spine and head and a blink every three
 * seconds. Shows the view without the core.
 */
export function fakePose(
  timeSeconds: number,
  hipsPosition: [number, number, number] = [0, 0, 0],
): Pose {
  const sinceBlink = timeSeconds % BLINK_EVERY_SECONDS;
  const blink =
    sinceBlink < BLINK_SECONDS
      ? Math.sin((Math.PI * sinceBlink) / BLINK_SECONDS)
      : 0;
  return {
    bones: [
      { bone: "spine", rotation: aboutY(0.08 * Math.sin(timeSeconds * 0.8)) },
      { bone: "head", rotation: aboutX(0.05 * Math.sin(timeSeconds * 1.1)) },
    ],
    hips_position: hipsPosition,
    expressions: [
      { name: "blink", weight: blink },
      { name: "aa", weight: 0 },
    ],
  };
}
