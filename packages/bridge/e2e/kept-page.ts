// What the tests of the built web app without its server share: a browser that may
// lose its server, and what that browser keeps of the page.
import {
  type BrowserContext,
  type BrowserType,
  expect,
  type Page,
} from "@playwright/test";
import { inBrowser, test } from "./browser";
import { SERVER_PORT } from "./page-address";
import { HOUSEHOLD_HOST } from "./talking";

/** A whole page comes in, from a server that is built for debugging. */
export const KEEP_WAIT_MS = 60_000;

/** Before the build id, in the name of each cache with a page. */
export const CACHE_PREFIX = "heem.web-app.page.";

/** What a browser says while the server is off, and of a worker that is refused. */
const EXPECTED_ERROR = new RegExp(
  [
    `wss://${HOUSEHOLD_HOST}:${SERVER_PORT}/connection`,
    "Failed to load resource: net::ERR_(CONNECTION_(REFUSED|RESET|CLOSED)|EMPTY_RESPONSE)",
    `ServiceWorker for scope .https://${HOUSEHOLD_HOST}:${SERVER_PORT}/app/`,
    "is older than the page in use here",
  ].join("|"),
);

/**
 * One browser, in which the household's address leads to the test server, and which
 * plays without a touch. The same `browserName` is the same browser each time.
 */
export const inWebAppBrowser = <T>(
  browserType: BrowserType,
  work: (context: BrowserContext) => Promise<T>,
  browserName = "web-app",
) =>
  inBrowser(
    browserType,
    work,
    browserName,
    EXPECTED_ERROR,
    [
      `--host-resolver-rules=MAP ${HOUSEHOLD_HOST} 127.0.0.1`,
      "--autoplay-policy=no-user-gesture-required",
    ],
    {
      "network.dns.localDomains": HOUSEHOLD_HOST,
      "media.autoplay.default": 0,
      ...lighterDrawing(),
    },
  );

/**
 * CI has no graphics card, and Firefox then takes about four seconds for each
 * screen that changes. Without the blur behind glass, and in one of the two files
 * also without WebGL, the times of the steps tell which of them it is.
 */
const lighterDrawing = (): Record<string, boolean> => ({
  "layout.css.backdrop-filter.enabled": false,
  ...(test.info().file.endsWith("web-app-without-home.e2e.ts")
    ? { "webgl.disabled": true }
    : {}),
});

/** Each page that is whole in the browser: its version, and how many files. */
export const keptPages = (tab: Page) =>
  tab.evaluate(async (prefix) => {
    const pages: { version: string; files: number }[] = [];
    for (const name of await caches.keys()) {
      if (!name.startsWith(prefix)) continue;
      const cache = await caches.open(name);
      const record = await cache.match("/app/kept-page-record");
      if (!record) continue;
      const { version } = await record.json();
      pages.push({ version, files: (await cache.keys()).length });
    }
    return pages;
  }, CACHE_PREFIX);

/** The browser has the page of this version, only that one, and uses it. */
export const isKept = (tab: Page, version: string) =>
  test.step("until the open page is kept", async () => {
    await expect
      .poll(() => keptPages(tab), { timeout: KEEP_WAIT_MS })
      .toEqual([{ version, files: expect.any(Number) }]);
    await expect
      .poll(() =>
        tab.evaluate(() => navigator.serviceWorker.controller !== null),
      )
      .toBe(true);
  });
