// The web app's core keeps its state in the browser: after a restart, with a
// second tab, and when the browser refuses a save. No server runs behind it.
import {
  type BrowserContext,
  chromium,
  expect,
  type Page,
  test,
} from "@playwright/test";
import { PAGE_ORIGIN } from "./page-address";

const MEGABYTE = 1024 * 1024;

/** Work in a browser whose profile is kept for the whole test. */
async function inBrowser(work: (context: BrowserContext) => Promise<void>) {
  const profile = test.info().outputPath("profile");
  const context = await chromium.launchPersistentContext(profile);
  try {
    await work(context);
  } finally {
    await context.close();
  }
}

/** A new tab with the bridge started. It takes the copy from an older one. */
async function openTab(context: BrowserContext) {
  const page = await context.newPage();
  await page.goto(PAGE_ORIGIN);
  await page.waitForFunction(() => window.savedCopy !== undefined);
  return page;
}

function send(page: Page, type: string, body: unknown) {
  return page.evaluate(([type, body]) => window.savedCopy.send(type, body), [
    type,
    body,
  ] as const);
}

/** The bodies of the messages of one type that the core sent to the page. */
function received(page: Page, type: string) {
  return page.evaluate(
    (type) =>
      window.savedCopy.received
        .filter((envelope) => envelope.type === type)
        .map((envelope) => envelope.body),
    type,
  );
}

/** Go to a place in the app, which the core keeps. */
function goTo(page: Page, location: string) {
  return send(page, "session.page_location", { location });
}

async function expectStored(page: Page, text: string) {
  await expect
    .poll(() => page.evaluate((text) => window.savedCopy.hasStored(text), text))
    .toBe(true);
}

/** The core tells a page that opens where it was. */
async function expectKeptLocation(page: Page, location: string) {
  await expect
    .poll(() => received(page, "session.page_location"))
    .toEqual([{ location }]);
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

test("a tab that wakes up can not write over a newer tab", async () => {
  await inBrowser(async (context) => {
    const older = await openTab(context);
    await goTo(older, "of_the_older_tab");
    await expectStored(older, "of_the_older_tab");
    const olderTab = await context.newCDPSession(older);
    await olderTab.send("Page.setWebLifecycleState", { state: "frozen" });

    const newer = await openTab(context);
    await expectKeptLocation(newer, "of_the_older_tab");
    await goTo(newer, "of_the_newer_tab");
    await expectStored(newer, "of_the_newer_tab");

    await olderTab.send("Page.setWebLifecycleState", { state: "active" });
    await goTo(older, "too_late");
    await expectSaveFailed(older, "place_taken");

    await expectKeptLocation(await openTab(context), "of_the_newer_tab");
  });
});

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
    await goTo(tab, "x".repeat(20 * MEGABYTE));
    await expectSaveFailed(tab, "full");

    await expectKeptLocation(await openTab(context), "before_the_refusal");
  });
});
