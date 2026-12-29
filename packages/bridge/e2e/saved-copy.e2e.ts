// The web app's core keeps its state in the browser: after a restart, with a
// second tab, and when the browser refuses a save. No server runs behind it.
import { randomBytes } from "node:crypto";
import { mkdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { expect, type Page } from "@playwright/test";
import {
  expectStored,
  hasStored,
  inBrowser,
  openTab,
  profilePath,
  received,
  send,
  test,
} from "./browser";
import { PAGE_ORIGIN } from "./page-address";

const MEGABYTE = 1024 * 1024;

/** How long the worker of an older tab stands still, at least. A tab in the
 * background may slow its timers down to one a second, which is not a pause. */
const PAUSE_MS = 3000;

/** Go to a place in the app, which the core keeps. */
function goTo(page: Page, location: string) {
  return send(page, "session.page_location", { location });
}

/** The core tells a page that opens where it was. */
async function expectKeptLocation(page: Page, location: string) {
  await expect
    .poll(() => received(page, "session.page_location"))
    .toEqual([{ location }]);
}

/** The page's worker ran before `from` and after `to`, and never in between. */
async function expectStoodStill(page: Page, from: number, to: number) {
  const pulses = () => page.evaluate(() => window.savedCopy.pulses);
  await expect
    .poll(async () => (await pulses()).some((pulse) => pulse > to))
    .toBe(true);
  const all = await pulses();
  expect(all.some((pulse) => pulse < from)).toBe(true);
  expect(all.filter((pulse) => pulse > from && pulse < to)).toEqual([]);
}

/** What the browser says about the room for this site, for the log. */
function storageEstimate(page: Page) {
  return page.evaluate(() => navigator.storage.estimate());
}

async function expectSaveFailed(page: Page, reason: string) {
  await expect
    .poll(() => received(page, "device_copy.save_failed"))
    .toEqual([{ reason }]);
}

test("the copy is still there after the browser was closed", async ({
  browserType,
}) => {
  await inBrowser(browserType, async (context) => {
    const tab = await openTab(context);
    await goTo(tab, "before_the_restart");
    await expectStored(tab, "before_the_restart");
  });
  await inBrowser(browserType, async (context) => {
    await expectKeptLocation(await openTab(context), "before_the_restart");
  });
});

/** Pause the tab's worker: while it does nothing, or right after it handed the
 * write of `lastWrite` to the browser. Gives the time from which it stands
 * still. */
function pause(page: Page, lastWrite: string | undefined) {
  return page.evaluate((location) => {
    if (!location) return window.savedCopy.pauseWorker("now");
    const paused = window.savedCopy.pauseWorker("after_next_commit");
    window.savedCopy.send("session.page_location", { location });
    return paused;
  }, lastWrite);
}

for (const lastWrite of [undefined, "as_it_paused"]) {
  const title = "a tab that wakes up can not write over a newer tab";
  test(
    lastWrite ? `${title}, paused in a write` : title,
    async ({ browserName, browserType }) => {
      test.skip(
        lastWrite !== undefined && browserName !== "chromium",
        "commit() is not called here, so a tab paused in a write holds the newer one up",
      );
      await inBrowser(browserType, async (context) => {
        const older = await openTab(context);
        await goTo(older, "of_the_older_tab");
        await expectStored(older, "of_the_older_tab");
        const pausedFrom = await pause(older, lastWrite);

        // The newer tab opens and writes while the older one stands still. It
        // finds the last write, which the browser finished without that tab.
        const newer = await openTab(context);
        await expectKeptLocation(newer, lastWrite ?? "of_the_older_tab");
        await goTo(newer, "of_the_newer_tab");
        await expectStored(newer, "of_the_newer_tab");
        await newer.waitForTimeout(PAUSE_MS);

        const pausedTo = await older.evaluate(() =>
          window.savedCopy.wakeWorker(),
        );
        await goTo(older, "too_late");
        await expectSaveFailed(older, "place_taken");
        await expectStoodStill(older, pausedFrom, pausedTo);

        expect(await hasStored(newer, "too_late")).toBe(false);
        await expectKeptLocation(await openTab(context), "of_the_newer_tab");
      });
    },
  );
}

test("a save the browser refuses is told, and the change is gone", async ({
  browserName,
  browserType,
}) => {
  const room = 10 * MEGABYTE;
  // Random, since Firefox makes what it stores smaller where it can.
  const tooLarge = randomBytes(15 * MEGABYTE).toString("base64");
  const partOfIt = tooLarge.slice(MEGABYTE, MEGABYTE + 40);
  if (browserName === "firefox") {
    // Firefox reads the room of all sites when it starts, in kilobytes.
    // Playwright's own option for its settings comes too late for that.
    const setting = "dom.quotaManager.temporaryStorage.fixedLimit";
    await mkdir(profilePath(), { recursive: true });
    await writeFile(
      join(profilePath(), "user.js"),
      `user_pref("${setting}", ${room / 1024});\n`,
    );
  }
  await inBrowser(browserType, async (context) => {
    // Set before the page opens: the browser remembers for a while how much
    // room it found. The database itself fits easily.
    if (browserName === "chromium") {
      const browser = await context.newCDPSession(await context.newPage());
      await browser.send("Storage.overrideQuotaForOrigin", {
        origin: PAGE_ORIGIN,
        quotaSize: room,
      });
    }

    const tab = await openTab(context);
    await goTo(tab, "before_the_refusal");
    await expectStored(tab, "before_the_refusal");
    const roomBefore = await storageEstimate(tab);
    const failures = () => received(tab, "device_copy.save_failed");
    try {
      await goTo(tab, tooLarge);
      await expectSaveFailed(tab, "full");
      expect(await hasStored(tab, "before_the_refusal")).toBe(true);

      // The tab itself does not have it any more either: what it still had
      // would go along with its next save, which would then not fit. Firefox
      // may refuse that small save too, while its own log still fills the room.
      // Then it is told, like any other.
      await goTo(tab, "after_the_refusal");
      const isStored = () => hasStored(tab, "after_the_refusal");
      await expect
        .poll(async () => (await isStored()) || (await failures()).length > 1)
        .toBe(true);
      const stored = await isStored();
      if (browserName === "chromium") expect(stored).toBe(true);
      const full = { reason: "full" };
      expect(await failures()).toEqual(stored ? [full] : [full, full]);
      expect(await hasStored(tab, partOfIt)).toBe(false);

      await expectKeptLocation(
        await openTab(context),
        stored ? "after_the_refusal" : "before_the_refusal",
      );
    } catch (error) {
      // Shows whether the browser kept to the room above, and whether what it
      // stored fits together.
      console.log("The storage of the site:", {
        roomBefore,
        roomAfter: await storageEstimate(tab),
        failures: await failures(),
        stores: await tab
          .evaluate(() => window.savedCopy.describeStores())
          .catch(String),
      });
      throw error;
    }
  });
});
