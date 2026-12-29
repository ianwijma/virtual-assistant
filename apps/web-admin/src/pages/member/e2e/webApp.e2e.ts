/// <reference types="node" />
import { expect, test } from "@playwright/test";
import { setUp } from "./panelSteps";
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

test("the admin panel opens the web app at the household's address", async ({
  browser,
}) => {
  const server = await startTestServer();
  try {
    const context = await browser.newContext();
    const panel = await context.newPage();
    await panel.goto(server.origin);
    await setUp(panel, server);

    const opened = context.waitForEvent("page");
    await panel.getByRole("button", { name: "Open web app" }).click();
    const webApp = await opened;
    await expect(webApp.getByText("Connected.")).toBeVisible();
    await expect(
      webApp.getByRole("heading", { name: "Lovelace" }),
    ).toBeVisible();
    const { port } = new URL(server.origin);
    expect(webApp.url()).toBe(`https://heem.invalid:${port}/app/`);

    // The new tab got nothing of what the panel stored, and what a panel in
    // this tab would keep is left alone.
    const kept = () =>
      webApp.evaluate(() => sessionStorage.getItem("heem.tab"));
    expect(await kept()).toBeNull();
    await webApp.evaluate(() =>
      sessionStorage.setItem("heem.tab", "of the panel"),
    );
    await webApp.reload();
    await expect(webApp.getByText("Connected.")).toBeVisible();
    expect(await kept()).toBe("of the panel");
  } finally {
    await server.stop();
  }
});
