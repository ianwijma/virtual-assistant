import type {
  DevicesListed,
  Envelope,
  Messages,
  WaitingDevices,
} from "@heem/bridge";
import { expect, type Page } from "@playwright/test";
import type { TestServer } from "./testServer";

/** The steps of the panel that the end-to-end specs share. */

export const ADMIN = "ada@example.org";

export const next = (page: Page) =>
  page.getByRole("button", { name: "Continue" }).click();

/**
 * Fills in the email and code form that the page shows. The code is the one
 * mailed to the address, unless `makeCode` is given: it is called once the
 * code form shows, because asking for the mail replaces any earlier code.
 */
export async function signIn(
  page: Page,
  server: TestServer,
  email: string,
  makeCode?: () => Promise<string>,
) {
  await page.getByLabel("Email").fill(email);
  const before = server.mail.countTo(email);
  await next(page);
  await page.getByText("Enter the code sent to").waitFor();
  await page.locator("input").first().focus();
  await page.keyboard.type(
    makeCode ? await makeCode() : await server.mail.codeTo(email, before),
  );
  await next(page);
}

/** The first-run set-up, through the panel's own wizard. */
export async function setUp(page: Page, server: TestServer) {
  // The butterfly is drawn: without it a placeholder stands in, silently.
  await expect(page.locator("canvas[data-figure-drawn]")).toBeVisible();
  await page.getByRole("button", { name: "Get started" }).click();
  await page.getByLabel("Host").fill("127.0.0.1");
  await page.getByLabel("Port").fill(String(server.mail.port));
  await page.getByRole("combobox", { name: "Security" }).click();
  await page.getByRole("option", { name: "No encryption" }).click();
  await page.getByLabel("From address").fill("heem@example.org");
  await next(page);
  await signIn(page, server, ADMIN);
  await expect(
    page.getByRole("heading", { name: "Your household" }),
  ).toBeVisible();
  await page.getByLabel("Name").fill("Lovelace");
  // A name that leads nowhere, confirmed: no flow depends on what is suggested.
  await page.getByLabel("Address").fill("heem.invalid");
  await next(page);
  await page.getByRole("button", { name: "Continue anyway" }).click();
  await page.getByLabel("API key").fill("not-a-real-key");
  await next(page);
  await expect(page.getByText("Choose a model first.")).toBeVisible();
  // The test server reaches no network, so the model is named by hand.
  await page.getByRole("button", { name: "Model", exact: true }).click();
  const popup = page.getByRole("dialog", { name: "Choose a model" });
  await popup.getByRole("button", { name: /OpenRouter/ }).click();
  await popup.getByRole("button", { name: /^Use a model by name/ }).click();
  await popup
    .getByRole("textbox", { name: "Use a model by name" })
    .fill("test-model");
  await popup.getByRole("button", { name: "Use", exact: true }).click();
  await next(page);
  await expect(page.getByRole("heading", { name: "Speech" })).toBeVisible();
  // The test server reaches no network, so the model download fails: the step
  // stops with Retry and "Skip for now", and the set-up goes on without models.
  await next(page);
  await page.getByRole("button", { name: "Skip for now" }).click();
  await expect(page.getByRole("heading", { name: "People" })).toBeVisible();
}

/** Opens a page of the panel from its side bar. */
export const openPage = (page: Page, name: string) =>
  page
    .getByRole("button", { name: new RegExp(`^${name}`) })
    .first()
    .click();

/** The devices that wait, as an admin sees them. */
export async function waitingDevices(panel: Page) {
  const { body } = await ask(panel, "devices.list_waiting", {});
  return (body as WaitingDevices).devices;
}

/** The devices of this name that home knows. It asks as the panel. */
export async function devicesNamed(panel: Page, name: string) {
  const answer = await ask(panel, "devices.list", {});
  expect(answer.type).toBe("devices.listed");
  const { devices } = answer.body as DevicesListed;
  return devices.filter((one) => one.name === name && !one.revoked);
}

/**
 * Asks the server as the person signed in on the page, through a second core
 * on the same sign-in: the panel has no page for these requests yet. What is in
 * `before` goes first, on the same connection: messages that get no answer.
 */
export async function ask<T extends keyof Messages>(
  page: Page,
  type: T,
  body: Messages[T],
  before: { type: keyof Messages; body: Messages[keyof Messages] }[] = [],
) {
  // A worker started while the page is still loading or navigating can lose
  // its script request: wait until the page is loaded first.
  await page.waitForLoadState("load");
  return page.evaluate(
    ({ request, before }) =>
      new Promise<Envelope>((resolve, reject) => {
        const core = new Worker("/heem-bridge-worker.js", { type: "module" });
        // A plain Event (the worker script did not load) has no message.
        core.addEventListener("error", (event) => {
          core.terminate();
          reject(
            new Error(
              `the second core failed: ${"message" in event ? event.message : "the worker script did not load"}`,
            ),
          );
        });
        core.addEventListener("message", ({ data }) => {
          if (typeof data?.failed === "string") {
            reject(new Error(`the second core failed: ${data.error}`));
          }
          if (typeof data !== "string") return;
          const envelope: Envelope = JSON.parse(data);
          if (envelope.type === "session.welcome") {
            for (const [at, message] of before.entries()) {
              core.postMessage(JSON.stringify({ ...message, id: 4000 + at }));
            }
            core.postMessage(JSON.stringify(request));
          } else if (envelope.re === request.id) {
            core.terminate();
            resolve(envelope);
          }
        });
        const tabStorage = sessionStorage.getItem("heem.tab");
        core.postMessage({ init: { tabStorage } });
      }),
    { request: { type, id: 5000, body }, before },
  );
}
