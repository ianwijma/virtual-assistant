// What the page and its service worker share about the kept page.

/** Before the build id, in the name of each cache with a page. */
export const PAGE_CACHE_PREFIX = "heem.web-app.page.";

/** The cache that says which of them is in use. */
export const ACTIVE_PAGE_CACHE = "heem.web-app.active-page";

const ASK_KEPT_PAGE = "heem.kept-page.ask";

/**
 * With a port for the answers, each a `KeptPageAnswer`. `mayRepair`: fetch what is
 * missing, and then answer again.
 */
export const askKeptPage = (mayRepair: boolean) => ({
  type: ASK_KEPT_PAGE,
  mayRepair,
});

/** Nothing when the message is not that question. */
export const keptPageQuestionOf = (message: unknown) =>
  messageTypeOf(message) === ASK_KEPT_PAGE
    ? (message as ReturnType<typeof askKeptPage>)
    : undefined;

/** To a worker that waits: take over from the older one now. */
export const TAKE_OVER = "heem.kept-page.take-over";

export type KeptPageAnswer = {
  version: string;
  buildId: string;
  /** Every file of this worker's page is in the browser. */
  isWhole: boolean;
};

export const messageTypeOf = (message: unknown) =>
  (message as { type?: unknown } | null | undefined)?.type;
