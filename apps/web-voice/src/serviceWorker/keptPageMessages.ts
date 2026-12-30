// What the page and its service worker share about the kept page.

/** Before the build id, in the name of each cache with a page. */
export const PAGE_CACHE_PREFIX = "heem.web-app.page.";

/** With a port for the answers, each a `KeptPageAnswer`. */
export const ASK_KEPT_PAGE = "heem.kept-page.ask";

/** To a worker that waits: take over from the older one now. */
export const TAKE_OVER = "heem.kept-page.take-over";

export type KeptPageAnswer = {
  version: string;
  /** Every file of this worker's page is in the browser. */
  isWhole: boolean;
};

export const messageTypeOf = (message: unknown) =>
  (message as { type?: unknown } | null | undefined)?.type;
