// The pure parts of the image gallery.

/** The strip on a device's page shows up to five pictures. */
export const stripLimit = 5;

/**
 * What the strip shows: the first pictures, and how many are left over for
 * the last tile ("+12"). A gallery with the limit or fewer shows them all.
 */
export function stripParts(
  pictureCount: number,
  limit: number = stripLimit,
): { shown: number; more: number } {
  const shown = Math.min(pictureCount, limit);
  return { shown, more: pictureCount - shown };
}

/** "1 picture", "24 pictures". */
export function pictureCountText(pictureCount: number): string {
  return `${pictureCount} ${pictureCount === 1 ? "picture" : "pictures"}`;
}

/** The list with the one at `from` moved to place `to`; the others keep their order. */
export function movedTo<T>(list: readonly T[], from: number, to: number): T[] {
  const next = [...list];
  next.splice(to, 0, ...next.splice(from, 1));
  return next;
}

/** Where a tile of the grid is, in pixels. */
export type Place = {
  left: number;
  top: number;
  width: number;
  height: number;
};

/**
 * The place nearest to a point, or -1 when there is none: first the nearest
 * row, then the nearest place in it. So the empty end of the last row is the
 * last place.
 */
export function nearestPlace(
  places: readonly Place[],
  x: number,
  y: number,
): number {
  let nearest = -1;
  let least = { down: Number.POSITIVE_INFINITY, across: 0 };
  for (const [at, { left, top, width, height }] of places.entries()) {
    const down = Math.abs(y - top - height / 2);
    const across = Math.abs(x - left - width / 2);
    if (down < least.down || (down === least.down && across < least.across)) {
      nearest = at;
      least = { down, across };
    }
  }
  return nearest;
}

/**
 * The place an arrow key moves to: left and right one place, up and down one
 * row. Down to a last row that is too short goes to the last place.
 */
export function arrowPlace(
  key: string,
  at: number,
  places: readonly Place[],
): number {
  const last = places.length - 1;
  const columns = places.filter((one) => one.top === places[0]?.top).length;
  if (key === "ArrowLeft") return Math.max(0, at - 1);
  if (key === "ArrowRight") return Math.min(last, at + 1);
  if (key === "ArrowUp") return at < columns ? at : at - columns;
  const isLastRow = Math.floor(at / columns) === Math.floor(last / columns);
  return isLastRow ? at : Math.min(last, at + columns);
}
