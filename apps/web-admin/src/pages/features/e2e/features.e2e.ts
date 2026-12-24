import { mkdirSync } from "node:fs";
import { mkdir } from "node:fs/promises";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import type { Envelope } from "@heem/bridge";
import { expect, type Page, test } from "@playwright/test";
import { setUp } from "../../member/e2e/panelSteps";
import { startTestServer } from "../../member/e2e/testServer";

// Where the screenshots go. Unset: nowhere.
const SHOTS = process.env.FEATURES_SHOTS;

/**
 * Sends requests as the person signed in on the page, through a second core on
 * the same sign-in, and returns every message that came back until one has
 * the type `until` (and, for events, an event of the kind `eventKind`).
 */
function exchange(
  page: Page,
  requests: { type: string; body: unknown }[],
  until: string,
  eventKind?: string,
) {
  return page.evaluate(
    ({ requests, until, eventKind }) =>
      new Promise<Envelope[]>((resolve, reject) => {
        const core = new Worker("/heem-bridge-worker.js", { type: "module" });
        const seen: Envelope[] = [];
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
            for (const [at, request] of requests.entries()) {
              core.postMessage(JSON.stringify({ ...request, id: 6000 + at }));
            }
            return;
          }
          seen.push(envelope);
          const events = (envelope.body as { events?: { kind: string }[] })
            .events;
          const found =
            envelope.type === until &&
            (eventKind === undefined ||
              events?.some((one) => one.kind === eventKind));
          if (found) {
            core.terminate();
            resolve(seen);
          }
        });
        const tabStorage = sessionStorage.getItem("heem.tab");
        core.postMessage({ init: { tabStorage } });
      }),
    { requests, until, eventKind },
  );
}

/** Puts a timer, an alarm and a list entry in the household's log. */
async function seedTimersAndLists(page: Page) {
  const devices = (
    await exchange(page, [{ type: "devices.list", body: {} }], "devices.listed")
  ).at(-1);
  const listed = (
    (devices as Envelope).body as {
      devices: { device: string; person?: string }[];
    }
  ).devices;
  const device = listed[0]?.device;
  expect(device).toBeTruthy();

  const followed = await exchange(
    page,
    [
      {
        type: "sync.follow",
        body: { from: [{ log: "household", after: 0 }] },
      },
    ],
    "sync.events",
    "list.created",
  );
  const created = followed
    .flatMap((one) => (one.body as { events?: unknown[] }).events ?? [])
    .map((one) => one as { kind: string; data: { list_id: string } })
    .find((one) => one.kind === "list.created");
  const listId = created?.data.list_id;
  expect(listId).toBeTruthy();

  const now = Date.now();
  const timer = (
    id: string,
    kind: string,
    extra: Record<string, unknown>,
    label: string,
  ) => ({
    change: `seed-${id}`,
    log: "household",
    record_key: `timer:${id}`,
    kind: "timer.set",
    data: {
      timer_id: id,
      kind,
      label,
      set_by: listed[0]?.person,
      set_on: device,
      ring_on: device,
      repeat_days: [],
      ...extra,
    },
  });
  const item = (id: string, text: string) => ({
    change: `seed-${id}`,
    log: "household",
    record_key: `list:${listId}/item:${id}`,
    kind: "list.item_added",
    data: { list_id: listId, item_id: id, item_text: text },
  });
  const pushed = (
    await exchange(
      page,
      [
        {
          type: "sync.push",
          body: {
            changes: [
              timer(
                "5b0f0f0e-0000-4000-8000-0000000000a1",
                "timer",
                { duration_ms: 600_000, started_at: now },
                "tea",
              ),
              timer(
                "5b0f0f0e-0000-4000-8000-0000000000a2",
                "alarm",
                {
                  minute_of_day: 450,
                  repeat_days: ["monday", "friday"],
                  next_due_at: now + 3_600_000,
                },
                "wake up",
              ),
              item("item-1", "eggs"),
              item("item-2", "oat milk"),
            ],
          },
        },
      ],
      "sync.push_result",
    )
  ).at(-1);
  const result = pushed?.body as {
    accepted: unknown[];
    refused: { reason?: string }[];
  };
  expect(result.refused.map((one) => one.reason)).toEqual([]);
  expect(result.accepted).toHaveLength(4);
}

/** Files a bug report straight into the server's tables: filing needs a model. */
function seedReport(dataDir: string) {
  const database = new DatabaseSync(join(dataDir, "heem.db"));
  try {
    database
      .prepare(
        `INSERT INTO feedback_reports (report_key, report_kind, title, words,
           filed_by_name, filed_from_device_key, filed_at, report_status)
         VALUES ('report-1', 'bug_report', 'The lamp stays on',
           'I said off twice.', 'ada', 'device-1', ?, 'waiting_for_review')`,
      )
      .run(Date.now());
    const attach = database.prepare(
      `INSERT INTO feedback_attachments (report_key, attachment_position,
         attachment_kind, fact_label, attachment_text)
       VALUES ('report-1', ?, ?, ?, ?)`,
    );
    attach.run(0, "fact", "App version", "0.0.1");
    attach.run(1, "fact", "Platform", "Linux");
    attach.run(2, "fact", "Device", "Desktop");
    attach.run(3, "fact", "Wake word", "heem");
    attach.run(4, "log_line", null, "lamp: off failed");
    attach.run(5, "log_line", null, "lamp: retry");
  } finally {
    database.close();
  }
}

/**
 * Makes a copy of the server's database as an update does: the same folder,
 * file name and kind of copy (apps/server/src/update/copies.rs).
 */
function seedCopy(dataDir: string, version: string, madeAt: Date) {
  const folder = join(dataDir, "database-copies");
  mkdirSync(folder, { recursive: true });
  const stamp = madeAt.toISOString().replace(/[-:]|\.\d{3}/g, "");
  const database = new DatabaseSync(join(dataDir, "heem.db"));
  try {
    database
      .prepare("VACUUM INTO ?")
      .run(join(folder, `heem-${version}-${stamp}.db`));
  } finally {
    database.close();
  }
}

async function shot(page: Page, name: string) {
  if (!SHOTS) return;
  await mkdir(SHOTS, { recursive: true });
  // A list of choices that is still closing would be in the picture.
  await expect(page.getByRole("listbox")).toHaveCount(0);
  await page.screenshot({
    path: join(SHOTS, `${name}.png`),
    fullPage: true,
    animations: "disabled",
  });
}

/** A screenshot at the width of a phone, then back to the desktop width. */
async function phoneShot(
  page: Page,
  name: string,
  visibleText: string,
  edit?: () => Promise<void>,
) {
  if (!SHOTS) return;
  await page.setViewportSize({ width: 375, height: 800 });
  await page.reload();
  await expect(page.getByText(visibleText).first()).toBeVisible();
  await shot(page, `${name}-375`);
  if (edit) {
    // An edit makes the save bar show: it must fit in the width.
    await edit();
    await shot(page, `${name}-375-dirty`);
  }
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.reload();
  await expect(page.getByText(visibleText).first()).toBeVisible();
}

const openPage = (page: Page, name: string) =>
  page
    .getByRole("button", { name: new RegExp(`^${name}`) })
    .first()
    .click();

test("the features pages show and save on a real server", async ({
  browser,
}) => {
  const server = await startTestServer();
  try {
    const page = await (await browser.newContext()).newPage();
    await page.goto(server.origin);
    await setUp(page, server);
    await seedTimersAndLists(page);

    // Notifications: change quiet hours and add a rule, then save.
    await openPage(page, "Notifications");
    await expect(page.getByText("Quiet hours", { exact: true })).toBeVisible();
    await page.getByRole("combobox", { name: "From" }).click();
    await page.getByRole("option", { name: "22:00" }).click();
    await page.getByRole("combobox", { name: "To" }).click();
    await page
      .getByRole("option", { name: "07:00", exact: true })
      .last()
      .click();
    await page.getByRole("button", { name: "Add a rule" }).click();
    await page.getByRole("button", { name: "Save" }).click();
    await expect(page.getByRole("button", { name: "Save" })).toBeHidden();
    await page.reload();
    await expect(page.getByRole("combobox", { name: "From" })).toContainText(
      "22:00",
    );
    await expect(page.getByRole("combobox", { name: "To" })).toContainText(
      "07:00",
    );
    await expect(
      page.getByRole("button", { name: "Remove the rule for Everything" }),
    ).toBeVisible();
    await shot(page, "routing");
    await phoneShot(page, "routing", "Quiet hours", async () => {
      await page.getByRole("button", { name: "Add a rule" }).click();
      await expect(page.getByRole("button", { name: "Save" })).toBeVisible();
    });

    // Feedback: a report is filed in the server's database (no model here),
    // then one fact and one log line are trimmed and saved.
    seedReport(server.dataDir);
    await openPage(page, "Feedback");
    await expect(page.getByText("The lamp stays on").first()).toBeVisible();
    await expect(page.getByText("I said off twice.")).toBeVisible();
    await expect(page.getByText("Wake word")).toBeVisible();
    await expect(page.getByText("lamp: off failed")).toBeVisible();
    await shot(page, "feedback");
    await phoneShot(page, "feedback", "I said off twice.");
    await page
      .getByRole("button", { name: "Remove the fact Wake word" })
      .click();
    await page
      .getByRole("button", { name: "Remove the log line lamp: off failed" })
      .click();
    await page.getByRole("button", { name: "Save" }).click();
    await expect(page.getByRole("button", { name: "Save" })).toBeHidden();
    await page.reload();
    await expect(page.getByText("I said off twice.")).toBeVisible();
    await expect(page.getByText("lamp: retry")).toBeVisible();
    await expect(page.getByText("Wake word")).toHaveCount(0);
    await expect(page.getByText("lamp: off failed")).toHaveCount(0);
    await shot(page, "feedback-trimmed");

    // Backups: two copies of one day, a changed period saved with the save
    // bar, and one copy removed.
    const yesterday = new Date(Date.now() - 24 * 60 * 60 * 1000);
    yesterday.setHours(8, 0, 0, 0);
    seedCopy(server.dataDir, "0.0.1-rc.1", yesterday);
    yesterday.setHours(14, 30);
    seedCopy(server.dataDir, "0.0.1-rc.2", yesterday);
    await openPage(page, "Backups");
    await expect(page.getByText(/08:00, version 0\.0\.1-rc\.1/)).toBeVisible();
    await expect(page.getByText(/14:30, version 0\.0\.1-rc\.2/)).toBeVisible();
    await expect(page.getByText("0 MB", { exact: true })).toHaveCount(0);
    await shot(page, "backups");
    const period = page.getByRole("combobox", {
      name: "Remove copies on their own",
    });
    await expect(period).toContainText("After 90 days");
    const choosePeriod = async (label: string) => {
      await period.click();
      await page.getByRole("option", { name: label }).click();
    };
    await choosePeriod("After 180 days");
    await expect(page.getByRole("button", { name: "Save" })).toBeVisible();
    await shot(page, "backups-changed");
    await page.getByRole("button", { name: "Save" }).click();
    await expect(page.getByRole("button", { name: "Save" })).toBeHidden();
    await page.reload();
    await expect(period).toContainText("After 180 days");
    await phoneShot(page, "backups", "Removing old copies", () =>
      choosePeriod("Off"),
    );
    // A period that is not saved yet stays while a copy is removed.
    await choosePeriod("After 365 days");
    const removeOlder = page.getByRole("button", {
      name: /^Remove the copy of .* 08:00/,
    });
    await removeOlder.click();
    await page.getByLabel(/to confirm/).fill("Remove");
    await expect(removeOlder).toBeEnabled();
    await shot(page, "backups-confirm");
    if (SHOTS) {
      await page.setViewportSize({ width: 375, height: 800 });
      await removeOlder.scrollIntoViewIfNeeded();
      await shot(page, "backups-confirm-375");
      await page.setViewportSize({ width: 1280, height: 800 });
    }
    await removeOlder.click();
    await expect(page.getByText(/08:00, version/)).toHaveCount(0);
    await expect(period).toContainText("After 365 days");
    await page.getByRole("button", { name: "Save" }).click();
    await expect(page.getByRole("button", { name: "Save" })).toBeHidden();
    await page.reload();
    await expect(period).toContainText("After 365 days");
    await expect(page.getByText(/14:30, version 0\.0\.1-rc\.2/)).toBeVisible();
    await expect(page.getByText(/08:00, version/)).toHaveCount(0);

    // Timers: the timer and the alarm come from the server.
    await openPage(page, "Timers");
    await expect(page.getByText("tea", { exact: true })).toBeVisible();
    await expect(page.getByText("wake up").first()).toBeVisible();
    await shot(page, "timers");

    // Lists: the Shopping list with its two entries.
    await openPage(page, "Lists");
    await expect(page.getByText("Shopping").first()).toBeVisible();
    await expect(page.getByText("eggs")).toBeVisible();
    await expect(page.getByText("oat milk")).toBeVisible();
    await shot(page, "lists");
  } finally {
    await server.stop();
  }
});
