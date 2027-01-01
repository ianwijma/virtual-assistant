/// <reference types="node" />
import { join } from "node:path";
import type { Envelope, Messages } from "@heem/bridge";
import { expect, type Page, test } from "@playwright/test";
import { ADMIN, ask, setUp, signIn } from "../../member/e2e/panelSteps";
import { startTestServer } from "../../member/e2e/testServer";

const INVITED = "grace@example.org";

// A one-pixel PNG.
const PHOTO = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==",
  "base64",
);

/** With HEEM_E2E_SHOTS set, saves a screenshot of the page there. */
async function shot(page: Page, name: string, fullPage = false) {
  const folder = process.env.HEEM_E2E_SHOTS;
  if (!folder) return;
  // Let a sheet finish opening before the picture is taken.
  await page.waitForTimeout(700);
  await page.screenshot({ path: join(folder, `${name}.png`), fullPage });
}

type Seen = { seen: Envelope[]; worker: Worker };

/**
 * Opens one more core in the page that is not signed in, as a device of its
 * own. It stays open until the page closes: a household device must stay
 * connected while it waits.
 */
function openDeviceCore(page: Page, name: string) {
  return page.evaluate((key) => {
    const held = window as unknown as { cores?: Record<string, Seen> };
    const cores = held.cores ?? {};
    held.cores = cores;
    const worker = new Worker("/heem-bridge-worker.js", { type: "module" });
    const seen: Envelope[] = [];
    worker.addEventListener("message", ({ data }) => {
      if (typeof data === "string") seen.push(JSON.parse(data));
    });
    cores[key] = { seen, worker };
    worker.postMessage({ init: { tabStorage: null } });
  }, name);
}

/** What the device core has heard so far. */
const heard = (page: Page, name: string) =>
  page.evaluate(
    (key) =>
      (window as unknown as { cores: Record<string, Seen> }).cores[key].seen,
    name,
  );

/** Waits for a message of this type to reach the device core. */
async function waitFor(page: Page, name: string, type: string) {
  await expect
    .poll(async () =>
      (await heard(page, name)).some((one) => one.type === type),
    )
    .toBe(true);
}

let lastId = 100;

/** Sends a message from the device core. Gives the id it was sent with. */
async function deviceSend<T extends keyof Messages>(
  page: Page,
  name: string,
  type: T,
  body: Messages[T],
) {
  lastId += 1;
  const id = lastId;
  await page.evaluate(
    ({ key, request }) =>
      (window as unknown as { cores: Record<string, Seen> }).cores[
        key
      ].worker.postMessage(JSON.stringify(request)),
    { key: name, request: { type, id, body } },
  );
  return id;
}

/** Sends a request from the device core and waits for its answer. */
async function deviceAsk<T extends keyof Messages>(
  page: Page,
  name: string,
  type: T,
  body: Messages[T],
) {
  const id = await deviceSend(page, name, type, body);
  let answer: Envelope | undefined;
  await expect
    .poll(async () => {
      answer = (await heard(page, name)).find((one) => one.re === id);
      return answer !== undefined;
    })
    .toBe(true);
  return answer as Envelope;
}

test("people and devices on a real server", async ({ browser }) => {
  const server = await startTestServer();
  const open = async () => {
    const page = await (await browser.newContext()).newPage();
    await page.goto(server.origin);
    return page;
  };
  try {
    const admin = await open();
    await setUp(admin, server);
    const destination = (name: string) =>
      admin.getByRole("button", { name, exact: true }).first();

    // Invite a person in the panel.
    await expect(admin.getByText("ada", { exact: true }).first()).toBeVisible();
    await admin.getByRole("button", { name: "Invite a person" }).click();
    await admin.getByLabel("Email address").fill(INVITED);
    await shot(admin, "invite-sheet");
    await admin.getByRole("button", { name: "Send invite" }).click();
    await admin.getByText("grace", { exact: true }).click();
    await expect(admin.getByText(INVITED)).toBeVisible();

    // A photo.
    await admin.getByTestId("photo-input").setInputFiles({
      name: "photo.png",
      mimeType: "image/png",
      buffer: PHOTO,
    });
    await expect(admin.getByText("Set", { exact: true })).toBeVisible();
    await shot(admin, "people-list-and-page");

    // Remove and restore.
    await admin.getByRole("button", { name: "Remove this person" }).click();
    await expect(admin.getByText("Remove grace?")).toBeVisible();
    await shot(admin, "remove-person-sheet");
    await admin.getByRole("button", { name: "Remove", exact: true }).click();
    const restore = admin.getByRole("button", {
      name: "Restore",
      exact: true,
    });
    await expect(restore).toBeVisible();
    await shot(admin, "person-removed");
    await shot(admin, "people-list-removed-group");
    const emails = async () => {
      const live = await ask(admin, "people.list", {});
      const gone = await ask(admin, "people.list_removed", {});
      return {
        live: (live.body as Messages["people.listed"]).people.map(
          (one) => one.email,
        ),
        gone: (gone.body as Messages["people.removed_list"]).people.map(
          (one) => one.email,
        ),
      };
    };
    const afterRemove = await emails();
    expect(afterRemove.gone).toContain(INVITED);
    expect(afterRemove.live).not.toContain(INVITED);
    await restore.click();
    await expect(restore).toBeHidden();
    const afterRestore = await emails();
    expect(afterRestore.live).toContain(INVITED);
    expect(afterRestore.gone).not.toContain(INVITED);

    // The browser's own device: rename it and set its room.
    await destination("Devices").click();
    await admin.getByText("Chrome", { exact: true }).first().click();
    await admin.getByLabel("Name").fill("Study laptop");
    await admin.getByLabel("Room").fill("Study");
    await shot(admin, "device-page");
    await admin.getByRole("button", { name: "Save" }).click();
    await expect(
      admin.getByRole("button", { name: /^Study laptop/ }).first(),
    ).toBeVisible();
    const listed = await ask(admin, "devices.list", {});
    expect(
      (listed.body as Messages["devices.listed"]).devices.map((one) => [
        one.name,
        one.room_name,
      ]),
    ).toEqual([["Study laptop", "Study"]]);

    // A household invite, made in the panel.
    await admin
      .getByRole("button", { name: "Invite a household device" })
      .click();
    await shot(admin, "household-invite-sheet");
    await admin.getByRole("button", { name: "Make invite" }).click();
    const code = await admin.getByLabel("Invite code").inputValue();
    await shot(admin, "household-invite-with-code");
    const invites = await ask(admin, "devices.invite_list", {});
    expect(
      (invites.body as Messages["devices.invites"]).invites.map(
        (one) => one.code,
      ),
    ).toEqual([code]);
    await admin.getByRole("button", { name: "Done" }).click();
    await expect(
      admin.getByRole("button", { name: "Withdraw" }).first(),
    ).toBeVisible();
    await shot(admin, "devices-list-invites-group");

    // A household device uses the invite and waits.
    await openDeviceCore(admin, "tablet");
    await waitFor(admin, "tablet", "session.welcome");
    const accepted = await deviceAsk(admin, "tablet", "signin.invite", {
      code,
    });
    expect(accepted.type).toBe("signin.accepted");
    const asked = await deviceAsk(admin, "tablet", "signin.ask_to_join", {
      form: "tablet",
      capabilities: { screen: true },
    });
    expect(asked.type).toBe("signin.waiting");
    const request = asked.body as Messages["signin.waiting"];

    // The admin approves it in the panel. The Devices destination stays open:
    // the waiting list is read again on its own.
    const title = `Household tablet · ${request.match_number}`;
    const waitingRow = admin.getByRole("button", { name: title });
    await expect(waitingRow).toBeVisible({ timeout: 10_000 });
    await waitingRow.click();
    await expect(admin.getByText("Waiting for approval").last()).toBeVisible();
    await shot(admin, "waiting-device-page");
    await admin.getByRole("button", { name: "Approve" }).click();
    await waitFor(admin, "tablet", "signin.approved");
    const registered = await deviceAsk(admin, "tablet", "signin.register", {
      kind: "household",
      form: "tablet",
      name: "Kitchen tablet",
      room: "Kitchen",
      capabilities: { screen: true },
      waiting_token: request.waiting_token,
    });
    expect(registered.type).toBe("signin.granted");
    // The waiting row is gone and the tablet is in the signed-in list.
    await expect(waitingRow).toBeHidden();
    const approvedRow = admin.getByRole("button", {
      name: /^Kitchen tablet.*(Online|Offline)/,
    });
    await expect(approvedRow).toBeVisible();

    // A second invite stays open on screen while a device claims it: the
    // sheet closes on its own once the code is claimed (decision 1515). The
    // invite counts as used when the admin approves the device.
    await admin
      .getByRole("button", { name: "Invite a household device" })
      .click();
    await admin.getByRole("button", { name: "Make invite" }).click();
    const claimedCode = await admin.getByLabel("Invite code").inputValue();
    await openDeviceCore(admin, "hall");
    await waitFor(admin, "hall", "session.welcome");
    await deviceSend(admin, "hall", "signin.invite", { code: claimedCode });
    const hallAsked = await deviceAsk(admin, "hall", "signin.ask_to_join", {
      form: "tablet",
      capabilities: { screen: true },
    });
    expect(hallAsked.type).toBe("signin.waiting");
    const hallRequest = hallAsked.body as Messages["signin.waiting"];
    await expect(admin.getByLabel("Invite code")).toBeVisible();
    const waiting = await ask(admin, "devices.list_waiting", {});
    const hall = (
      waiting.body as Messages["devices.waiting_list"]
    ).devices.find((one) => one.match_number === hallRequest.match_number);
    await ask(admin, "devices.approve", { device: hall?.device ?? "" });
    await waitFor(admin, "hall", "signin.approved");
    const hallRegistered = await deviceAsk(admin, "hall", "signin.register", {
      kind: "household",
      form: "tablet",
      name: "Hall tablet",
      room: "Hall",
      capabilities: { screen: true },
      waiting_token: hallRequest.waiting_token,
    });
    expect(hallRegistered.type).toBe("signin.granted");
    await expect(admin.getByLabel("Invite code")).toBeHidden({
      timeout: 10_000,
    });
    await expect(admin.getByText(claimedCode)).toBeHidden();

    // The approved tablet's own settings save on the real server.
    await approvedRow.click();
    await admin.getByRole("combobox", { name: "Light and dark" }).click();
    await admin.getByRole("option", { name: "By time" }).click();
    await expect(admin.getByText("Dark from")).toBeVisible();
    await expect(admin.getByText("Light from")).toBeVisible();
    await admin.getByRole("radio", { name: "Figure asleep" }).click();
    await expect(admin.getByText("Closes after a silence of")).toBeVisible();
    await shot(admin, "tablet-settings", true);
    const saveTablet = admin.getByRole("button", {
      name: "Save",
      exact: true,
    });
    // Save floats at the foot of the screen, also with the page at its top.
    await admin.locator("main").evaluate((page) => page.scrollTo(0, 0));
    await expect(saveTablet).toBeInViewport({ ratio: 1 });
    await saveTablet.click();
    await expect(saveTablet).toBeHidden();
    expect(await admin.getByRole("alert").allTextContents()).toEqual([]);
    await expect(
      admin.getByRole("radio", { name: "Figure asleep" }),
    ).toHaveAttribute("aria-checked", "true");
    // The server holds what was saved.
    const tablets = await ask(admin, "devices.list", {});
    const tablet = (tablets.body as Messages["devices.listed"]).devices.find(
      (one) => one.name === "Kitchen tablet",
    );
    const stored = await ask(admin, "settings.read", {
      owner: { type: "device", device: tablet?.device ?? "" },
    });
    const values = (stored.body as Messages["settings.values"]).values;
    expect(
      Object.fromEntries(values.map((one) => [one.setting_key, one.value])),
    ).toMatchObject({
      light_and_dark: "time_of_day",
      night_screen: { night_screen: "figure_asleep" },
    });

    // The device has an address of its own, and a reload stays there. Back
    // leads to the page that was open before.
    const tabletPath = `/devices/${tablet?.device}`;
    await expect(admin).toHaveURL(server.origin + tabletPath);
    await admin.reload();
    await expect(admin.getByText("Dark from")).toBeVisible();
    await expect(admin).toHaveURL(server.origin + tabletPath);
    await destination("AI tools").click();
    await expect(admin).toHaveURL(`${server.origin}/ai-tools`);
    await admin.goBack();
    await expect(admin.getByText("Dark from")).toBeVisible();

    // The invited person signs in with a code the admin gave from their page.
    // The card's own mail request replaces an earlier code, so the code is
    // given after the card shows its code form.
    await destination("People").click();
    await admin.getByText("grace", { exact: true }).first().click();
    const person = await open();
    await signIn(person, server, INVITED, async () => {
      await admin.getByRole("button", { name: "Give a sign-in code" }).click();
      const code = await admin
        .getByLabel("Sign-in code", { exact: true })
        .inputValue();
      await expect(admin.getByText(/Valid until/)).toBeVisible();
      await shot(admin, "admin-code-sheet");
      await admin.getByRole("button", { name: "Done" }).click();
      return code;
    });
    await expect(
      person.getByRole("heading", { name: "grace", exact: true }),
    ).toBeVisible();

    // The admin makes an accent of their own for the person, and the server
    // keeps its four colours.
    await admin.getByRole("button", { name: /^Accent/ }).click();
    await admin.getByText("Make your own").click();
    const saveAccent = admin.getByRole("button", { name: "Save", exact: true });
    await saveAccent.click();
    await expect(saveAccent).toBeHidden();
    expect(await admin.getByRole("alert").allTextContents()).toEqual([]);
    const people = await ask(admin, "people.list", {});
    const grace = (people.body as Messages["people.listed"]).people.find(
      (one) => one.email === INVITED,
    );
    const accent = await ask(admin, "settings.read", {
      owner: { type: "person", person: grace?.person ?? "" },
      setting_keys: ["accent"],
    });
    const own = (accent.body as Messages["settings.values"]).values.find(
      (one) => one.setting_key === "accent",
    )?.value as Record<string, unknown>;
    expect(own.accent_name).toBe("own");
    for (const field of [
      "accent_own_first_light_colour",
      "accent_own_first_dark_colour",
      "accent_own_second_light_colour",
      "accent_own_second_dark_colour",
    ])
      expect(own[field]).toMatch(/^#[0-9a-f]{6}$/);

    // A link of an app signs in and goes on to the page it asks for. The token
    // is in the address no more, also not one step back.
    const link = await ask(admin, "admin_link.create", {});
    const { url } = link.body as Messages["admin_link.created"];
    const linked = await (await browser.newContext()).newPage();
    await linked.goto(`${url}&page=devices%2F${tablet?.device}`);
    await expect(linked.getByText("Dark from")).toBeVisible();
    await expect(linked).toHaveURL(server.origin + tabletPath);

    // The admin's own core makes a code for another device. The page that was
    // asked for opens after the sign-in.
    const second = await (await browser.newContext()).newPage();
    await second.goto(`${server.origin}/people`);
    await signIn(second, server, ADMIN, async () => {
      const forDevice = await ask(admin, "signin.code_for_device", {});
      expect(forDevice.type).toBe("signin.code_issued");
      return (forDevice.body as Messages["signin.code_issued"]).code;
    });
    await expect(second.getByRole("heading", { name: "People" })).toBeVisible();
  } finally {
    await server.stop();
  }
});
