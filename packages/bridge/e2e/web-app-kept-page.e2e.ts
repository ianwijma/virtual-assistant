// The built web app on the real server opens from the browser while the server is
// off, is replaced as a whole, and never locks a browser to a page that is old or
// broken. One test, since the browser has to be set up first.
import {
  type BrowserContext,
  type BrowserType,
  expect,
  type Page,
} from "@playwright/test";
import { startTestServer } from "../../../apps/web-admin/src/pages/member/e2e/testServer";
import {
  area,
  confirmAction,
  heading,
  isSetUpAsPersonal,
  setUpAsPersonal,
  tryAgain,
  webAppAddress,
} from "../../../apps/web-admin/src/pages/member/e2e/webAppSteps";
import { inBrowser, openTab, profilePath, test } from "./browser";
import { setUpHome } from "./home";
import { makeOtherPage, marksOf } from "./other-page";
import { SERVER_PORT } from "./page-address";
import { HOUSEHOLD_HOST } from "./talking";

const TEST_WAIT_MS = 300_000;
/** A whole page comes in, from a server that is built for debugging. */
const KEEP_WAIT_MS = 60_000;
const NEWER = "999.0.0";
const OLDER = "0.0.0";
const NO_MARKS = { page: undefined, file: undefined };

const CACHE_PREFIX = "heem.web-app.page.";
const CORE_WORKER = "/app/heem-bridge-worker.js";

/** Set in a tab: its next page cannot start its core. */
const NO_CORE_KEY = "test.no-core";

/**
 * While the server is off, each browser tells it in its own words. The last one is
 * the worker's, which some browsers show in the page.
 */
const EXPECTED_ERROR = new RegExp(
  `${HOUSEHOLD_HOST}|net::ERR_|Failed to load resource|NetworkError|is older than the page`,
);

/** One browser, in which the household's address leads to the test server. */
const inWebAppBrowser = <T>(
  browserType: BrowserType,
  work: (context: BrowserContext) => Promise<T>,
) =>
  inBrowser(
    browserType,
    async (context) => {
      await context.addInitScript((key) => {
        try {
          if (sessionStorage.getItem(key) === null) return;
        } catch {
          // The browser's own page about an error has no storage.
          return;
        }
        window.Worker = class {
          constructor() {
            throw new Error("the test lets no core start");
          }
        } as unknown as typeof Worker;
      }, NO_CORE_KEY);
      return work(context);
    },
    "web-app",
    EXPECTED_ERROR,
    [`--host-resolver-rules=MAP ${HOUSEHOLD_HOST} 127.0.0.1`],
    { "network.dns.localDomains": HOUSEHOLD_HOST },
  );

/** Each page that is whole in the browser: its version, and how many files. */
const keptPages = (tab: Page) =>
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

const expectKept = (tab: Page, pages: { version: string; files: number }[]) =>
  expect.poll(() => keptPages(tab), { timeout: KEEP_WAIT_MS }).toEqual(pages);

/** The worker that runs answers for this tab. */
const isControlled = (tab: Page) =>
  tab.evaluate(() => navigator.serviceWorker.controller !== null);

/** Another worker has its whole page in, and waits. */
const isNewerWaiting = (tab: Page) =>
  tab.evaluate(async () => {
    const registration = await navigator.serviceWorker.getRegistration();
    return Boolean(registration?.waiting);
  });

/** Ask for a newer worker and wait until that one is in, or refused. */
const lookForNewer = (tab: Page) =>
  tab.evaluate(async () => {
    const registration = await navigator.serviceWorker.getRegistration();
    await registration?.update();
    const next = registration?.installing;
    if (!next) return;
    await new Promise<void>((resolve) => {
      const look = () => {
        if (next.state !== "installing") resolve();
      };
      next.addEventListener("statechange", look);
      look();
    });
  });

test("the web app opens without its server, and is replaced as a whole", async ({
  browserType,
}) => {
  test.setTimeout(TEST_WAIT_MS);
  const newer = await makeOtherPage(profilePath("newer-page"), NEWER);
  const older = await makeOtherPage(profilePath("older-page"), OLDER);
  const server = await startTestServer({ httpsPort: SERVER_PORT });
  const address = webAppAddress(server).replace("heem.invalid", HOUSEHOLD_HOST);
  const newTab = async (context: BrowserContext, path = "") => {
    const tab = await context.newPage();
    await tab.goto(address + path);
    return tab;
  };
  /** The app shows, with or without home. */
  const isOpen = (tab: Page) => expect(area(tab, "Overview")).toBeVisible();

  try {
    await inBrowser(
      browserType,
      async (context) => setUpHome(await openTab(context), server),
      "set-up",
    );

    const first = await inWebAppBrowser(browserType, async (context) => {
      const tab = await newTab(context);
      await setUpAsPersonal(tab, server, "Laptop");
      await expect
        .poll(() => keptPages(tab), { timeout: KEEP_WAIT_MS })
        .toHaveLength(1);
      const kept = await keptPages(tab);
      await expect.poll(() => isControlled(tab)).toBe(true);

      await test.step("without the server each address opens its page", async () => {
        await server.stopForNow();
        await tab.goto(address);
        await isOpen(tab);
        await tab.goto(`${address}lists`);
        await expect(
          tab.getByRole("button", { name: "New list" }),
        ).toBeVisible();
        await tab.goto(`${address}timeline`);
        await expect(heading(tab, "Timeline")).toBeVisible();
      });

      await test.step("the worker answers for nothing else", async () => {
        const other = await context.newPage();
        for (const path of ["/", "/app/measure-figure.html"]) {
          await expect(
            other.goto(new URL(path, address).href),
            path,
          ).rejects.toThrow();
        }
        const answered = await tab.evaluate(async () => {
          const paths = [
            "/app/index.html",
            "/app/version.json",
            "/app/service-worker.js",
            "/app/assets/not-there.js",
            "/ca.crt",
          ];
          const found: string[] = [];
          for (const path of paths) {
            const isAnswered = await fetch(path).then(
              () => true,
              () => false,
            );
            if (isAnswered) found.push(path);
          }
          return found;
        });
        expect(answered).toEqual(["/app/index.html"]);
        await other.close();
      });
      return kept;
    });

    await inWebAppBrowser(browserType, async (context) => {
      let tab = await newTab(context);
      await test.step("also without it in a browser that was closed and opened", async () => {
        await isOpen(tab);
        expect(await marksOf(tab)).toEqual(NO_MARKS);
      });

      await server.startAgain();
      await test.step("a file that is missing comes from home, and is kept again", async () => {
        await tab.evaluate(
          async ([prefix, file]) => {
            for (const name of await caches.keys()) {
              if (!name.startsWith(prefix)) continue;
              await (await caches.open(name)).delete(file);
            }
          },
          [CACHE_PREFIX, CORE_WORKER] as const,
        );
        await tab.goto(address);
        await isSetUpAsPersonal(tab);
        await expectKept(tab, first);
      });

      await test.step("and so does a whole page that the browser deleted", async () => {
        await tab.evaluate(async (prefix) => {
          for (const name of await caches.keys()) {
            if (name.startsWith(prefix)) await caches.delete(name);
          }
        }, CACHE_PREFIX);
        await tab.goto(address);
        await isSetUpAsPersonal(tab);
        await expectKept(tab, first);
      });

      const [{ files } = { files: 0 }] = first;
      await test.step("a newer page waits, and then comes whole", async () => {
        await server.stopForNow();
        await server.startAgain({ webAppDir: newer });
        await lookForNewer(tab);
        await expect
          .poll(() => isNewerWaiting(tab), { timeout: KEEP_WAIT_MS })
          .toBe(true);
        // A reload is no reason to change over.
        await tab.reload();
        await isSetUpAsPersonal(tab);
        expect(await marksOf(tab)).toEqual(NO_MARKS);

        // A page that could not start asks for the newest.
        await tab.evaluate(
          (key) => sessionStorage.setItem(key, "1"),
          NO_CORE_KEY,
        );
        await tab.reload();
        await expect(heading(tab, "Heem could not start")).toBeVisible();
        await tab.evaluate(
          (key) => sessionStorage.removeItem(key),
          NO_CORE_KEY,
        );
        await tryAgain(tab).click();
        await isSetUpAsPersonal(tab);
        expect(await marksOf(tab)).toEqual({ page: NEWER, file: NEWER });
        await expectKept(tab, [{ version: NEWER, files }]);
      });

      await test.step("after a step back of the server the newer page stays", async () => {
        await server.stopForNow();
        await server.startAgain({ webAppDir: older });
        // Refused: `update` may tell that too.
        await lookForNewer(tab).catch(() => {});
        expect(await isNewerWaiting(tab)).toBe(false);
        await tab.reload();
        await isSetUpAsPersonal(tab);
        expect(await marksOf(tab)).toEqual({ page: NEWER, file: NEWER });
        await tab.close();
        tab = await newTab(context);
        await isSetUpAsPersonal(tab);
        expect(await marksOf(tab)).toEqual({ page: NEWER, file: NEWER });
      });
    });

    await inWebAppBrowser(browserType, async (context) => {
      const tab = await newTab(context);
      await test.step("also after the browser was closed", async () => {
        await isSetUpAsPersonal(tab);
        expect(await marksOf(tab)).toEqual({ page: NEWER, file: NEWER });
      });

      await test.step("after a reset without the server the page opens again", async () => {
        await server.stopForNow();
        await expect(tryAgain(tab)).toBeVisible();
        await area(tab, "Settings").click();
        await tab.getByRole("button", { name: "Dangerous actions" }).click();
        await confirmAction(tab, "Reset this app", "Reset");
        // Nothing of the person is left, and the set-up waits for home.
        await expect(heading(tab, "Home cannot be reached")).toBeVisible();
        expect(await marksOf(tab)).toEqual({ page: NEWER, file: NEWER });
        await server.startAgain({ webAppDir: newer });
        await tab.reload();
        await expect(heading(tab, "Hello")).toBeVisible();
      });
    });
  } finally {
    await server.stop();
  }
});
