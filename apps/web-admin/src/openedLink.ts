import { pathOf, placeAt } from "./address";

/** What a link of the desktop or the phone holds besides its page. */
export type OpenedLink = {
  /** The token that signs this browser in, once. */
  adminLink?: string;
  /**
   * The address it asked for. The one in the browser may change since: a
   * member at an admin's page is led to their own.
   */
  askedPath?: string;
};

/**
 * Reads the part of the address after the `#`, `#admin_link=...&page=...`, and
 * takes it out of the address and of the browser's history at once. It never
 * leaves the browser by itself, so the token is in no request. The page, such
 * as `feedback/<report key>`, becomes the address. None when there is no link.
 */
export function takeOpenedLink(): OpenedLink | undefined {
  const asked = new URLSearchParams(window.location.hash.slice(1));
  if (!asked.has("admin_link") && !asked.has("page")) return undefined;
  const { pathname, search } = window.location;
  const place = placeAt(asked.get("page") ?? "");
  history.replaceState(
    history.state,
    "",
    place ? pathOf(place) : `${pathname}${search}`,
  );
  return {
    adminLink: asked.get("admin_link") || undefined,
    askedPath: window.location.pathname,
  };
}

/**
 * The link this page was opened with last. `main.tsx` imports this file first,
 * so the address is clean before anything else runs.
 */
export const openedLink: OpenedLink = takeOpenedLink() ?? {};

const listeners = new Set<() => void>();

/**
 * Calls `listener` when a link opens in this tab while the panel runs: only the
 * part after the `#` changes then, and the page does not load again.
 */
export function onOpenedLink(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

window.addEventListener("hashchange", () => {
  const next = takeOpenedLink();
  if (!next) return;
  Object.assign(openedLink, next);
  for (const listener of [...listeners]) listener();
});
