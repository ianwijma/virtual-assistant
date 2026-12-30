/// <reference types="node" />
import { expect, type Page, test } from "@playwright/test";
import { setUp } from "./panelSteps";
import { startTestServer } from "./testServer";
import {
  area,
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

/** A picture of one white dot. */
const PICTURE = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8/5+hHgAHggJ/PchI7wAAAABJRU5ErkJggg==",
  "base64",
);

const button = (page: Page, name: string) =>
  page.getByRole("button", { name, exact: true });

async function openFeedback(webApp: Page) {
  await area(webApp, "Settings").click();
  await button(webApp, "Feedback").click();
}

/** Whether an admin sees the report in the panel. */
async function isInPanel(panel: Page, words: string) {
  await panel.reload();
  await button(panel, "Feedback").click();
  await expect(panel.getByText(words).first()).toBeVisible();
}

test("a report written in the web app reaches home", async ({ browser }) => {
  const server = await startTestServer();
  // What the web app logged, printed when the test fails.
  const lines: string[] = [];
  try {
    const context = await browser.newContext();
    const panel = await context.newPage();
    await panel.goto(server.origin);
    await setUp(panel, server);
    const webApp = await context.newPage();
    webApp.on("console", (line) => lines.push(line.text()));
    await webApp.goto(webAppAddress(server));

    await test.step("a bug, on the connection of the set-up", async () => {
      await setUpAsPersonal(webApp, server, "Laptop");
      await openFeedback(webApp);
      await webApp.getByRole("button", { name: /^Report a bug/ }).click();
      await webApp.getByLabel("What went wrong?").fill("The list jumps");
      await button(webApp, "Send").click();
      await expect(webApp.getByText(/^Bug report sent\./)).toBeVisible();
      await isInPanel(panel, "The list jumps");
    });

    await test.step("a suggestion with a picture, after a reload", async () => {
      await webApp.goto(webAppAddress(server));
      await isSetUpAsPersonal(webApp);
      await openFeedback(webApp);
      await webApp.getByRole("button", { name: /^Suggest a feature/ }).click();
      await webApp.getByRole("textbox").last().fill("A darker clock");
      await webApp.locator('input[type="file"]').setInputFiles({
        name: "clock.png",
        mimeType: "image/png",
        buffer: PICTURE,
      });
      // One that cannot be read is left out, and Send works without it.
      await expect(webApp.getByAltText("Attachment 1")).toBeVisible();
      await button(webApp, "Send").click();
      await expect(webApp.getByText(/^Suggestion sent\./)).toBeVisible();
      await isInPanel(panel, "A darker clock");
      await panel.getByText("A darker clock").first().click();
      await expect(panel.getByAltText("Picture 1")).toBeVisible();
    });

    await test.step("one written while home is away, once home is back", async () => {
      await webApp.goto(webAppAddress(server));
      await isSetUpAsPersonal(webApp);
      await server.stopForNow();
      await expect(tryAgain(webApp)).toBeVisible();
      await openFeedback(webApp);
      await webApp.getByRole("button", { name: /^Report a bug/ }).click();
      await webApp.getByLabel("What went wrong?").fill("The timer is late");
      await button(webApp, "Send").click();
      const waiting = webApp.getByText("Waiting to send");
      await expect(waiting).toBeVisible();
      await server.startAgain();
      // The core waits up to 30 seconds between two tries.
      await expect(waiting).toHaveCount(0, { timeout: 60_000 });
      await isInPanel(panel, "The timer is late");
    });
  } catch (error) {
    console.log(`The web app said:\n${lines.join("\n")}`);
    throw error;
  } finally {
    await server.stop();
  }
});
