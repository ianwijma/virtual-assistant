import type { Envelope, Messages } from "@heem/bridge";
import { expect, type Page, test } from "@playwright/test";
import { startTestServer, type TestServer } from "./testServer";

const ADMIN = "ada@example.org";
const MEMBER = "grace@example.org";

/** The names of the buttons the page shows, in order. */
const buttons = async (page: Page) =>
  (await page.getByRole("button").allInnerTexts()).filter((name) => name);

const next = (page: Page) =>
  page.getByRole("button", { name: "Continue" }).click();

/** Fills in the email and code form that the page shows. */
async function signIn(page: Page, server: TestServer, email: string) {
  await page.getByLabel("Email").fill(email);
  const before = server.mail.countTo(email);
  await next(page);
  await page.getByText("Enter the code sent to").waitFor();
  await page.locator("input").first().focus();
  await page.keyboard.type(await server.mail.codeTo(email, before));
  await next(page);
}

/** The first-run set-up, through the panel's own wizard. */
async function setUp(page: Page, server: TestServer) {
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
  await next(page);
  await page.getByLabel("Model").fill("test-model");
  await page.getByLabel("API key").fill("not-a-real-key");
  await next(page);
  await expect(page.getByRole("heading", { name: "Speech" })).toBeVisible();
  await next(page);
  await expect(page.getByRole("heading", { name: "People" })).toBeVisible();
}

/**
 * Asks the server as the person signed in on the page, through a second core
 * on the same sign-in: the panel has no page for these requests yet.
 */
function ask<T extends keyof Messages>(page: Page, type: T, body: Messages[T]) {
  return page.evaluate(
    (request) =>
      new Promise<Envelope>((resolve, reject) => {
        const core = new Worker("/heem-bridge-worker.js", { type: "module" });
        core.addEventListener("error", ({ message }) =>
          reject(new Error(`the second core failed: ${message}`)),
        );
        core.addEventListener("message", ({ data }) => {
          if (typeof data?.failed === "string") {
            reject(new Error(`the second core failed: ${data.error}`));
          }
          if (typeof data !== "string") return;
          const envelope: Envelope = JSON.parse(data);
          if (envelope.type === "session.welcome") {
            core.postMessage(JSON.stringify(request));
          } else if (envelope.re === request.id) {
            core.terminate();
            resolve(envelope);
          }
        });
        const tabStorage = sessionStorage.getItem("heem.tab");
        core.postMessage({ init: { tabStorage } });
      }),
    { type, id: 5000, body },
  );
}

test("a member signs in to the admin panel on a real server", async ({
  browser,
}) => {
  const server = await startTestServer();
  const open = async () => {
    const page = await (await browser.newContext()).newPage();
    await page.goto(server.origin);
    return page;
  };
  try {
    const admin = await open();
    await setUp(admin, server);
    const invited = await ask(admin, "people.invite", {
      email: MEMBER,
      role: "member",
    });
    expect(invited.type).toBe("people.invited");
    const { person } = invited.body as Messages["people.invited"];

    // The member is not refused: they land on their own profile.
    const member = await open();
    await signIn(member, server, MEMBER);
    await expect(
      member.getByRole("heading", { name: "grace", exact: true }),
    ).toBeVisible();
    await expect(member.getByText(MEMBER)).toBeVisible();
    await expect(member.getByText("Member", { exact: true })).toBeVisible();
    await expect
      .poll(() => buttons(member))
      .toEqual(["Profile", "Settings", "Sign out"]);

    // A changed setting is stored by the server.
    await member.getByRole("button", { name: "Settings" }).click();
    const history = member.getByRole("switch", { name: "Advanced history" });
    await expect(history).not.toBeChecked();
    await history.click();
    const save = member.getByRole("button", { name: "Save" });
    await save.click();
    await expect(save).toBeHidden();
    const stored = await ask(admin, "settings.read", {
      owner: { type: "person", person },
      setting_keys: ["chat_history_advanced_mode"],
    });
    expect((stored.body as Messages["settings.values"]).values).toEqual([
      { setting_key: "chat_history_advanced_mode", value: true },
    ]);

    // An admin who signs in still gets the admin's panel.
    const adminAgain = await open();
    await signIn(adminAgain, server, ADMIN);
    await expect(
      adminAgain.getByRole("heading", { name: "People" }),
    ).toBeVisible();
    await expect
      .poll(() => buttons(adminAgain))
      .toEqual(expect.arrayContaining(["People", "AI providers", "Speech"]));
  } finally {
    await server.stop();
  }
});
