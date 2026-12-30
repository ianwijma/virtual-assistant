// What the tests of the built web app without its server share: a browser that may
// lose its server, and what that browser keeps of the page.
import {
  type BrowserContext,
  type BrowserType,
  expect,
  type Page,
} from "@playwright/test";
import { inBrowser } from "./browser";
import { HOUSEHOLD_HOST } from "./talking";

/** A whole page comes in, from a server that is built for debugging. */
export const KEEP_WAIT_MS = 60_000;

/** Before the build id, in the name of each cache with a page. */
export const CACHE_PREFIX = "heem.web-app.page.";

/**
 * While the server is off, each browser tells it in its own words. The last one is
 * the worker's, which some browsers show in the page.
 */
const EXPECTED_ERROR = new RegExp(
  `${HOUSEHOLD_HOST}|net::ERR_|Failed to load resource|NetworkError|is older than the page`,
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
    },
  );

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

/** The worker that runs answers for this tab. */
const isControlled = (tab: Page) =>
  tab.evaluate(() => navigator.serviceWorker.controller !== null);

/** The browser keeps one whole page, and opens this tab from it. */
export async function expectPageKept(tab: Page) {
  await expect
    .poll(() => keptPages(tab), { timeout: KEEP_WAIT_MS })
    .toHaveLength(1);
  await expect.poll(() => isControlled(tab)).toBe(true);
}
