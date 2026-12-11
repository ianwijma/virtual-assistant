/// <reference types="node" />

import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import type { Envelope, Messages } from "@heem/bridge";
import { expect, type Page, test } from "@playwright/test";
import { startTestServer, type TestServer } from "../../member/e2e/testServer";

const ADMIN = "ada@example.org";
const MEMBER = "grace@example.org";
const SETTING = "chat_history_advanced_mode";
const SHOTS_DIR = process.env.LOGS_SHOTS_DIR;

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

/**
 * The server writes request timelines and summoning decisions only on voice
 * requests, and the e2e has no voice. So the rows go straight into the
 * database.
 */
function seedVoiceLogs(server: TestServer, ada: string) {
  const db = new DatabaseSync(join(server.dataDir, "heem.db"));
  try {
    db.exec("PRAGMA busy_timeout = 5000");
    const timeline = db.prepare(
      "INSERT INTO request_timelines (finished_at, device_id, person_id) VALUES (?, ?, ?)",
    );
    const step = db.prepare(
      "INSERT INTO request_timeline_steps (request_timeline_id, step_position, step_kind, at_ms) VALUES (?, ?, ?, ?)",
    );
    const kinds = [
      "speech_started",
      "speech_stopped",
      "assistant_asked",
      "finished",
    ];
    const timelines: [number, string, string | null][] = [
      [Date.now() - 60_000, "e2e-kitchen", ada],
      [Date.now() - 30_000, "e2e-hall", null],
    ];
    for (const [finishedAt, device, person] of timelines) {
      const { lastInsertRowid } = timeline.run(finishedAt, device, person);
      kinds.forEach((kind, place) => {
        step.run(lastInsertRowid, place, kind, place * 400);
      });
    }
    const decision = db.prepare(
      "INSERT INTO summoning_decisions (decided_at, device_id, person_id, from_state, to_state, reason_code, reason_text) VALUES (?, ?, ?, ?, ?, ?, ?)",
    );
    decision.run(
      Date.now() - 60_000,
      "e2e-kitchen",
      ada,
      "idle",
      "listening",
      "wake_word",
      "The wake word was heard.",
    );
    decision.run(
      Date.now() - 30_000,
      "e2e-hall",
      null,
      "listening",
      "idle",
      "false_wake",
      "Nothing was said after the wake word.",
    );
    // 210 older decisions, so the Summoning log has a second page.
    for (let place = 0; place < 210; place++) {
      decision.run(
        Date.now() - 3 * 86_400_000 - place * 1000,
        "e2e-hall",
        null,
        "idle",
        "listening",
        "wake_word",
        `Older decision ${place}`,
      );
    }
  } finally {
    db.close();
  }
}

const shot = async (page: Page, name: string) => {
  if (SHOTS_DIR) {
    await page.screenshot({
      path: join(SHOTS_DIR, `${name}.png`),
      fullPage: true,
      // The side bar's highlight fades; the picture shows where it ends.
      animations: "disabled",
    });
  }
};

/** Opens a side-bar destination and checks it is the one marked current. */
async function open(page: Page, destination: string) {
  const item = page.getByRole("button", { name: destination, exact: true });
  await item.click();
  await expect(item).toHaveAttribute("aria-current", "true");
  await expect(page.locator("button[aria-current]")).toHaveCount(1);
}

async function filterByPerson(page: Page, name: string) {
  await page.getByRole("button", { name: "Person", exact: true }).click();
  await page.getByRole("option", { name, exact: true }).click();
}

/** A local day as the date input writes it, "yyyy-mm-dd". */
function dayText(daysAgo: number) {
  const day = new Date();
  day.setDate(day.getDate() - daysAgo);
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${day.getFullYear()}-${pad(day.getMonth() + 1)}-${pad(day.getDate())}`;
}

const clearFilter = (page: Page) =>
  page.getByText("Clear", { exact: true }).click();

test("the four logs show rows, a filter narrows them and a change is undone", async ({
  browser,
}) => {
  const server = await startTestServer();
  const openPage = async () => {
    const page = await (await browser.newContext()).newPage();
    await page.goto(server.origin);
    return page;
  };
  try {
    const admin = await openPage();
    await setUp(admin, server);
    const invited = await ask(admin, "people.invite", {
      email: MEMBER,
      role: "member",
    });
    expect(invited.type).toBe("people.invited");
    const { person: grace } = invited.body as Messages["people.invited"];

    // Two changes by the member: the first is not undoable, the second is.
    const member = await openPage();
    await signIn(member, server, MEMBER);
    await member.getByRole("button", { name: "Settings" }).click();
    const history = member.getByRole("switch", { name: "Advanced history" });
    const save = member.getByRole("button", { name: "Save" });
    await expect(history).not.toBeChecked();
    await history.click();
    await save.click();
    await expect(save).toBeHidden();
    await history.click();
    await save.click();
    await expect(save).toBeHidden();

    // The admin reads the member's setting: an admin access row.
    const read = () =>
      ask(admin, "settings.read", {
        owner: { type: "person", person: grace },
        setting_keys: [SETTING],
      });
    const before = await read();
    expect((before.body as Messages["settings.values"]).values).toEqual([
      { setting_key: SETTING, value: false },
    ]);

    const listed = await ask(admin, "people.list", {});
    const { people } = listed.body as Messages["people.listed"];
    const ada = people.find((one) => one.email === ADMIN)?.person;
    if (!ada) throw new Error("the admin is not in the list of people");
    seedVoiceLogs(server, ada);

    // Requests: both rows, then only the one of ada.
    await open(admin, "Requests");
    await expect(admin.getByText("e2e-kitchen").first()).toBeVisible();
    await expect(admin.getByText("e2e-hall").first()).toBeVisible();
    await shot(admin, "requests");
    await filterByPerson(admin, "ada");
    await expect(admin.getByText("e2e-hall")).toBeHidden();
    await expect(admin.getByText("e2e-kitchen").first()).toBeVisible();
    await clearFilter(admin);

    // The row of ada opens the page of that one request, with its steps.
    await admin.getByText("e2e-kitchen").first().click();
    await expect(admin.getByText("Speech started").first()).toBeVisible();
    await shot(admin, "request-detail");
    await admin.getByRole("button", { name: "Back", exact: true }).click();
    await expect(admin.getByText("e2e-hall").first()).toBeVisible();

    // A custom time range: from today keeps the rows, up to yesterday hides them.
    await admin.getByRole("button", { name: "Any time", exact: true }).click();
    await admin.getByRole("option", { name: "Custom range…" }).click();
    await shot(admin, "time-custom-range");
    await admin.getByLabel("From", { exact: true }).fill(dayText(0));
    await expect(admin.getByText("e2e-kitchen").first()).toBeVisible();
    await admin.getByLabel("To", { exact: true }).fill(dayText(1));
    await expect(admin.getByText("e2e-kitchen")).toBeHidden();
    await clearFilter(admin);
    await expect(admin.getByText("e2e-kitchen").first()).toBeVisible();

    // Summoning: the same.
    await open(admin, "Summoning");
    await expect(admin.getByText("The wake word was heard.")).toBeVisible();
    await expect(
      admin.getByText("Nothing was said after the wake word."),
    ).toBeVisible();
    await shot(admin, "summoning");
    await filterByPerson(admin, "ada");
    await expect(
      admin.getByText("Nothing was said after the wake word."),
    ).toBeHidden();
    await expect(admin.getByText("The wake word was heard.")).toBeVisible();
    await clearFilter(admin);

    // The oldest decision is past the first 200: it loads when the end of
    // the list is scrolled into view.
    const oldest = admin.getByText("Older decision 209", { exact: true });
    await expect(
      admin.getByText("Older decision 100", { exact: true }),
    ).toBeVisible();
    await expect(oldest).toBeHidden();
    await expect(async () => {
      await admin.getByTestId("logs-end").scrollIntoViewIfNeeded();
      await expect(oldest).toBeVisible({ timeout: 1000 });
    }).toPass();

    // Admin access: the read of the member's settings.
    await open(admin, "Admin access");
    const access = admin.getByText("ada read grace's things").first();
    await expect(access).toBeVisible();
    await shot(admin, "admin-access");
    await filterByPerson(admin, "grace");
    await expect(access).toBeVisible();
    await clearFilter(admin);

    // Audit: the member's two changes, then undo the second.
    await open(admin, "Audit");
    await expect(admin.getByText(`${SETTING} of grace`).first()).toBeVisible();
    await shot(admin, "audit");
    await filterByPerson(admin, "grace");
    await expect(admin.getByText(`${SETTING} of grace`).first()).toBeVisible();
    await clearFilter(admin);
    await admin.getByRole("button", { name: "Undo" }).click();
    await expect(admin.getByText("Undone")).toBeVisible();
    await shot(admin, "audit-after-undo");

    // The undo put the value back to what the first change made it.
    const after = await read();
    expect((after.body as Messages["settings.values"]).values).toEqual([
      { setting_key: SETTING, value: true },
    ]);

    // The new undo entry has an Undo of its own: it puts the value back.
    const undoOfUndo = admin.getByRole("button", { name: "Undo" });
    await expect(undoOfUndo).toHaveCount(1);
    await undoOfUndo.click();
    await expect(admin.getByText("Undone")).toHaveCount(2);
    const again = await read();
    expect((again.body as Messages["settings.values"]).values).toEqual([
      { setting_key: SETTING, value: false },
    ]);
  } finally {
    await server.stop();
  }
});
