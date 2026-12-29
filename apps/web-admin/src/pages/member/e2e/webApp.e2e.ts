/// <reference types="node" />
import { expect, type Page, test } from "@playwright/test";
import { ADMIN, setUp, signIn } from "./panelSteps";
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

    // From a panel at the same address, where the browser would let the new
    // tab copy what the panel stored: it gets nothing.
    const samePanel = await context.newPage();
    await samePanel.goto(`https://heem.invalid:${port}`);
    await signIn(samePanel, server, ADMIN);
    const openAgain = samePanel.getByRole("button", { name: "Open web app" });
    await expect(openAgain).toBeVisible();
    const kept = (page: Page) =>
      page.evaluate(() => sessionStorage.getItem("heem.tab"));
    expect(await kept(samePanel)).toContain("sign_in");
    const openedAgain = context.waitForEvent("page");
    await openAgain.click();
    const second = await openedAgain;

    // One tab at a time: the second one asks, and "Use here" moves the web app.
    const inAnotherTab = (page: Page) =>
      page.getByRole("heading", { name: "Heem is open in another tab" });
    const useHere = async (tab: Page, other: Page) => {
      await tab.getByRole("button", { name: "Use here" }).click();
      await expect(tab.getByText("Connected.")).toBeVisible();
      await expect(inAnotherTab(other)).toBeVisible();
    };
    await expect(inAnotherTab(second)).toBeVisible();
    await expect(webApp.getByText("Connected.")).toBeVisible();
    await useHere(second, webApp);
    expect(await kept(second)).toBeNull();
    await useHere(webApp, second);
    await useHere(second, webApp);

    // The web app keeps its copy in a database of its own, not in the tab. The
    // token of the core that holds it is new each time it is opened.
    const holderTokens = (page: Page) =>
      page.evaluate(
        () =>
          new Promise<IDBValidKey[]>((resolve, reject) => {
            const opening = indexedDB.open("heem.web-app");
            opening.onerror = () => reject(opening.error);
            opening.onsuccess = () => {
              const database = opening.result;
              const keys = database
                .transaction("database_holder")
                .objectStore("database_holder")
                .getAllKeys();
              keys.onerror = () => reject(keys.error);
              keys.onsuccess = () => {
                database.close();
                resolve(keys.result);
              };
            };
          }),
      );
    const before = await holderTokens(second);
    expect(before).toHaveLength(1);
    await second.reload();
    await expect(second.getByText("Connected.")).toBeVisible();
    const after = await holderTokens(second);
    expect(after).toHaveLength(1);
    expect(after).not.toEqual(before);
    expect(
      await second.evaluate(async () => ({
        tabKeys: Object.keys(sessionStorage),
        databases: (await indexedDB.databases()).map(({ name }) => name),
      })),
    ).toEqual({ tabKeys: [], databases: ["heem.web-app"] });
  } finally {
    await server.stop();
  }
});
