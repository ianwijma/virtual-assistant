/**
 * A place in the panel, as its address says it: `/devices/<device id>` is the
 * page `devices` with that device open.
 */
export type Place = {
  /** The page's own part of the address, see `pagePart`. */
  page: string;
  /** What is open on the page: an id, or `NEW_ITEM`. */
  item?: string;
};

/** Stands where an id would be for something that is being added. */
export const NEW_ITEM = "new";

/** The list of destinations, which a phone shows by itself. */
export const MENU_PAGE = "menu";

/** A destination's part of the address: "AI tools" is at `/ai-tools`. */
export function pagePart(destinationName: string): string {
  return destinationName.toLowerCase().replaceAll(" ", "-");
}

/** The address of a place. */
export function pathOf({ page, item }: Place): string {
  return `/${[page, ...(item === undefined ? [] : [item])]
    .map(encodeURIComponent)
    .join("/")}`;
}

/** The place an address names. None for the address of the server itself. */
export function placeAt(path: string): Place | undefined {
  try {
    const [page, item] = path
      .split("/")
      .filter((part) => part !== "")
      .map(decodeURIComponent);
    if (page === undefined) return undefined;
    return item === undefined ? { page } : { page, item };
  } catch {
    // A broken escape, such as `%zz`.
    return undefined;
  }
}
