/// <reference types="node" />
import type { DevicesListed } from "@heem/bridge";
import { expect, type Page, test } from "@playwright/test";
import { ADMIN, ask, setUp, signIn } from "./panelSteps";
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

/** Opens the settings and confirms one of the dangerous actions. */
async function confirm(webApp: Page, action: string, word: string) {
  await area(webApp, "Settings").click();
  await webApp.getByRole("button", { name: "Dangerous actions" }).click();
  await webApp.getByRole("button", { name: action }).click();
  await webApp.getByPlaceholder("Type it here").fill(word);
  await webApp.getByRole("button", { name: action }).click();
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
    /** The devices of this name that home knows. It asks as the panel. */
    const devicesNamed = async (name: string) => {
      const answer = await ask(panel, "devices.list", {});
      expect(answer.type).toBe("devices.listed");
      const { devices } = answer.body as DevicesListed;
      return devices.filter((one) => one.name === name && !one.revoked);
    };

    const webApp = await context.newPage();
    await webApp.goto(webAppAddress(server));

    await test.step("signed out", async () => {
      await setUpAsPersonal(webApp, server, "Laptop");
      expect(await devicesNamed("Laptop")).toHaveLength(1);
      await confirm(webApp, "Sign out", "Sign out");
      await expect(heading(webApp, "Hello")).toBeVisible();
      await expect(webApp).toHaveURL(webAppAddress(server));
      expect(await devicesNamed("Laptop")).toEqual([]);
      await webApp.reload();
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
      // It loads anew once it is cleared, which without home shows nothing.
      await expect(heading(webApp, "Settings")).toHaveCount(0);

      await server.startAgain();
      await webApp.goto(webAppAddress(server));
      await expect(heading(webApp, "Hello")).toBeVisible();
      // Home did not hear of it: an admin removes the device.
      await panel.reload();
      expect(await devicesNamed("Old laptop")).toHaveLength(1);
      await expect(
        panel.getByRole("button", { name: "Open web app" }),
      ).toBeVisible();
    });
  } finally {
    await server.stop();
  }
});
