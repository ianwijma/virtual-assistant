// What the tests of the saved copy share: a browser, its tabs, and the messages
// of the test page.
import {
  type BrowserContext,
  chromium,
  expect,
  type Page,
  test,
} from "@playwright/test";
import type { Messages } from "../src/types/protocol";
import { PAGE_ORIGIN } from "./page-address";

/** The one error that belongs here: the page's server does not run. */
const EXPECTED_ERROR = /^WebSocket connection to /;

/**
 * Work in a browser whose profile is kept for the whole test. An error in a
 * page or its worker fails the test, and a failed test prints the console.
 * Another `profileName` is another browser.
 */
export async function inBrowser<T>(
  work: (context: BrowserContext) => Promise<T>,
  profileName = "profile",
): Promise<T> {
  const profile = test.info().outputPath(profileName);
  const context = await chromium.launchPersistentContext(profile, {
    // The page has a certificate of its own. The flag covers the core's worker,
    // which opens the connection.
    ignoreHTTPSErrors: true,
    args: ["--ignore-certificate-errors"],
  });
  const consoleLines: string[] = [];
  const errors: string[] = [];
  context.on("page", (page) => {
    page.on("console", (message) => {
      const line = `${message.type()}: ${message.text()}`;
      consoleLines.push(line);
      if (message.type() === "error" && !EXPECTED_ERROR.test(message.text())) {
        errors.push(line);
      }
    });
    page.on("pageerror", (error) => {
      consoleLines.push(`uncaught: ${error}`);
      errors.push(`uncaught: ${error}`);
    });
  });
  try {
    const result = await work(context);
    expect(errors, "errors in the browser").toEqual([]);
    return result;
  } catch (error) {
    console.log("The console of the browser:", consoleLines);
    throw error;
  } finally {
    await context.close();
  }
}

/** A new tab with the bridge started. It takes the copy from an older one. */
export async function openTab(context: BrowserContext) {
  const page = await context.newPage();
  await page.goto(PAGE_ORIGIN);
  await page.waitForFunction(() => window.savedCopy !== undefined);
  return page;
}

/** Freeze a tab, as a browser may do with one in the background. */
export async function freezeTab(context: BrowserContext, page: Page) {
  const tab = await context.newCDPSession(page);
  await tab.send("Page.setWebLifecycleState", { state: "frozen" });
}

export function send(page: Page, type: string, body: unknown) {
  return page.evaluate(([type, body]) => window.savedCopy.send(type, body), [
    type,
    body,
  ] as const);
}

/** Send a message, and give the body of its answer, which must be an `answer`. */
export async function ask<
  T extends keyof Messages,
  Answer extends keyof Messages,
>(
  page: Page,
  type: T,
  body: Messages[T],
  answer: Answer,
): Promise<Messages[Answer]> {
  const envelope = await page.evaluate(
    ({ type, body }) => window.savedCopy.ask(type, body),
    { type: type as string, body: body as unknown },
  );
  if (envelope.type !== answer) {
    throw new Error(
      `${type} was answered by ${envelope.type}, not by ${answer}: ${JSON.stringify(envelope.body)}`,
    );
  }
  return envelope.body as Messages[Answer];
}

/** The bodies of the messages of one type that the core sent to the page. */
export function received(page: Page, type: string) {
  return page.evaluate(
    (type) =>
      window.savedCopy.received
        .filter((envelope) => envelope.type === type)
        .map((envelope) => envelope.body),
    type,
  );
}

export function hasStored(page: Page, text: string) {
  return page.evaluate((text) => window.savedCopy.hasStored(text), text);
}

export async function expectStored(page: Page, text: string) {
  await expect.poll(() => hasStored(page, text)).toBe(true);
}
