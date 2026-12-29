/// <reference types="node" />
import type { WaitingDevices } from "@heem/bridge";
import { type BrowserContext, expect, type Page, test } from "@playwright/test";
import { ADMIN, ask, next, setUp } from "./panelSteps";
import { startTestServer } from "./testServer";

// The household's address that `setUp` chooses leads to the test server.
test.use({
  launchOptions: {
    args: [
      "--ignore-certificate-errors",
      "--host-resolver-rules=MAP heem.invalid 127.0.0.1",
    ],
  },
});

const heading = (page: Page, name: string) =>
  page.getByRole("heading", { name });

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
  const { port } = new URL(server.origin);
  const address = `https://heem.invalid:${port}/app/`;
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
      await webApp.getByRole("button", { name: "Get started" }).click();
      await expect(
        webApp.getByText("Do others use this browser too?"),
      ).toBeVisible();
      await next(webApp);
      await webApp.getByLabel("Email").fill(ADMIN);
      const before = server.mail.countTo(ADMIN);
      await next(webApp);
      await expect(heading(webApp, "Enter your code")).toBeVisible();
      await webApp.getByRole("textbox", { name: "Code" }).focus();
      await webApp.keyboard.type(await server.mail.codeTo(ADMIN, before));
      await next(webApp);
      await webApp.getByLabel("Device name").fill("Laptop");
      await next(webApp);

      const isSetUp = async () => {
        // With the person's name once they have one.
        await expect(
          webApp.getByText(/^Set up (for|as a personal)/),
        ).toBeVisible();
        await expect(webApp.getByText("Connected.")).toBeVisible();
        await expect(heading(webApp, "Lovelace")).toBeVisible();
      };
      await isSetUp();
      await webApp.close();
      webApp = await openWebApp(personal);
      await isSetUp();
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
        await expect(
          page.getByText("Set up as a household device."),
          when,
        ).toBeVisible();
        await expect(page.getByText("Connected.")).toBeVisible();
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
