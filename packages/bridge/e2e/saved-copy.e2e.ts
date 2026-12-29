// The web app's core keeps its state in the browser: after a restart, with a
// second tab, and when the browser refuses a save. No server runs behind it.
import { expect, type Page, test } from "@playwright/test";
import {
  expectStored,
  hasStored,
  inBrowser,
  openTab,
  received,
  send,
} from "./browser";
import { PAGE_ORIGIN } from "./page-address";

const MEGABYTE = 1024 * 1024;

/** How long an older tab is frozen. A tab in the background may slow its timers
 * down to one a second, which is not frozen. */
const FROZEN_MS = 3000;

/** Go to a place in the app, which the core keeps. */
function goTo(page: Page, location: string) {
  return send(page, "session.page_location", { location });
}

/** The core tells a page that opens where it was: at one of these places. */
async function expectKeptLocation(page: Page, ...locations: string[]) {
  await expect
    .poll(() => received(page, "session.page_location"))
    .toHaveLength(1);
  const [kept] = await received(page, "session.page_location");
  expect(locations.map((location) => ({ location }))).toContainEqual(kept);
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

test("the copy is still there after the browser was closed", async () => {
  await inBrowser(async (context) => {
    const tab = await openTab(context);
    await goTo(tab, "before_the_restart");
    await expectStored(tab, "before_the_restart");
  });
  await inBrowser(async (context) => {
    await expectKeptLocation(await openTab(context), "before_the_restart");
  });
});

for (const lastWrite of [undefined, "as_it_froze"]) {
  const title = "a tab that wakes up can not write over a newer tab";
  test(lastWrite ? `${title}, nor finish a write` : title, async () => {
    await inBrowser(async (context) => {
      const older = await openTab(context);
      await goTo(older, "of_the_older_tab");
      await expectStored(older, "of_the_older_tab");
      const olderTab = await context.newCDPSession(older);
      if (lastWrite) await goTo(older, lastWrite);
      await olderTab.send("Page.setWebLifecycleState", { state: "frozen" });

      const newer = await openTab(context);
      // How far the last write came depends on the moment of the freeze.
      const stored = ["of_the_older_tab"];
      if (lastWrite) stored.push(lastWrite);
      await expectKeptLocation(newer, ...stored);
      const frozenFrom = Date.now();
      await goTo(newer, "of_the_newer_tab");
      await expectStored(newer, "of_the_newer_tab");
      await newer.waitForTimeout(FROZEN_MS);

      const frozenTo = Date.now();
      await olderTab.send("Page.setWebLifecycleState", { state: "active" });
      await goTo(older, "too_late");
      await expectSaveFailed(older, "place_taken");
      await expectStoodStill(older, frozenFrom, frozenTo);

      await expectKeptLocation(await openTab(context), "of_the_newer_tab");
    });
  });
}

test("a save the browser refuses is told, and the change is gone", async () => {
  await inBrowser(async (context) => {
    // Set before the page opens: the browser remembers for a while how much
    // room it found. The database itself fits easily.
    const browser = await context.newCDPSession(await context.newPage());
    await browser.send("Storage.overrideQuotaForOrigin", {
      origin: PAGE_ORIGIN,
      quotaSize: 10 * MEGABYTE,
    });

    const tab = await openTab(context);
    await goTo(tab, "before_the_refusal");
    await expectStored(tab, "before_the_refusal");
    const roomBefore = await storageEstimate(tab);
    await goTo(tab, "x".repeat(20 * MEGABYTE));
    try {
      await expectSaveFailed(tab, "full");
    } catch (error) {
      // Shows whether the browser kept to the quota above.
      const roomAfter = await storageEstimate(tab);
      console.log("The room for the site:", { roomBefore, roomAfter });
      throw error;
    }
    expect(await hasStored(tab, "before_the_refusal")).toBe(true);

    // The tab itself does not have it any more either: what it still had would
    // go along with its next save, which would then not fit.
    await goTo(tab, "after_the_refusal");
    await expectStored(tab, "after_the_refusal");
    expect(await hasStored(tab, "x".repeat(1000))).toBe(false);
    await expectSaveFailed(tab, "full");

    await expectKeptLocation(await openTab(context), "after_the_refusal");
  });
});
