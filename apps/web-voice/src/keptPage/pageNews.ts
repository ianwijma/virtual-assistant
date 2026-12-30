/** What there is to say about the page itself. */
export type PageNews = "newer_page" | "ready";

/**
 * Which of the two shows, if any. A newer page goes first. Nothing shows while
 * home is not reached: the bar about that says it all.
 */
export function pageNewsOf(now: {
  isHomeReached: boolean;
  /** The version of a page that is stored and waits. */
  newerVersion?: string;
  /** A call or a recording is on, which a new page would end. */
  isInUse: boolean;
  opensWithoutHome: boolean;
  /** Somebody said "OK" to it in this browser. */
  isReadyTold: boolean;
}): PageNews | undefined {
  if (!now.isHomeReached) return undefined;
  if (now.newerVersion !== undefined && !now.isInUse) return "newer_page";
  return now.opensWithoutHome && !now.isReadyTold ? "ready" : undefined;
}
