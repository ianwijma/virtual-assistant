import { mkdirSync } from "node:fs";
import { mkdir } from "node:fs/promises";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { crc32, deflateSync } from "node:zlib";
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
        core.postMessage({ init: { tabStorage, page: "admin_panel" } });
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

/**
 * Puts two household devices straight into the server's tables: pairing one
 * needs a second browser.
 */
function seedHouseholdDevices(dataDir: string) {
  const database = new DatabaseSync(join(dataDir, "heem.db"));
  try {
    const add = database.prepare(
      `INSERT INTO devices (device_id, device_kind, device_name,
         capabilities_json, credential_hash, registered_at)
       SELECT ?, 'household', ?, capabilities_json, ?, registered_at
       FROM devices LIMIT 1`,
    );
    add.run("tablet-kitchen", "Kitchen tablet", "seed-kitchen");
    add.run("tablet-hall", "Hall tablet", "seed-hall");
  } finally {
    database.close();
  }
}

/** A small PNG picture for an upload: one colour fading into another. */
function picture(name: string, from: number[], to: number[]) {
  const width = 320;
  const height = 240;
  // Each line starts with its filter byte, 0.
  const pixels = Buffer.alloc((width * 3 + 1) * height);
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      const part = (x / width + y / height) / 2;
      for (const [channel, start] of from.entries()) {
        pixels[y * (width * 3 + 1) + 1 + x * 3 + channel] = Math.round(
          start + ((to[channel] ?? 0) - start) * part,
        );
      }
    }
  }
  const chunk = (type: string, body: Buffer) => {
    const typed = Buffer.concat([Buffer.from(type), body]);
    const framed = Buffer.alloc(typed.length + 8);
    framed.writeUInt32BE(body.length, 0);
    typed.copy(framed, 4);
    framed.writeUInt32BE(crc32(typed), framed.length - 4);
    return framed;
  };
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header.set([8, 2, 0, 0, 0], 8); // 8 bits, RGB
  return {
    name,
    mimeType: "image/png",
    buffer: Buffer.concat([
      Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
      chunk("IHDR", header),
      chunk("IDAT", deflateSync(pixels)),
      chunk("IEND", Buffer.alloc(0)),
    ]),
  };
}

/** The colour of the top left corner of each tile's picture, to tell them apart. */
function cornerColours(tiles: Element[]): Promise<string[]> {
  return Promise.all(
    tiles.map(async (tile) => {
      const address = getComputedStyle(tile).backgroundImage.slice(5, -2);
      const image = new Image();
      image.src = address;
      await image.decode();
      const canvas = document.createElement("canvas");
      canvas.width = 1;
      canvas.height = 1;
      const context = canvas.getContext("2d");
      context?.drawImage(image, 0, 0, 1, 1, 0, 0, 1, 1);
      return String(context?.getImageData(0, 0, 1, 1).data);
    }),
  );
}

/** Drags a picture to the place of another one with the mouse. Counted from 1. */
async function dragPicture(page: Page, from: number, to: number) {
  const middle = async (at: number) => {
    const tile = page.getByRole("group", { name: `Picture ${at}` });
    await tile.scrollIntoViewIfNeeded();
    const box = await tile.boundingBox();
    if (!box) throw new Error(`picture ${at} is not on the page`);
    return [box.x + box.width / 2, box.y + box.height / 2] as const;
  };
  const end = await middle(to);
  await page.mouse.move(...(await middle(from)));
  await page.mouse.down();
  await page.mouse.move(...end, { steps: 12 });
  await page.mouse.up();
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

/** A screenshot in a window as tall as a long page, then back. */
async function tallShot(page: Page, name: string, width = 1280, height = 1250) {
  if (!SHOTS) return;
  await page.setViewportSize({ width, height });
  await shot(page, name);
  await page.setViewportSize({ width, height: 800 });
}

/** Pictures of the Email page: only when they are asked for. Ends on the open page of bills@. */
async function emailShots(
  page: Page,
  fillMailbox: (address: string) => Promise<void>,
  save: () => Promise<void>,
) {
  const open = (address: string) =>
    page.getByRole("button", { name: new RegExp(address) }).click();
  await tallShot(page, "email-household-mailbox");
  await fillMailbox("family@home.example");
  await save();
  await fillMailbox("alex@home.example");
  await page.getByRole("combobox", { name: "Belongs to" }).click();
  await page.getByRole("option").nth(1).click();
  await save();
  await page.reload();
  await expect(page.getByText("Differs per mailbox")).toBeVisible();
  await shot(page, "email-overview");

  await open("alex@home.example");
  await page.getByRole("radio", { name: "With summary" }).click();
  await expect(page.getByText(/No model for background work/)).toBeVisible();
  await tallShot(page, "email-mailbox");
  await page.getByRole("button", { name: "Discard" }).click();
  await page.getByLabel("Email address").fill("alex@new.example");
  await expect(page.getByText("Type the app password again.")).toBeVisible();
  await tallShot(page, "email-changed-address", 1280, 1300);
  await page.getByRole("button", { name: "Discard" }).click();

  // On a phone the list and a mailbox are two levels.
  await page.setViewportSize({ width: 375, height: 800 });
  await page.getByRole("button", { name: "Back", exact: true }).click();
  await expect(page.getByText("Differs per mailbox")).toBeVisible();
  await tallShot(page, "email-list-375", 375, 1000);
  await open("alex@home.example");
  await page.getByRole("radio", { name: "With summary" }).click();
  await tallShot(page, "email-mailbox-375", 375, 1600);
  await page.getByRole("button", { name: "Discard" }).click();
  await page.setViewportSize({ width: 1280, height: 800 });
  await open("bills@home.example");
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
    const sheet = page.getByRole("dialog");
    const done = async () => {
      await sheet.getByRole("button", { name: "Done" }).click();
      await expect(sheet).toBeHidden();
    };
    // Every night, and all of Sunday.
    await page.getByRole("button", { name: "Add quiet hours" }).click();
    await done();
    await page.getByRole("button", { name: "Add quiet hours" }).click();
    for (const day of [
      "Monday",
      "Tuesday",
      "Wednesday",
      "Thursday",
      "Friday",
      "Saturday",
    ]) {
      await sheet.getByRole("button", { name: day }).click();
    }
    await sheet.getByRole("switch", { name: "All day" }).click();
    await done();
    // The admin has no phone, so the rule asks where it goes.
    const addRule = async () => {
      await page.getByRole("button", { name: "Add a rule" }).click();
      await sheet.locator("button[aria-pressed=false]").first().click();
      await sheet.getByRole("radio", { name: "At set times" }).click();
      await done();
    };
    await addRule();
    await page.getByRole("button", { name: "Save" }).click();
    await expect(page.getByRole("button", { name: "Save" })).toBeHidden();
    await page.reload();
    await expect(
      page.getByRole("button", { name: /^Every day.*22:00 to 07:00/ }),
    ).toBeVisible();
    await expect(
      page.getByRole("button", { name: /^Sunday.*All day/ }),
    ).toBeVisible();
    await expect(
      page.getByRole("button", {
        name: /^Everything → .*Monday to Friday, 09:00 to 17:00/,
      }),
    ).toBeVisible();
    await shot(page, "routing");
    await phoneShot(page, "routing", "Quiet hours", async () => {
      await addRule();
      await expect(page.getByRole("button", { name: "Save" })).toBeVisible();
    });

    // Feedback: a report is filed in the server's database (no model here),
    // then its words are changed, and one fact and one log line are removed.
    seedReport(server.dataDir);
    await openPage(page, "Feedback");
    await expect(page.getByText("The lamp stays on").first()).toBeVisible();
    const words = page.getByLabel("Words", { exact: true });
    await expect(words).toHaveValue("I said off twice.");
    await expect(page.getByText("Wake word")).toBeVisible();
    await expect(page.getByText("lamp: off failed")).toBeVisible();
    await shot(page, "feedback");
    await phoneShot(page, "feedback", "The lamp stays on");
    await words.fill("I said off three times.");
    await page
      .getByRole("button", { name: "Remove the fact Wake word" })
      .click();
    await page
      .getByRole("button", { name: "Remove the log line lamp: off failed" })
      .click();
    await page.getByRole("button", { name: "Save" }).click();
    await expect(page.getByRole("button", { name: "Save" })).toBeHidden();
    await page.reload();
    await expect(words).toHaveValue("I said off three times.");
    await expect(page.getByText("lamp: retry")).toBeVisible();
    await expect(page.getByText("Wake word")).toHaveCount(0);
    await expect(page.getByText("lamp: off failed")).toHaveCount(0);
    await shot(page, "feedback-trimmed");

    // Wallpapers: a gallery is made with pictures and devices, one picture is
    // removed with the save bar, and the gallery is removed at once.
    seedHouseholdDevices(server.dataDir);
    await openPage(page, "Wallpapers");
    await expect(page.getByText("No galleries yet.")).toBeVisible();
    await shot(page, "wallpapers-empty");
    await phoneShot(page, "wallpapers-empty", "No galleries yet.");

    await page.getByRole("button", { name: "Make a gallery" }).click();
    await page.getByLabel("Name", { exact: true }).fill("Family trips");
    const files = page.locator('input[type="file"]');
    await files.setInputFiles({
      name: "notes.gif",
      mimeType: "image/gif",
      buffer: Buffer.from("GIF89a"),
    });
    await expect(
      page.getByText(
        "notes.gif was not added: only JPEG, PNG and WebP photos can be added.",
      ),
    ).toBeVisible();
    await files.setInputFiles([
      picture("dusk.png", [246, 163, 92], [91, 58, 140]),
      picture("lake.png", [111, 183, 214], [30, 77, 92]),
      picture("forest.png", [139, 196, 138], [31, 74, 46]),
      picture("sand.png", [242, 193, 78], [196, 69, 45]),
    ]);
    const interval = page.getByRole("combobox", { name: "Change the picture" });
    await expect(interval).toContainText("Every 5 minutes");
    await interval.click();
    await page.getByRole("option", { name: "Every 15 minutes" }).click();
    await page.getByRole("combobox", { name: "Add a device" }).click();
    await page.getByRole("option", { name: "Kitchen tablet" }).click();
    const members = page.getByRole("switch", {
      name: "Members may add pictures",
    });
    await members.click();
    await expect(page.getByRole("button", { name: "Save" })).toBeVisible();
    await shot(page, "wallpapers-savebar");
    await page.getByRole("button", { name: "Save" }).click();
    await expect(page.getByRole("button", { name: "Save" })).toBeHidden();

    const pictures = page.getByRole("group", { name: /^Picture \d$/ });
    const onKitchen = page.getByRole("button", {
      name: "Remove Kitchen tablet from this gallery",
    });
    const reloaded = async (amount: number) => {
      await page.reload();
      await expect(
        page.getByRole("heading", { name: "Family trips" }),
      ).toBeVisible();
      await expect(pictures).toHaveCount(amount);
      // The pictures come from the server, as files of this browser.
      for (let at = 0; at < amount; at += 1) {
        await expect(pictures.nth(at)).toHaveCSS("background-image", /blob:/);
      }
      await expect(interval).toContainText("Every 15 minutes");
      await expect(onKitchen).toBeVisible();
      await expect(members).toBeChecked();
    };
    await reloaded(4);
    await shot(page, "wallpapers-gallery");
    await phoneShot(page, "wallpapers-gallery", "Family trips", async () => {
      await page.getByRole("switch", { name: "All household devices" }).click();
      await expect(page.getByRole("button", { name: "Save" })).toBeVisible();
    });

    await page.getByRole("button", { name: "Remove Picture 1" }).click();
    await expect(page.getByText("Picture removed.")).toBeVisible();
    await expect(pictures).toHaveCount(3);
    await page.getByRole("button", { name: "Save" }).click();
    await expect(page.getByRole("button", { name: "Save" })).toBeHidden();
    await reloaded(3);

    // An upload that fails stays as a tile, and Try again saves it.
    await page.route(
      /\/wallpapers\/galleries\/[^/]+\/pictures$/,
      (route) => route.abort(),
      { times: 1 },
    );
    await files.setInputFiles([
      picture("rose.png", [240, 150, 170], [120, 40, 90]),
      picture("moss.png", [150, 180, 110], [50, 70, 40]),
    ]);
    await expect(pictures).toHaveCount(5);
    await page.getByRole("button", { name: "Save" }).click();
    await expect(page.getByText("Could not add it")).toBeVisible();
    await expect(pictures).toHaveCount(4);
    await shot(page, "adding-failed");
    await page.getByText("Try again", { exact: true }).click();
    await expect(page.getByRole("button", { name: "Save" })).toBeHidden();
    await expect(page.getByText("Could not add it")).toHaveCount(0);
    await reloaded(5);

    // The last picture is dragged to the second place, and stays there.
    const colours = () => pictures.evaluateAll(cornerColours);
    const inOrder = await colours();
    await dragPicture(page, 5, 2);
    await expect(page.getByText("1 change", { exact: true })).toBeVisible();
    await page.getByRole("button", { name: "Save" }).click();
    await expect(page.getByRole("button", { name: "Save" })).toBeHidden();
    await reloaded(5);
    const [one, two, three, four, five] = inOrder;
    expect(new Set(inOrder).size).toBe(5);
    expect(await colours()).toEqual([one, five, two, three, four]);

    // The tablet moves to a second gallery, which takes all household devices
    // too. Then that gallery goes, and the first one stays.
    const save = async () => {
      await page.getByRole("button", { name: "Save" }).click();
      await expect(page.getByRole("button", { name: "Save" })).toBeHidden();
    };
    const everywhere = page.getByRole("switch", {
      name: "All household devices",
    });
    const openGallery = (name: string) =>
      page.getByRole("button", { name: new RegExp(`^${name}`) }).click();
    await page.getByRole("button", { name: "Make a gallery" }).click();
    await page.getByLabel("Name", { exact: true }).fill("Calm evenings");
    await page.getByRole("combobox", { name: "Add a device" }).click();
    await page.getByRole("option", { name: "Kitchen tablet" }).click();
    await everywhere.click();
    await save();
    await page.reload();
    await openGallery("Calm evenings");
    await expect(onKitchen).toBeVisible();
    await expect(everywhere).toBeChecked();
    await openGallery("Family trips");
    await expect(onKitchen).toHaveCount(0);
    await openGallery("Calm evenings");
    await page.getByRole("button", { name: /^Remove gallery/ }).click();
    await page.getByLabel(/to confirm/).fill("Remove");
    await page.getByRole("button", { name: /^Remove gallery/ }).click();
    await expect(page.getByRole("button", { name: /^Calm/ })).toHaveCount(0);

    const removeGallery = page.getByRole("button", { name: /^Remove gallery/ });
    await removeGallery.click();
    await page.getByLabel(/to confirm/).fill("Remove");
    await expect(removeGallery).toBeEnabled();
    await shot(page, "wallpapers-confirm");
    if (SHOTS) {
      await page.setViewportSize({ width: 375, height: 800 });
      await removeGallery.scrollIntoViewIfNeeded();
      await shot(page, "wallpapers-confirm-375");
      await page.setViewportSize({ width: 1280, height: 800 });
    }
    await removeGallery.click();
    await expect(page.getByText("No galleries yet.")).toBeVisible();
    await expect(page.getByRole("button", { name: "Save" })).toBeHidden();
    await page.reload();
    await expect(page.getByText("No galleries yet.")).toBeVisible();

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
    await expect(page.getByText("No reminders").first()).toBeVisible();
    await shot(page, "timers");

    // Lists: the Shopping list with how many entries it has, and none of them.
    await openPage(page, "Lists");
    await expect(page.getByText("Shopping").first()).toBeVisible();
    await expect(page.getByText("2 entries")).toBeVisible();
    await expect(page.getByText("eggs")).toHaveCount(0);
    await shot(page, "lists");

    // Clipboard: the limit is read, shortened with a warning, saved with the
    // save bar, and still there after a reload.
    await openPage(page, "Clipboard");
    const history = page.getByRole("combobox", { name: "Keep history" });
    await expect(history).toContainText("Forever");
    await expect(page.getByText("Items", { exact: true })).toBeVisible();
    await shot(page, "clipboard");
    const warning = page.getByText(/removes everything older than one month/);
    const chooseMonth = async () => {
      await history.click();
      await page.getByRole("option", { name: "One month" }).click();
      await expect(warning).toBeVisible();
    };
    await phoneShot(page, "clipboard", "Keep history", chooseMonth);
    await chooseMonth();
    await shot(page, "clipboard-warning");
    await page.getByRole("button", { name: "Save" }).click();
    await expect(page.getByRole("button", { name: "Save" })).toBeHidden();
    await expect(warning).toHaveCount(0);
    await page.reload();
    await expect(history).toContainText("One month");
    await expect(warning).toHaveCount(0);

    // Email: a household mailbox is added, its kept time is changed with the
    // save bar, and it is removed at once. Its mail server does not exist: the
    // server cannot watch it, and the page does not need that.
    await openPage(page, "Email");
    await expect(
      page.getByText("No mailbox yet. Heem reads no email."),
    ).toBeVisible();
    await shot(page, "email-empty");

    // The model for background work: the Email page says how it stands, and it
    // is set on AI providers. The test server reaches no network, so the model
    // is named by hand.
    const notSet = page.getByText("Not set. No email text goes to an AI.");
    const sentTo = page.getByText(
      "The text of new emails is sent to OpenRouter.",
    );
    const modelField = page.getByRole("button", { name: "Model", exact: true });
    const saveModel = async () => {
      await page.getByRole("button", { name: "Save" }).click();
      await expect(page.getByRole("button", { name: "Save" })).toBeHidden();
    };
    await expect(notSet).toBeVisible();
    await page.getByRole("button", { name: "Set a model" }).click();
    await expect(notSet).toBeVisible();
    await modelField.click();
    const popup = page.getByRole("dialog", { name: "Choose a model" });
    await popup.getByRole("button", { name: /OpenRouter/ }).click();
    await popup.getByRole("button", { name: /^Use a model by name/ }).click();
    await popup
      .getByRole("textbox", { name: "Use a model by name" })
      .fill("google/gemini-2.5-flash");
    await popup.getByRole("button", { name: "Use", exact: true }).click();
    await expect(sentTo).toBeVisible();
    await saveModel();
    await page.reload();
    await openPage(page, "AI providers");
    await expect(modelField).toContainText("google/gemini-2.5-flash");
    await expect(sentTo).toBeVisible();
    await openPage(page, "Email");
    await expect(
      page.getByText("OpenRouter · google/gemini-2.5-flash"),
    ).toBeVisible();
    await expect(sentTo).toBeVisible();
    await page.getByRole("button", { name: "Change" }).click();
    await page.getByRole("button", { name: "Use no model" }).click();
    await saveModel();
    await openPage(page, "Email");
    await expect(notSet).toBeVisible();

    const mailboxRow = (address: string) =>
      page.getByRole("button", { name: new RegExp(address) });
    const fillMailbox = async (address: string) => {
      await page.getByRole("button", { name: "Add a mailbox" }).click();
      await page.getByLabel("Email address").fill(address);
      await page.getByLabel("Login name").fill(address);
      await page.getByLabel("App password", { exact: true }).fill("abcd efgh");
      // Exact: the wait line is called "Waiting for the server".
      const servers = page.getByLabel("Server", { exact: true });
      await servers.first().fill("imap.home.example");
      await servers.last().fill("smtp.home.example");
    };
    const keptFor = page.getByRole("combobox", { name: "Keep emails for" });
    await fillMailbox("bills@home.example");
    await tallShot(page, "email-adding");
    await save();
    await expect(
      page.getByRole("heading", { name: "bills@home.example" }),
    ).toBeVisible();
    await expect(page.getByLabel("App password", { exact: true })).toHaveValue(
      "",
    );
    await expect(keptFor).toContainText("1 week");
    await keptFor.click();
    await page.getByRole("option", { name: "3 months" }).click();
    await save();
    await page.reload();
    await expect(mailboxRow("bills@home.example")).toContainText(
      "Kept 3 months",
    );
    await mailboxRow("bills@home.example").click();
    await expect(keptFor).toContainText("3 months");
    // The side bar leads back to the page before a mailbox is chosen.
    await openPage(page, "Email");
    await expect(
      page.getByRole("combobox", { name: /in all household mailboxes/ }),
    ).toContainText("3 months");
    await mailboxRow("bills@home.example").click();
    await expect(keptFor).toContainText("3 months");
    if (SHOTS) await emailShots(page, fillMailbox, save);

    const removeMailbox = page.getByRole("button", {
      name: /^Remove this mailbox/,
    });
    await removeMailbox.click();
    await page.getByLabel(/to confirm/).fill("Remove");
    await removeMailbox.click();
    await expect(mailboxRow("bills@home.example")).toHaveCount(0);
    await page.reload();
    await expect(
      page.getByRole("button", { name: "Add a mailbox" }),
    ).toBeVisible();
    await expect(mailboxRow("bills@home.example")).toHaveCount(0);
  } finally {
    await server.stop();
  }
});
