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

/** A report from the admin panel, which tells the open web apps of the admins. */
async function reportBug(panel: Page, words: string) {
  const { type } = await ask(panel, "feedback.file", {
    device_report_key: words,
    kind: "bug_report",
    words,
    app_version: "",
    platform: "browser",
    device_type: "Admin panel",
    app_log_lines: [],
    pictures_base64: [],
  });
  expect(type).toBe("feedback.filed");
}

const reported = (words: string) => [
  { title: expect.stringMatching(/^Bug report from /), body: words },
];

test("a personal browser shows notifications while it is out of view", async ({
  browser,
}) => {
  const server = await startTestServer();
  // What the page asked of the browser, printed when the test fails.
  const steps: string[] = [];
  try {
    const context = await browser.newContext();
    const panel = await context.newPage();
    await panel.goto(server.origin);
    await setUp(panel, server);
    await context.grantPermissions(["notifications"], {
      origin: new URL(webAppAddress(server)).origin,
    });

    const webApp = await context.newPage();
    webApp.on("console", (line) => steps.push(line.text()));
    await webApp.addInitScript(() => {
      const { prototype } = ServiceWorkerRegistration;
      const show = prototype.showNotification;
      prototype.showNotification = async function (title, options) {
        console.log(`asks to show: ${title}`);
        await show.call(this, title, options);
        const all = await this.getNotifications();
        console.log(`shown: the browser has ${all.length}`);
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

    await reportBug(panel, "The list does not scroll");
    // The row comes before the card that the page shows for it.
    const row = webApp.getByText(/^Bug report from /).first();
    await expect(row).toBeVisible();
    await expect
      .poll(() => steps.filter((step) => step.startsWith("shown:")).length)
      .toBe(1);
    await expect
      .poll(() => shown(webApp))
      .toEqual(reported("The list does not scroll"));

    await row.click({ button: "right" });
    await webApp.getByRole("menuitem", { name: "Mark as settled" }).click();
    await expect.poll(() => shown(webApp)).toEqual([]);

    await reportBug(panel, "The clock is wrong");
    // Only then the browser is asked: one that is asked while it still puts up a
    // notification may lose it.
    await expect
      .poll(() => steps.filter((step) => step.startsWith("shown:")).length)
      .toBe(2);
    await expect
      .poll(() => shown(webApp))
      .toEqual(reported("The clock is wrong"));
    await area(webApp, "Settings").click();
    await webApp.getByRole("button", { name: "Dangerous actions" }).click();
    await webApp.getByRole("button", { name: "Sign out" }).click();
    await webApp.getByPlaceholder("Type it here").fill("Sign out");
    await webApp.getByRole("button", { name: "Sign out" }).click();
    await expect(heading(webApp, "Hello")).toBeVisible();
    expect(await shown(webApp)).toEqual([]);
  } catch (error) {
    console.log(`The web app said:\n${steps.join("\n")}`);
    throw error;
  } finally {
    await server.stop();
  }
});
