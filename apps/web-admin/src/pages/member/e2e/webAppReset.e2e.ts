/// <reference types="node" />
import { expect, type Page, test } from "@playwright/test";
import { ADMIN, devicesNamed, setUp, signIn } from "./panelSteps";
import { startTestServer } from "./testServer";
import {
  area,
  confirmAction,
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

/** Opens the settings and confirms one of the dangerous actions. */
async function confirm(webApp: Page, action: string, word: string) {
  await area(webApp, "Settings").click();
  await webApp.getByRole("button", { name: "Dangerous actions" }).click();
  await confirmAction(webApp, action, word);
}

test("a personal browser is signed out, and reset without home", async ({
  browser,
}) => {
  const server = await startTestServer();
  try {
    const context = await browser.newContext();
    const firstPanel = await context.newPage();
    await firstPanel.goto(server.origin);
    await setUp(firstPanel, server);
    // At the web app's own address, so the browser gives both one storage.
    const panel = await context.newPage();
    await panel.goto(new URL("/", webAppAddress(server)).href);
    await signIn(panel, server, ADMIN);
    await expect(
      panel.getByRole("button", { name: "Open web app" }),
    ).toBeVisible();

    const webApp = await context.newPage();
    await webApp.goto(webAppAddress(server));

    await test.step("signed out", async () => {
      await setUpAsPersonal(webApp, server, "Laptop");
      expect(await devicesNamed(panel, "Laptop")).toHaveLength(1);
      await confirm(webApp, "Sign out", "Sign out");
      await expect(heading(webApp, "Hello")).toBeVisible();
      await expect(webApp).toHaveURL(webAppAddress(server));
      // It stays in the list, to be chosen at a later set-up.
      await expect
        .poll(() => devicesNamed(panel, "Laptop"))
        .toMatchObject([{ connected: false }]);
      await webApp.reload();
      await expect(heading(webApp, "Hello")).toBeVisible();
    });

    await test.step("signed in again as the same device", async () => {
      await setUpAsPersonal(webApp, server, "Laptop", { isKnown: true });
      await expect
        .poll(() => devicesNamed(panel, "Laptop"))
        .toMatchObject([{ connected: true }]);
      await confirm(webApp, "Sign out", "Sign out");
      await expect(heading(webApp, "Hello")).toBeVisible();
    });

    await test.step("reset while the server is stopped", async () => {
      await setUpAsPersonal(webApp, server, "Old laptop");
      await webApp.reload();
      await isSetUpAsPersonal(webApp);
      // The page keeps the script that clears it, for when home is away.
      await webApp.waitForLoadState("networkidle");
      await server.stopForNow();
      await expect(tryAgain(webApp)).toBeVisible();
      await confirm(webApp, "Reset this app", "Reset");
      // It loads anew once it is cleared. That the page then opens without home is
      // in web-app-kept-page.e2e.ts of the bridge.
      await expect(heading(webApp, "Settings")).toHaveCount(0);

      await server.startAgain();
      await webApp.goto(webAppAddress(server));
      await expect(heading(webApp, "Hello")).toBeVisible();
      // Home did not hear of it: an admin removes the device.
      await panel.reload();
      expect(await devicesNamed(panel, "Old laptop")).toHaveLength(1);
      await expect(
        panel.getByRole("button", { name: "Open web app" }),
      ).toBeVisible();
    });
  } finally {
    await server.stop();
  }
});
