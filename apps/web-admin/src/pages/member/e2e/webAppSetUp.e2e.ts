/// <reference types="node" />
import type { WaitingDevices } from "@heem/bridge";
import { type BrowserContext, expect, test } from "@playwright/test";
import { ask, next, setUp } from "./panelSteps";
import { startTestServer } from "./testServer";
import {
  heading,
  isSetUpAsPersonal,
  setUpAsPersonal,
  webAppAddress,
} from "./webAppSteps";

// The household's address that `setUp` chooses leads to the test server.
test.use({
  launchOptions: {
    args: [
      "--ignore-certificate-errors",
      "--host-resolver-rules=MAP heem.invalid 127.0.0.1",
    ],
  },
});

test("a browser is set up as a personal and as a household device", async ({
  browser,
}) => {
  const server = await startTestServer();
  const address = webAppAddress(server);
  const openWebApp = async (context: BrowserContext) => {
    const page = await context.newPage();
    await page.goto(address);
    return page;
  };
  try {
    const personal = await browser.newContext();
    const panel = await personal.newPage();
    let webApp = await personal.newPage();

    await test.step("before the first set-up there is only a message", async () => {
      await webApp.goto(`${server.origin}/app/`);
      await expect(heading(webApp, "Finish setting up Heem")).toBeVisible();
      await expect(
        webApp.getByRole("button", { name: "Open admin panel" }),
      ).toBeVisible();
      await expect(heading(webApp, "Hello")).toHaveCount(0);

      await panel.goto(server.origin);
      await setUp(panel, server);
      // A headless page is always visible, so the person's return is told.
      await webApp.evaluate(() =>
        document.dispatchEvent(new Event("visibilitychange")),
      );
      await expect(heading(webApp, "Hello")).toBeVisible();
      expect(webApp.url()).toBe(address);
    });

    await test.step("personal, with a mailed code, also after a restart", async () => {
      await setUpAsPersonal(webApp, server, "Laptop");
      await webApp.close();
      webApp = await openWebApp(personal);
      await isSetUpAsPersonal(webApp);
    });

    await test.step("household, approved while the page was closed", async () => {
      const household = await browser.newContext();
      const asking = await openWebApp(household);
      await asking.getByRole("button", { name: "Get started" }).click();
      await asking.getByText("Household", { exact: true }).click();
      await next(asking);
      await expect(heading(asking, "How do you want to join?")).toBeVisible();
      await next(asking);
      await asking.getByLabel("Device name").fill("Kitchen tablet");
      await asking.getByLabel("Room").fill("Kitchen");
      await next(asking);
      await expect(heading(asking, "Waiting for approval")).toBeVisible();
      await asking.close();

      // It waits on after a restart, as the same request.
      const waiting = await openWebApp(household);
      await expect(heading(waiting, "Waiting for approval")).toBeVisible();
      await waiting.close();
      const { body } = await ask(panel, "devices.list_waiting", {});
      const { devices } = body as WaitingDevices;
      expect(devices).toMatchObject([
        { name: "Kitchen tablet", room: "Kitchen" },
      ]);
      const device = devices[0]?.device as string;
      const approved = await ask(panel, "devices.approve", { device });
      expect(approved.type).toBe("devices.done");

      for (const when of ["approved", "opened once more"]) {
        const page = await openWebApp(household);
        await expect(
          page.getByText("Set up as a household device."),
          when,
        ).toBeVisible();
        await expect(page.getByText("Connected.")).toBeVisible();
        await page.close();
      }
    });
  } finally {
    await server.stop();
  }
});
