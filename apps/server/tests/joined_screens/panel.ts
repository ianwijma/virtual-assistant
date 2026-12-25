/// <reference types="node" />
// The admin panel's part of the joined run: a Playwright browser behind a small
// HTTP server, so one signed-in page lives through the whole run. run.sh starts
// it and posts a step name; the answer is `ok ...` or `failed ...`.
//
//   bun apps/server/tests/joined_screens/panel.ts
//
// Environment: CONTROL_PORT, ORIGIN (the server's https address), MAIL_DIR (the
// mail sink's folder), MAIL_PORT, EVIDENCE, ADMIN_EMAIL, HOUSEHOLD_NAME,
// ASSISTANT_NAME, DESKTOP_NAME, SETTING_PHRASE (what the Audit row says).
// Playwright is the one of the web-admin package.
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import type { Page } from "../../../web-admin/node_modules/@playwright/test";

const env = (name: string, fallback?: string): string => {
  const value = process.env[name] ?? fallback;
  if (value === undefined) throw new Error(`${name} is not set`);
  return value;
};

const REPO = join(import.meta.dir, "../../../..");
const PLAYWRIGHT = join(REPO, "apps/web-admin/node_modules/@playwright/test");
const CONTROL_PORT = Number(env("CONTROL_PORT", "4501"));
const ORIGIN = env("ORIGIN");
const MAIL_DIR = env("MAIL_DIR");
const MAIL_PORT = env("MAIL_PORT", "2525");
const EVIDENCE = env("EVIDENCE");
const ADMIN_EMAIL = env("ADMIN_EMAIL");
const HOUSEHOLD_NAME = env("HOUSEHOLD_NAME", "Joined");
const ASSISTANT_NAME = env("ASSISTANT_NAME", "Juno");
const DESKTOP_NAME = env("DESKTOP_NAME", "joined-desktop");
const SET_UP_ASSISTANT = env("SET_UP_ASSISTANT", "Heem");

mkdirSync(EVIDENCE, { recursive: true });
const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

const { chromium } = (await import(
  PLAYWRIGHT
)) as typeof import("../../../web-admin/node_modules/@playwright/test");
const browser = await chromium.launch({
  args: ["--ignore-certificate-errors"],
});
const context = await browser.newContext({
  ignoreHTTPSErrors: true,
  viewport: { width: 1280, height: 800 },
});
const page: Page = await context.newPage();
page.setDefaultTimeout(30_000);

const shot = (name: string) =>
  page.screenshot({ path: join(EVIDENCE, `${name}.png`) });

const mailCount = () =>
  readdirSync(MAIL_DIR).filter((name) => name.startsWith("mail-")).length;

/** The code of the newest mail after the first `before` mails. */
async function mailedCode(before: number): Promise<string> {
  const end = Date.now() + 60_000;
  while (Date.now() < end) {
    const files = readdirSync(MAIL_DIR).filter((name) =>
      name.startsWith("mail-"),
    );
    if (files.length > before) {
      const mail = readFileSync(
        join(MAIL_DIR, `mail-${files.length}.txt`),
        "utf8",
      );
      const code = mail.match(/sign-in code: (\d{6})/)?.[1];
      if (code) return code;
    }
    await sleep(100);
  }
  throw new Error("no mail with a code came");
}

const next = () => page.getByRole("button", { name: "Continue" }).click();

/** The words on the page. */
const pageText = async () => (await page.locator("body").textContent()) ?? "";

/** What a failed step leaves for the diagnosis. */
async function dump(name: string) {
  try {
    writeFileSync(join(EVIDENCE, `panel-${name}.txt`), await pageText());
    await shot(`panel-${name}-failed`);
  } catch {}
}

type Step = () => Promise<string | undefined>;

// The `?value=` of the step's request.
let stepValue = "";
// The `?old=` of the step's request: the value before the change, when it had one.
let stepOldValue = "";

const steps: Record<string, Step> = {
  /** First-run set-up through the panel's wizard, ending signed in with the mailed code. */
  async setup() {
    await page.goto(ORIGIN);
    await page.getByRole("button", { name: "Get started" }).click();
    await page.getByLabel("Host").fill("127.0.0.1");
    await page.getByLabel("Port").fill(MAIL_PORT);
    await page.getByRole("combobox", { name: "Security" }).click();
    await page.getByRole("option", { name: "No encryption" }).click();
    await page.getByLabel("From address").fill("heem@example.org");
    await shot("panel-1-mail");
    await next();
    await page.getByLabel("Email").fill(ADMIN_EMAIL);
    const before = mailCount();
    await next();
    await page.getByText("Enter the code sent to").waitFor();
    const code = await mailedCode(before);
    await page.locator("input").first().focus();
    await page.keyboard.type(code);
    await next();
    await page.getByRole("heading", { name: "Your household" }).waitFor();
    await page.getByLabel("Name").fill(HOUSEHOLD_NAME);
    await next();
    await page.getByRole("radio", { name: "Ollama" }).click();
    await page.getByRole("button", { name: "Model", exact: true }).click();
    const models = page.getByRole("dialog", { name: "Choose a model" });
    await models.getByRole("button", { name: /Ollama/ }).click();
    await models.getByRole("button", { name: /^Use a model by name/ }).click();
    await models
      .getByRole("textbox", { name: "Use a model by name" })
      .fill("stub");
    await models.getByRole("button", { name: "Use", exact: true }).click();
    await shot("panel-2-ai-provider");
    await next();
    await page.getByRole("heading", { name: "Speech" }).waitFor();
    await next();
    // With the models linked in, the step goes on at once. Without them the
    // download fails in the run's network namespace: "Skip for now".
    const skip = page.getByRole("button", { name: "Skip for now" });
    const people = page.getByRole("heading", { name: "People" });
    await skip.or(people).waitFor();
    if (await skip.isVisible()) await skip.click();
    await people.waitFor();
    await shot("panel-3-signed-in");
    return `signed in with the mailed code ${code}`;
  },

  /** A new assistant with Notifications, the admin's own, on the desktop. */
  async assistant() {
    await page.getByRole("button", { name: "Assistants" }).click();
    await page.getByRole("button", { name: "Add an assistant" }).click();
    await page.getByLabel("Name", { exact: true }).fill(ASSISTANT_NAME);
    await page.getByRole("switch", { name: "Notifications" }).click();
    await page.getByRole("combobox", { name: "Belongs to" }).click();
    await page.getByRole("option", { name: ADMIN_EMAIL }).click();
    await page.getByRole("radio", { name: "Chosen" }).click();
    await page.getByRole("switch", { name: DESKTOP_NAME }).click();
    await shot("panel-4-assistant-form");
    await page.getByRole("button", { name: "Save" }).click();
    // The list shows the saved assistant as "Juno Personal · Ollama".
    await page
      .getByRole("button", { name: new RegExp(`^${ASSISTANT_NAME}\\b`) })
      .waitFor();
    await shot("panel-5-assistant-saved");
    return `${ASSISTANT_NAME} saved with Notifications, for ${ADMIN_EMAIL}, on ${DESKTOP_NAME}`;
  },

  /**
   * The desktop shows only the first assistant it is sent, and that is the
   * oldest one (the set-up assistant, on all devices). To see the new one, the
   * set-up assistant is taken off the desktop: Devices, Chosen, none ticked.
   */
  async set_up_assistant_off_desktop() {
    await page.getByRole("button", { name: "Assistants" }).click();
    await page
      .getByRole("button", { name: new RegExp(`^${SET_UP_ASSISTANT}\\b`) })
      .click();
    await page.getByRole("radio", { name: "Chosen" }).click();
    await shot("panel-7-set-up-assistant-devices");
    await page.getByRole("button", { name: "Save" }).click();
    await page
      .getByRole("button", { name: "Save" })
      .waitFor({ state: "hidden" });
    await shot("panel-8-set-up-assistant-saved");
    return `${SET_UP_ASSISTANT} is on no chosen device now`;
  },

  /**
   * The Audit view of the Logs lists the change a device made to its settings:
   * the setting and device (SETTING_PHRASE) and the new value (`?value=`).
   */
  async audit() {
    const newValue = stepValue;
    if (!newValue) throw new Error("the audit step needs ?value=<new value>");
    await page.getByRole("button", { name: "Audit", exact: true }).click();
    const title = page
      .getByText(new RegExp(env("SETTING_PHRASE"), "i"))
      .first();
    await title.waitFor({ timeout: 60_000 });
    await shot("panel-6-audit");
    // The row of that setting and device: the nearest ancestor of its title
    // that holds the old value. Under the title the row shows the old value
    // (struck through) and, after an arrow, the new value (bold): each is
    // asserted in its own cell, and only inside this row.
    const row = title.locator(
      "xpath=ancestor::*[.//span[contains(@class,'line-through')]][1]",
    );
    const oldCell = row.locator(
      "xpath=.//span[contains(@class,'line-through')]",
    );
    const newCell = oldCell.locator("xpath=following-sibling::span[last()]");
    const shownOld = ((await oldCell.textContent()) ?? "").trim();
    const shownNew = ((await newCell.textContent()) ?? "").trim();
    if (!new RegExp(`^${newValue}$`, "i").test(shownNew))
      throw new Error(
        `the Audit row's new value is "${shownNew}", not ${newValue} (old: "${shownOld}")`,
      );
    const oldValue = stepOldValue;
    if (oldValue && !new RegExp(`^${oldValue}$`, "i").test(shownOld))
      throw new Error(
        `the Audit row's old value is "${shownOld}", not ${oldValue} (new: "${shownNew}")`,
      );
    return `Audit shows old "${shownOld}" -> new "${shownNew}"`;
  },
};

Bun.serve({
  hostname: "127.0.0.1",
  port: CONTROL_PORT,
  idleTimeout: 0,
  async fetch(request) {
    const url = new URL(request.url);
    const name = url.pathname.slice(1);
    stepValue = url.searchParams.get("value") ?? "";
    stepOldValue = url.searchParams.get("old") ?? "";
    if (name === "stop") {
      setTimeout(async () => {
        await browser.close();
        process.exit(0);
      }, 50);
      return new Response("bye\n");
    }
    const step = steps[name];
    if (!step) return new Response(`failed (no step ${name})\n`);
    try {
      const note = await step();
      return new Response(`ok${note ? ` (${note})` : ""}\n`);
    } catch (error) {
      await dump(name);
      return new Response(
        `failed (${String(error).replace(/\s+/g, " ").slice(0, 400)})\n`,
      );
    }
  },
});
console.log(`[panel] listening on ${CONTROL_PORT}`);
