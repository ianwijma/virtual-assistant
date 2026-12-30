/// <reference types="node" />
import type { HouseholdLists, WaitingDevices } from "@heem/bridge";
import { type BrowserContext, expect, type Page, test } from "@playwright/test";
import { ask, next, setUp } from "./panelSteps";
import { startTestServer } from "./testServer";
import {
  area,
  heading,
  isSetUpAsPersonal,
  setUpAsPersonal,
  tryAgain,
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

/** Go through the set-up as a household device, up to the waiting. */
async function askToJoin(page: Page, name: string) {
  await page.getByRole("button", { name: "Get started" }).click();
  await page.getByText("Household", { exact: true }).click();
  await next(page);
  await expect(heading(page, "How do you want to join?")).toBeVisible();
  await next(page);
  await page.getByLabel("Device name").fill(name);
  await page.getByLabel("Room").fill("Kitchen");
  await next(page);
  await expect(heading(page, "Waiting for approval")).toBeVisible();
}

async function startOver(page: Page) {
  await page.getByText("Start over", { exact: true }).click();
  await expect(heading(page, "Hello")).toBeVisible();
}

/** The devices that wait, as an admin sees them. */
async function waitingDevices(panel: Page) {
  const { body } = await ask(panel, "devices.list_waiting", {});
  return (body as WaitingDevices).devices;
}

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
      // The page stays in view, and notices by itself that it can go on.
      await expect(heading(webApp, "Hello")).toBeVisible();
      expect(webApp.url()).toBe(address);
    });

    await test.step("personal, with a mailed code, also after a restart", async () => {
      await setUpAsPersonal(webApp, server, "Laptop");
      await webApp.close();
      webApp = await openWebApp(personal);
      await isSetUpAsPersonal(webApp);
    });

    await test.step("each page has an address, for a reload and for Back", async () => {
      const newList = webApp.getByRole("button", { name: "New list" });
      await webApp.goto(`${address}timeline`);
      await isSetUpAsPersonal(webApp);
      await expect(webApp).toHaveURL(`${address}timeline`);
      await expect(heading(webApp, "Timeline")).toBeVisible();
      await area(webApp, "Lists").click();
      await expect(newList).toBeVisible();
      await expect(webApp).toHaveURL(`${address}lists`);
      await webApp.reload();
      await expect(newList).toBeVisible();
      await webApp.goBack();
      await expect(heading(webApp, "Timeline")).toBeVisible();
      await expect(newList).toHaveCount(0);
      await expect(webApp).toHaveURL(`${address}timeline`);
    });

    await test.step("Back closes a sheet, on the first page too", async () => {
      await webApp.goto(`${address}lists`);
      await webApp.getByRole("button", { name: "New list" }).click();
      const sheet = webApp.getByRole("dialog", { name: "New list" });
      await expect(sheet).toBeVisible();
      await webApp.goBack();
      await expect(sheet).toHaveCount(0);
      await expect(webApp).toHaveURL(`${address}lists`);
    });

    await test.step("a list that is made there reaches home", async () => {
      await area(webApp, "Lists").click();
      await webApp.getByRole("button", { name: "New list" }).click();
      const sheet = webApp.getByRole("dialog", { name: "New list" });
      await sheet.getByLabel("Name").fill("Weekend trip");
      await sheet.getByRole("button", { name: "Create" }).click();
      const listsAtHome = async () => {
        const { body } = await ask(panel, "lists.household_read", {});
        return (body as HouseholdLists).lists.map((one) => one.list_name);
      };
      await expect.poll(listsAtHome).toContain("Weekend trip");
    });

    await test.step("its link opens the admin panel in a tab that gets nothing of this one", async () => {
      await webApp.evaluate(() => sessionStorage.setItem("of-this-tab", "1"));
      const opened = personal.waitForEvent("page");
      await area(webApp, "Admin panel").click();
      const linked = await opened;
      // Signed in, without a code.
      await expect(
        linked.getByRole("button", { name: "Open web app" }),
      ).toBeVisible();
      expect(
        await linked.evaluate(() => ({
          copied: sessionStorage.getItem("of-this-tab"),
          hasOpener: window.opener !== null,
        })),
      ).toEqual({ copied: null, hasOpener: false });
      await linked.close();
    });

    await test.step("household, approved while the page was closed", async () => {
      const household = await browser.newContext();
      const asking = await openWebApp(household);
      await askToJoin(asking, "Kitchen tablet");
      await asking.close();

      // It waits on after a restart, as the same request.
      const waiting = await openWebApp(household);
      await expect(heading(waiting, "Waiting for approval")).toBeVisible();
      // Only a page that is connected offers this.
      await expect(
        waiting.getByText("Start over", { exact: true }),
      ).toBeVisible();
      await waiting.close();
      const devices = await waitingDevices(panel);
      expect(devices).toMatchObject([
        { name: "Kitchen tablet", room: "Kitchen" },
      ]);
      const device = devices[0]?.device as string;
      const approved = await ask(panel, "devices.approve", { device });
      expect(approved.type).toBe("devices.done");

      for (const when of ["approved", "opened once more"]) {
        const page = await openWebApp(household);
        const idle = page.getByRole("button", { name: "Show the areas" });
        await expect(idle, when).toBeVisible();
        await expect(area(page, "Overview")).toHaveCount(0);
        await idle.click();
        await area(page, "Settings").click();
        // Home is in reach, so only an admin may reset it.
        await expect(
          page.getByRole("button", { name: "For an admin" }),
        ).toBeVisible();
        await expect(page.getByText("Reset this app")).toHaveCount(0);
        await expect(page.getByText("Brightness")).toHaveCount(0);
        await expect(tryAgain(page)).toHaveCount(0);
        await expect(page).toHaveURL(address);
        await page.close();
      }
    });

    await test.step("who starts over takes the request back", async () => {
      const nobodyWaits = () =>
        expect.poll(() => waitingDevices(panel)).toEqual([]);
      const other = await browser.newContext();
      const page = await openWebApp(other);
      await askToJoin(page, "Hall tablet");
      expect(await waitingDevices(panel)).toMatchObject([
        { name: "Hall tablet" },
      ]);
      await startOver(page);
      await nobodyWaits();

      await askToJoin(page, "Attic tablet");
      await page.close();
      const [attic] = await waitingDevices(panel);
      expect(attic?.name).toBe("Attic tablet");
      const rejected = await ask(panel, "devices.revoke", {
        device: attic?.device as string,
      });
      expect(rejected.type).toBe("devices.done");

      // Rejected while the page was closed: it is told when it opens.
      const told = await openWebApp(other);
      await expect(
        heading(told, "An admin did not approve this device"),
      ).toBeVisible();
      await startOver(told);
      await nobodyWaits();
    });
  } finally {
    await server.stop();
  }
});
