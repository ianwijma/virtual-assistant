// The web app's core keeps its state in the browser: after a restart, with a
// second tab, and when the browser refuses a save. No server runs behind it.
import { randomBytes } from "node:crypto";
import { mkdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import {
  type BrowserContext,
  type BrowserType,
  expect,
  type Page,
} from "@playwright/test";
import {
  ask,
  expectStored,
  hasStored,
  inBrowser,
  openTab,
  pauseTab,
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

/** A tab that opens after a clear finds an empty copy, and can keep one. */
async function expectNewCopy(page: Page) {
  const identity = "device_copy.identity";
  expect(await ask(page, "device_copy.identity_read", {}, identity)).toEqual(
    {},
  );
  expect(await received(page, "session.page_location")).toEqual([]);
  await goTo(page, "after_the_clear");
  await expectStored(page, "after_the_clear");
}

test("a household device still waits for an admin after a restart", async ({
  browserType,
}) => {
  const registration = {
    waiting_token: "a-secret-token",
    device_name: "Kitchen",
    room_name: "Kitchen",
  };
  const answer = "device_copy.waiting_registration";
  const read = (page: Page) =>
    ask(page, "device_copy.waiting_registration_read", {}, answer);
  await inBrowser(browserType, async (context) => {
    const tab = await openTab(context);
    expect(await read(tab)).toEqual({});
    const save = "device_copy.waiting_registration_save";
    const saved = await ask(tab, save, registration, answer);
    expect(saved).toEqual({ registration });
    // The answer came once it was stored.
    expect(await hasStored(tab, registration.waiting_token)).toBe(true);
  });
  await inBrowser(browserType, async (context) => {
    const tab = await openTab(context);
    expect(await read(tab)).toEqual({ registration });
    const forget = "device_copy.waiting_registration_forget";
    expect(await ask(tab, forget, {}, answer)).toEqual({});
    expect(await read(await openTab(context))).toEqual({});
  });
});

test("a cleared copy is gone, also for a tab that was paused", async ({
  browserType,
}) => {
  await inBrowser(browserType, async (context) => {
    const older = await openTab(context);
    await goTo(older, "of_the_older_tab");
    await expectStored(older, "of_the_older_tab");
    // The tab that clears opened first, so the paused one has the copy.
    const clearing = await openTab(context);
    // It has the copy: one that is still opening it would fail at the next tab.
    await expectKeptLocation(clearing, "of_the_older_tab");
    const paused = await openTab(context);
    await expectKeptLocation(paused, "of_the_older_tab");
    await pauseTab(paused);

    await clearing.evaluate(() => window.savedCopy.clear());
    expect(await hasStored(clearing, "of_the_older_tab")).toBe(false);

    await paused.evaluate(() => window.savedCopy.wakeWorker());
    await goTo(paused, "too_late");
    await expectSaveFailed(paused, "place_taken");
    expect(await hasStored(clearing, "too_late")).toBe(false);
    await expectNewCopy(await openTab(context));
  });
});

test("a damaged copy is told as damaged, and can be cleared", async ({
  browserType,
}) => {
  await inBrowser(browserType, async (context) => {
    const tab = await openTab(context);
    await goTo(tab, "before_the_damage");
    await expectStored(tab, "before_the_damage");
  });
  await inBrowser(
    browserType,
    async (context) => {
      const tab = await openTab(context);
      // Its own core has read the copy by then, and writes nothing.
      await expectKeptLocation(tab, "before_the_damage");
      await tab.evaluate(() => window.savedCopy.damage());

      const damaged = await openTab(context);
      await expect
        .poll(() => damaged.evaluate(() => window.savedCopy.openFailures))
        .toMatchObject([{ reason: "damaged" }]);
      await damaged.evaluate(() => window.savedCopy.clear());
      await expectNewCopy(await openTab(context));
    },
    "profile",
    /damaged|bridge: transport failed/,
  );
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
        // It never connects again: the server would end the connection of the
        // newer tab for it.
        await expect
          .poll(async () => {
            await send(older, "session.retry", {});
            return (await received(older, "session.connect_failed")).at(-1);
          })
          .toMatchObject({ reason: "this program may not connect any more" });

        expect(await hasStored(newer, "too_late")).toBe(false);
        await expectKeptLocation(await openTab(context), "of_the_newer_tab");
      });
    },
  );
}

/** Work in a browser with 10 MB of room for the site. */
async function inLittleRoom(
  browserType: BrowserType,
  work: (context: BrowserContext) => Promise<void>,
) {
  const room = 10 * MEGABYTE;
  if (browserType.name() === "firefox") {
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
    if (browserType.name() === "chromium") {
      const browser = await context.newCDPSession(await context.newPage());
      await browser.send("Storage.overrideQuotaForOrigin", {
        origin: PAGE_ORIGIN,
        quotaSize: room,
      });
    }
    await work(context);
  });
}

test("a copy is cleared also when the storage is full", async ({
  browserType,
}) => {
  await inLittleRoom(browserType, async (context) => {
    const tab = await openTab(context);
    await goTo(tab, "before_the_clear");
    await expectStored(tab, "before_the_clear");
    const roomBefore = await storageEstimate(tab);
    try {
      await tab.evaluate(() => window.savedCopy.fillStorage());
      await tab.evaluate(() => window.savedCopy.clear());
      expect(await hasStored(tab, "before_the_clear")).toBe(false);
      await expectNewCopy(await openTab(context));
    } catch (error) {
      console.log("The storage of the site:", {
        roomBefore,
        roomAfter: await storageEstimate(tab),
        stores: await tab
          .evaluate(() => window.savedCopy.describeStores())
          .catch(String),
      });
      throw error;
    }
  });
});

test("a save the browser refuses is told, and the change is gone", async ({
  browserType,
}) => {
  // Random, since Firefox makes what it stores smaller where it can.
  const tooLarge = randomBytes(15 * MEGABYTE).toString("base64");
  const partOfIt = tooLarge.slice(MEGABYTE, MEGABYTE + 40);
  await inLittleRoom(browserType, async (context) => {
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
      // may refuse a small save too, while its own log still fills the room. Then
      // it is told, like any other, and a later one is stored.
      await expect
        .poll(async () => {
          await goTo(tab, "after_the_refusal");
          return hasStored(tab, "after_the_refusal");
        })
        .toBe(true);
      for (const { reason } of (await failures()) as { reason: string }[]) {
        expect(reason).toBe("full");
      }
      expect(await hasStored(tab, partOfIt)).toBe(false);

      await expectKeptLocation(await openTab(context), "after_the_refusal");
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
