/**
 * The Web Lock of the tab that has the web app. The browser keeps locks per
 * address, so the web app at another address has its own. The service worker
 * finds that tab by it.
 */
export const PLACE_LOCK_NAME = "heem.web-app";
