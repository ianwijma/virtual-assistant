// What the tests of the saved copy share: a browser, its tabs, and the messages
// of the test page.
import {
  type BrowserContext,
  type BrowserType,
  expect,
  type Page,
  test as playwrightTest,
} from "@playwright/test";
import type { Messages } from "../src/types/protocol";
import { PAGE_ORIGIN } from "./page-address";

/** `browserType` is the browser of the project, see playwright.config.ts. */
export const test = playwrightTest.extend<{ browserType: BrowserType }>({
  browserType: ({ playwright, browserName }, use) =>
    use(playwright[browserName]),
});

/** Where the core looks for its server. While none runs there, an error that
 * names it belongs here. Each browser has its own words for it. */
const SERVER_ADDRESS = `${PAGE_ORIGIN.replace(/^https/, "wss")}/connection`;
/** Asked before every connection. Its error names it only as its source. */
const VERSION_ADDRESS = `${PAGE_ORIGIN}/app/version.json`;
/**
 * A machine without a graphics card gives Firefox no WebGL. The page then shows
 * the still picture in place of the moving figure, and three.js says why.
 */
const NO_WEBGL_IN_FIREFOX = [
  "error: THREE.WebGLRenderer: A WebGL context could not be created. Reason:  WebGL creation failed:",
  "error: THREE.WebGLRenderer: THREE.WebGLRenderer: Error creating WebGL context.",
];

export function profilePath(profileName = "profile") {
  return test.info().outputPath(profileName);
}

/**
 * Work in a browser whose profile is kept for the whole test. An error in a
 * page or its worker fails the test, unless it is an `expectedError`, and a
 * failed test prints the console and what each page showed. Another `profileName`
 * is another browser.
 */
export async function inBrowser<T>(
  browserType: BrowserType,
  work: (context: BrowserContext) => Promise<T>,
  profileName = "profile",
  expectedError?: RegExp,
  /** Only for Chromium. */
  chromiumArguments: string[] = [],
  /** Only for Firefox. */
  firefoxUserPrefs: Record<string, string | number | boolean> = {},
): Promise<T> {
  const isExpected = (line: string) => expectedError?.test(line) ?? false;
  const profile = profilePath(profileName);
  const context = await browserType.launchPersistentContext(profile, {
    // The page has a certificate of its own. Chromium's flag covers the core's
    // worker, which opens the connection.
    ignoreHTTPSErrors: true,
    args:
      browserType.name() === "chromium"
        ? ["--ignore-certificate-errors", ...chromiumArguments]
        : [],
    firefoxUserPrefs: {
      // Playwright debugs each page. Firefox then keeps the stack of every promise,
      // as it does for a person only while the developer tools are open. The core
      // of the web app has its wasm inside its script, so the name of each wasm
      // frame in such a stack is an address of 5 MB: the first opening took 16
      // seconds in place of one (measured in pull request 1026).
      "javascript.options.asyncstack": false,
      ...firefoxUserPrefs,
    },
  });
  const consoleLines: string[] = [];
  const errors: string[] = [];
  context.on("page", (page) => {
    page.on("console", (message) => {
      const line = `${message.type()}: ${message.text()}`;
      consoleLines.push(line);
      const isKnown =
        line.includes(SERVER_ADDRESS) ||
        message.location().url === VERSION_ADDRESS ||
        (browserType.name() === "firefox" &&
          NO_WEBGL_IN_FIREFOX.some((start) => line.startsWith(start))) ||
        isExpected(line);
      if (message.type() === "error" && !isKnown) errors.push(line);
    });
    page.on("pageerror", (error) => {
      const line = `uncaught: ${error}`;
      consoleLines.push(line);
      if (!isExpected(line)) errors.push(line);
    });
  });
  try {
    const result = await work(context);
    expect(errors, "errors in the browser").toEqual([]);
    return result;
  } catch (error) {
    console.log("The console of the browser:", consoleLines);
    for (const page of context.pages()) {
      // A page that is gone must not hide why the test failed.
      const shown = await page
        .locator("body")
        .ariaSnapshot({ timeout: 5000 })
        .catch((reason) => `${reason}`);
      console.log(`${page.url()} showed:\n${shown}`);
    }
    throw error;
  } finally {
    await context.close();
  }
}

/** A new tab with the bridge started. It takes the copy from an older one. */
export async function openTab(context: BrowserContext, path = "/") {
  const page = await context.newPage();
  await page.goto(PAGE_ORIGIN + path);
  await page.waitForFunction(() => window.savedCopy !== undefined);
  return page;
}

/** Make a tab's worker stand still, as a browser may do in the background. */
export async function pauseTab(page: Page) {
  await page.evaluate(() => window.savedCopy.pauseWorker("now"));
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
