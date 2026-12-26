/** What a link of the desktop or the phone asks for. */
export type OpenedLink = {
  /** The token that signs this browser in, once. */
  adminLink?: string;
  /** The page to open, such as `features/feedback`. */
  page?: string;
};

/**
 * Reads the part of the address after the `#`, `#admin_link=...&page=...`, and
 * takes it out of the address and of the browser's history at once. It never
 * leaves the browser by itself, so the token is in no request.
 */
export function takeOpenedLink(): OpenedLink {
  const asked = new URLSearchParams(window.location.hash.slice(1));
  if (!asked.has("admin_link") && !asked.has("page")) return {};
  const { pathname, search } = window.location;
  history.replaceState(history.state, "", `${pathname}${search}`);
  return {
    adminLink: asked.get("admin_link") || undefined,
    page: asked.get("page") || undefined,
  };
}

/**
 * The link this page was opened with last. `main.tsx` imports this file first,
 * so the address is clean before anything else runs.
 */
export const openedLink = takeOpenedLink();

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
  if (!next.adminLink && !next.page) return;
  openedLink.adminLink = next.adminLink;
  openedLink.page = next.page;
  for (const listener of [...listeners]) listener();
});
