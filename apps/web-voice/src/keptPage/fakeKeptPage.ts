import type { KeptPage, KeptPageState } from "./keptPage";

/** Long enough to see that the button works. */
const LOADING_MS = 2000;

/**
 * Stands in for the kept page on the dev server, which has no service worker.
 * `?state=` ends with `_newer` when a newer page waits, and with `_ready` when the
 * page opens without home.
 */
export function fakeKeptPage(asked: string, keptPage: KeptPage): KeptPage {
  const isNewer = asked.endsWith("_newer");
  const state: KeptPageState = {
    isWhole: isNewer || asked.endsWith("_ready"),
    newerVersion: isNewer ? "0.0.2" : undefined,
  };
  return {
    ...keptPage,
    get: () => state,
    async loadNewest() {
      await new Promise((resolve) => setTimeout(resolve, LOADING_MS));
      window.location.reload();
    },
  };
}
