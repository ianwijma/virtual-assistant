// The built web app on the real server opens from the browser while the server is
// off, is replaced as a whole, and never locks a browser to a page that is old or
// broken, or to another address than the household's.
import {
  type BrowserContext,
  type BrowserType,
  expect,
  type Page,
} from "@playwright/test";
import {
  startTestServer,
  type TestServer,
} from "../../../apps/web-admin/src/pages/member/e2e/testServer";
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
import {
  makeOtherPage,
  markOfPage,
  marksOf,
  OLDER_THAN_REAL,
  type OtherPage,
  REAL_VERSION,
  serverOf,
} from "./other-page";
import { SERVER_PORT } from "./page-address";
import { tellPageSpeed } from "./page-speed";
import { HOUSEHOLD_HOST } from "./talking";
import { receivedOf, trace } from "./waking";

const TEST_WAIT_MS = 240_000;
/** A whole page comes in, from a server that is built for debugging. */
const KEEP_WAIT_MS = 60_000;
/** The core waits up to 30 seconds between two tries. */
const RETRY_WAIT_MS = 60_000;

// Both newer than the core in the page, which goes on with a newer server only.
const FIRST = "100.0.0";
const NEWER = "200.0.0";
const marked = (version: string) => ({ page: version, file: version });

const CACHE_PREFIX = "heem.web-app.page.";
const CORE_WORKER = "/app/heem-bridge-worker.js";

/** Set in a tab: its next page cannot start its core. */
const NO_CORE_KEY = "test.no-core";

/** What a browser says while the server is off, and of a worker that is refused. */
const EXPECTED_ERROR = new RegExp(
  [
    `wss://${HOUSEHOLD_HOST}:${SERVER_PORT}/connection`,
    "Failed to load resource: net::ERR_(CONNECTION_(REFUSED|RESET|CLOSED)|EMPTY_RESPONSE)",
    `ServiceWorker for scope .https://${HOUSEHOLD_HOST}:${SERVER_PORT}/app/`,
    "is older than the page in use here",
  ].join("|"),
);

/** One browser, in which the household's address leads to the test server. */
const inWebAppBrowser = <T>(
  browserType: BrowserType,
  work: (context: BrowserContext) => Promise<T>,
  profileName = "web-app",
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
    profileName,
    EXPECTED_ERROR,
    [`--host-resolver-rules=MAP ${HOUSEHOLD_HOST} 127.0.0.1`],
    { "network.dns.localDomains": HOUSEHOLD_HOST },
  );

const addressOf = (server: TestServer) =>
  webAppAddress(server).replace("heem.invalid", HOUSEHOLD_HOST);

const openAt = (context: BrowserContext, address: string) =>
  test.step("a tab opens", async () => {
    const tab = await context.newPage();
    await tab.goto(address);
    return tab;
  });

const setUpHomeOf = (browserType: BrowserType, server: TestServer) =>
  test.step("home is set up, in a browser of its own", () =>
    inBrowser(
      browserType,
      async (context) => setUpHome(await openTab(context), server),
      "set-up",
    ));

const setUpLaptop = (tab: Page, server: TestServer) =>
  test.step("a person sets the browser up", () =>
    setUpAsPersonal(tab, server, "Laptop"));

/** An update or a step back of the server. */
async function changeOver(server: TestServer, to: OtherPage) {
  await server.stopForNow();
  await server.startAgain(serverOf(to));
}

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

/** The browser has the page of this version, only that one, and uses it. */
const isKept = (tab: Page, version: string) =>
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

/**
 * Asks for the worker that home has now. Gives how it ended, or nothing when the
 * browser has it already.
 */
const fetchWorker = (tab: Page) =>
  tab.evaluate(async () => {
    const registration = await navigator.serviceWorker.getRegistration();
    if (!registration) throw new Error("no worker is here");
    const found = new Promise<ServiceWorker>((resolve) => {
      registration.addEventListener("updatefound", () => {
        if (registration.installing) resolve(registration.installing);
      });
    });
    // A browser may reject this for a worker that refuses: its state tells.
    await registration.update().catch(() => {});
    const worker = await Promise.race([
      found,
      new Promise<undefined>((resolve) => {
        setTimeout(() => resolve(undefined), 5000);
      }),
    ]);
    if (!worker) return undefined;
    while (worker.state === "installing") {
      await new Promise((resolve) => setTimeout(resolve, 50));
    }
    return worker.state;
  });

/** Home has a newer page, and it is stored next to the one in use. */
const newerWaits = (tab: Page, versions: string[]) =>
  test.step("a newer page is fetched and stored", async () => {
    await fetchWorker(tab);
    await isWaiting(tab, versions);
  });

async function isWaiting(tab: Page, versions: string[]) {
  await expect
    .poll(
      async () => (await keptPages(tab)).map(({ version }) => version).sort(),
      { timeout: KEEP_WAIT_MS },
    )
    .toEqual(versions);
  await expect
    .poll(() =>
      tab.evaluate(async () =>
        Boolean((await navigator.serviceWorker.getRegistration())?.waiting),
      ),
    )
    .toBe(true);
}

/** The page cannot start, and the person touches "Try again". */
async function tryAgainAfterFault(tab: Page) {
  await tab.evaluate((key) => sessionStorage.setItem(key, "1"), NO_CORE_KEY);
  await tab.reload();
  await expect(heading(tab, "Heem could not start")).toBeVisible();
  await tab.evaluate((key) => sessionStorage.removeItem(key), NO_CORE_KEY);
  await test.step("from Try again to the next page", async () => {
    await Promise.all([tab.waitForEvent("load"), tryAgain(tab).click()]);
    await expect(heading(tab, "Heem could not start")).toHaveCount(0);
  });
}

/**
 * A tab that was reloaded with Shift held: no worker answers for it. Only Chromium
 * lets a test do that.
 */
async function openPastWorker(context: BrowserContext, address: string) {
  const tab = await openAt(context, address);
  const browser = await context.newCDPSession(tab);
  await Promise.all([
    tab.waitForEvent("load"),
    browser.send("Page.reload", { ignoreCache: true }),
  ]);
  // Before that it still waits for the place, and gets it when the other tab loads
  // anew: that one would then start no core.
  await expect(heading(tab, "Heem is open in another tab")).toBeVisible();
  const isControlled = await tab.evaluate(async () => {
    Object.assign(window, { isBeforeChange: true });
    // The page asked for it before this, so it knows that there is one.
    await navigator.serviceWorker.getRegistration();
    return navigator.serviceWorker.controller !== null;
  });
  expect(isControlled).toBe(false);
  return tab;
}

test("the web app opens without its server, and is replaced as a whole", async ({
  browserType,
}) => {
  test.setTimeout(TEST_WAIT_MS);
  const first = await makeOtherPage(profilePath("first-page"), FIRST);
  const newer = await makeOtherPage(profilePath("newer-page"), NEWER);
  const server = await startTestServer({
    httpsPort: SERVER_PORT,
    ...serverOf(first),
  });
  const address = addressOf(server);

  try {
    await setUpHomeOf(browserType, server);

    const kept = await inWebAppBrowser(browserType, async (context) => {
      const tab = await openAt(context, address);
      await tellPageSpeed(tab, "the set-up");
      await setUpLaptop(tab, server);
      await tellPageSpeed(tab, "the app after the set-up");
      await isKept(tab, FIRST);
      const pages = await keptPages(tab);

      await test.step("without the server each address opens its page", async () => {
        await server.stopForNow();
        await tab.goto(address);
        await expect(area(tab, "Overview")).toBeVisible();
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
      return pages;
    });

    await inWebAppBrowser(browserType, async (context) => {
      const tab = await openAt(context, address);
      await test.step("also in a browser that was closed and opened", async () => {
        await expect(area(tab, "Overview")).toBeVisible();
        expect(await marksOf(tab)).toEqual(marked(FIRST));
        await tellPageSpeed(tab, "the kept page");
      });

      await server.startAgain();
      const isWholeAgain = async () => {
        await tab.goto(address);
        await isSetUpAsPersonal(tab);
        await expect
          .poll(() => keptPages(tab), { timeout: KEEP_WAIT_MS })
          .toEqual(kept);
      };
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
        await isWholeAgain();
      });
      await test.step("and so does a whole page that the browser deleted", async () => {
        await tab.evaluate(async (prefix) => {
          for (const name of await caches.keys()) {
            if (name.startsWith(prefix)) await caches.delete(name);
          }
        }, CACHE_PREFIX);
        await isWholeAgain();
      });

      await test.step("a newer page waits, and then comes whole", async () => {
        await changeOver(server, newer);
        await newerWaits(tab, [FIRST, NEWER]);
        // A reload is no reason to change over.
        await tab.reload();
        await isSetUpAsPersonal(tab);
        expect(await marksOf(tab)).toEqual(marked(FIRST));
        await tryAgainAfterFault(tab);
        await isSetUpAsPersonal(tab);
        expect(await marksOf(tab)).toEqual(marked(NEWER));
        await isKept(tab, NEWER);
      });

      await test.step("after a step back the older page is refused", async () => {
        await changeOver(server, first);
        expect(await fetchWorker(tab)).toBe("redundant");
        await tab.reload();
        await isSetUpAsPersonal(tab);
        expect(await marksOf(tab)).toEqual(marked(NEWER));
      });
    });

    await inWebAppBrowser(browserType, async (context) => {
      const tab = await openAt(context, address);
      await test.step("also after the browser was closed", async () => {
        await isSetUpAsPersonal(tab);
        expect(await marksOf(tab)).toEqual(marked(NEWER));
      });

      await test.step("after a reset without the server the page opens again", async () => {
        await server.stopForNow();
        await expect(tryAgain(tab)).toBeVisible();
        await area(tab, "Settings").click();
        await tab.getByRole("button", { name: "Dangerous actions" }).click();
        await confirmAction(tab, "Reset this app", "Reset");
        // Nothing of the person is left, and the set-up waits for home.
        await expect(heading(tab, "Home cannot be reached")).toBeVisible();
        expect(await marksOf(tab)).toEqual(marked(NEWER));
      });
    });
  } finally {
    await server.stop();
  }
});

test("a browser gets out of a newer page after a step back of the server", async ({
  browserType,
}) => {
  test.setTimeout(TEST_WAIT_MS);
  const first = await makeOtherPage(profilePath("first-page"), FIRST);
  const newer = await makeOtherPage(profilePath("newer-page"), NEWER);
  const server = await startTestServer({
    httpsPort: SERVER_PORT,
    ...serverOf(first),
  });
  try {
    await setUpHomeOf(browserType, server);
    await inWebAppBrowser(browserType, async (context) => {
      // Not set up: the page is kept as soon as its set-up shows.
      const tab = await openAt(context, addressOf(server));
      const isOpen = async (version: string) => {
        await expect(heading(tab, "Hello")).toBeVisible();
        expect(await marksOf(tab)).toEqual(marked(version));
      };
      await isOpen(FIRST);
      await isKept(tab, FIRST);

      await test.step("one that only waited does not take over", async () => {
        await changeOver(server, newer);
        await newerWaits(tab, [FIRST, NEWER]);
        await changeOver(server, first);
        // Not refused: the page in use is no newer one.
        expect(await fetchWorker(tab)).not.toBe("redundant");
        await tab.reload();
        await isOpen(FIRST);
        await tryAgainAfterFault(tab);
        await isOpen(FIRST);
        await isKept(tab, FIRST);
      });

      await test.step("one that is in use gives way when it does not work", async () => {
        await changeOver(server, newer);
        await newerWaits(tab, [FIRST, NEWER]);
        const pastWorker =
          browserType.name() === "chromium"
            ? await openPastWorker(context, addressOf(server))
            : undefined;
        await tryAgainAfterFault(tab);
        // That tab loads anew too, and then the worker answers for it.
        await pastWorker?.waitForFunction(
          () =>
            !("isBeforeChange" in window) &&
            navigator.serviceWorker.controller !== null,
        );
        await pastWorker?.close();
        await isOpen(NEWER);
        await isKept(tab, NEWER);

        await changeOver(server, first);
        expect(await fetchWorker(tab)).toBe("redundant");
        await tab.reload();
        await isOpen(NEWER);
        await tryAgainAfterFault(tab);
        await isOpen(FIRST);
        await isKept(tab, FIRST);
      });
    });
  } finally {
    await server.stop();
  }
});

test("at an older home a browser goes back to its page only when nothing is set up", async ({
  browserType,
}) => {
  test.setTimeout(TEST_WAIT_MS);
  // The core in the page is really newer than the server after the step back.
  const real = await makeOtherPage(profilePath("real-page"), REAL_VERSION);
  const older = await makeOtherPage(
    profilePath("older-page"),
    OLDER_THAN_REAL,
    OLDER_THAN_REAL,
  );
  const server = await startTestServer({
    httpsPort: SERVER_PORT,
    ...serverOf(real),
  });
  const address = addressOf(server);
  /** It has home's page, which home greets. */
  const wentBack = async (tab: Page) => {
    await expect(markOfPage(tab, OLDER_THAN_REAL)).toBeAttached({
      timeout: RETRY_WAIT_MS,
    });
    await expect(heading(tab, "Hello")).toBeVisible();
    expect(await marksOf(tab)).toEqual(marked(OLDER_THAN_REAL));
    await isKept(tab, OLDER_THAN_REAL);
  };
  try {
    await setUpHomeOf(browserType, server);
    await inWebAppBrowser(
      browserType,
      async (ofPerson) => {
        const kept = await ofPerson.newPage();
        await trace(kept);
        await kept.goto(address);
        await setUpLaptop(kept, server);
        await isKept(kept, REAL_VERSION);

        await inWebAppBrowser(
          browserType,
          async (ofNobody) => {
            const tab = await openAt(ofNobody, address);
            await expect(heading(tab, "Hello")).toBeVisible();
            await isKept(tab, REAL_VERSION);
            await changeOver(server, older);
            await test.step("by itself, when nothing is set up", () =>
              wentBack(tab));
          },
          "of-nobody",
        );

        await test.step("never when it is set up: it says nothing to home", async () => {
          await kept.reload();
          await expect(area(kept, "Overview")).toBeVisible();
          await expect
            .poll(
              async () =>
                (await receivedOf(kept, "session.connect_failed")).filter(
                  ({ failure }) => failure === "older_server",
                ).length,
              { timeout: RETRY_WAIT_MS },
            )
            .toBeGreaterThanOrEqual(2);
          expect(await receivedOf(kept, "session.welcome")).toEqual([]);
          await expect(area(kept, "Overview")).toBeVisible();
          expect(await marksOf(kept)).toEqual(marked(REAL_VERSION));
        });

        await test.step("and by itself after a reset", async () => {
          await area(kept, "Settings").click();
          await kept.getByRole("button", { name: "Dangerous actions" }).click();
          await confirmAction(kept, "Reset this app", "Reset");
          await wentBack(kept);
        });
      },
      "of-a-person",
    );
  } finally {
    await server.stop();
  }
});

test("before the server's first set-up is finished no address is kept", async ({
  browserType,
}) => {
  test.setTimeout(TEST_WAIT_MS);
  const server = await startTestServer({ httpsPort: SERVER_PORT });
  const typed = `${server.origin}/app/`;
  const household = addressOf(server);
  try {
    await inWebAppBrowser(browserType, async (context) => {
      const early = await openAt(context, typed);
      await expect(heading(early, "Finish setting up Heem")).toBeVisible();
      const second = await openAt(context, typed);
      await expect(
        heading(second, "Heem is open in another tab"),
      ).toBeVisible();
      // Loaded again, as somebody does who waits.
      await second.reload();
      await expect(
        heading(second, "Heem is open in another tab"),
      ).toBeVisible();
      for (const tab of [early, second]) {
        const found = await tab.evaluate(async () => ({
          hasWorker:
            (await navigator.serviceWorker.getRegistration()) !== undefined,
          caches: await caches.keys(),
        }));
        expect(found).toEqual({ hasWorker: false, caches: [] });
      }
      await early.close();

      await setUpHomeOf(browserType, server);
      await second.reload();
      await expect(heading(second, "Hello")).toBeVisible();
      await expect(second).toHaveURL(household);
      await second.close();
      const next = await openAt(context, typed);
      await expect(heading(next, "Hello")).toBeVisible();
      await expect(next).toHaveURL(household);
      // From now on it is kept, at the right address.
      await expect
        .poll(() => keptPages(next), { timeout: KEEP_WAIT_MS })
        .toHaveLength(1);
    });
  } finally {
    await server.stop();
  }
});
