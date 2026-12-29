/// <reference types="node" />
import { expect, type Page, test } from "@playwright/test";
import { ask, setUp } from "./panelSteps";
import { startTestServer } from "./testServer";
import { area, heading, setUpAsPersonal, webAppAddress } from "./webAppSteps";

test.use({
  // The headless shell shows no notifications: the whole browser does.
  channel: "chromium",
  // The household's address that `setUp` chooses leads to the test server.
  launchOptions: {
    args: [
      "--ignore-certificate-errors",
      "--host-resolver-rules=MAP heem.invalid 127.0.0.1",
    ],
  },
});

/** What the browser shows of the web app's notifications now. */
const shown = (webApp: Page) =>
  webApp.evaluate(async () => {
    const registration = await navigator.serviceWorker.getRegistration();
    const all = (await registration?.getNotifications()) ?? [];
    return all.map(({ title, body }) => ({ title, body }));
  });

/** A report in the web app's own settings, which tells the admins. */
async function reportBug(webApp: Page, words: string) {
  await area(webApp, "Settings").click();
  await webApp.getByRole("button", { name: "Feedback", exact: true }).click();
  await webApp.getByRole("button", { name: "Report a bug" }).click();
  await webApp.getByLabel("What went wrong?").fill(words);
  await webApp.getByRole("button", { name: "Send", exact: true }).click();
}

const reported = (words: string) => [
  { title: expect.stringMatching(/^Bug report from /), body: words },
];

test("a personal browser shows notifications while it is out of view", async ({
  browser,
}) => {
  const server = await startTestServer();
  try {
    const context = await browser.newContext();
    const panel = await context.newPage();
    await panel.goto(server.origin);
    await setUp(panel, server);
    await context.grantPermissions(["notifications"], {
      origin: new URL(webAppAddress(server)).origin,
    });

    const webApp = await context.newPage();
    webApp.on("console", (line) => {
      if (line.type() !== "log") console.log(`[web app] ${line.text()}`);
    });
    // What the page asks of the browser, and how that ends.
    await webApp.addInitScript(() => {
      const { prototype } = ServiceWorkerRegistration;
      const show = prototype.showNotification;
      prototype.showNotification = async function (title, options) {
        console.warn(`asks to show: ${title}`);
        await show.call(this, title, options);
        const all = await this.getNotifications();
        console.warn(`shown, the browser says that it has ${all.length}`);
      };
      // What the core hands to the page of reports and notifications.
      const OwnWorker = window.Worker;
      window.Worker = class extends OwnWorker {
        constructor(path: string | URL, options?: WorkerOptions) {
          super(path, options);
          this.addEventListener("message", ({ data }) => {
            const text = typeof data === "string" ? data : JSON.stringify(data);
            if (/notifications\.|feedback/.test(text)) {
              console.warn(`core: ${text.slice(0, 300)}`);
            }
          });
        }
      };
    });
    await webApp.goto(webAppAddress(server));
    await setUpAsPersonal(webApp, server, "Laptop");
    const card = webApp.getByText("Get notifications here");
    await webApp.getByRole("button", { name: "Turn on" }).click();
    await expect(card).toHaveCount(0);
    // The card goes when the browser refuses, too.
    expect(await webApp.evaluate(() => Notification.permission)).toBe(
      "granted",
    );
    // No tab goes behind another here: the page is told that it is hidden. With
    // no `visibilitychange`, so that the web app stays as it is.
    await webApp.evaluate(() => {
      Object.defineProperty(document, "visibilityState", {
        configurable: true,
        get: () => "hidden",
      });
    });

    await reportBug(webApp, "The list does not scroll");
    // Home has told this page of it: the card that the page shows itself.
    try {
      await expect(
        webApp.getByText(/^Bug report from /).first(),
      ).toBeAttached();
    } catch (error) {
      console.log(await webApp.locator("body").ariaSnapshot());
      const { type, body } = await ask(panel, "feedback.list", {});
      console.log(`home has: ${type} ${JSON.stringify(body)}`);
      throw error;
    }
    await expect
      .poll(() => shown(webApp))
      .toEqual(reported("The list does not scroll"));

    await area(webApp, "Overview").click();
    // The row comes before the card that the page shows for it.
    const row = webApp.getByText(/^Bug report from /).first();
    await row.click({ button: "right" });
    await webApp.getByRole("menuitem", { name: "Mark as settled" }).click();
    await expect.poll(() => shown(webApp)).toEqual([]);

    await reportBug(webApp, "The clock is wrong");
    await expect
      .poll(() => shown(webApp))
      .toEqual(reported("The clock is wrong"));
    await webApp.getByRole("button", { name: "Dangerous actions" }).click();
    await webApp.getByRole("button", { name: "Sign out" }).click();
    await webApp.getByPlaceholder("Type it here").fill("Sign out");
    await webApp.getByRole("button", { name: "Sign out" }).click();
    await expect(heading(webApp, "Hello")).toBeVisible();
    expect(await shown(webApp)).toEqual([]);
  } finally {
    await server.stop();
  }
});
