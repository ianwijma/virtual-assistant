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
