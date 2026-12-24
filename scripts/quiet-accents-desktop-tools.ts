/// <reference types="node" />
// What scripts/quiet-accents-desktop-drive.ts is written with: a desktop app
// over WebDriver (more than one can run at once), the admin panel in a real
// browser, the server's stop and start, its database, and the clauses.
// scripts/quiet-accents-desktop-proof.sh sets the environment.
import { Database } from "bun:sqlite";
import { type ChildProcess, spawn } from "node:child_process";
import { openSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import type { Browser, Page } from "@playwright/test";

export const env = (name: string): string => {
  const value = process.env[name];
  if (value === undefined) throw new Error(`${name} is not set`);
  return value;
};

export const EVIDENCE = env("EVIDENCE");
export const HTTPS_PORT = env("HTTPS_PORT");
const EMAIL = env("EMAIL");

export const sleep = (ms: number) =>
  new Promise((resolve) => setTimeout(resolve, ms));

export async function waitFor<T>(
  what: string,
  check: () => Promise<T | null | undefined | false>,
  seconds = 30,
): Promise<T> {
  const end = Date.now() + seconds * 1000;
  let last = "";
  while (Date.now() < end) {
    try {
      const found = await check();
      if (found) return found;
    } catch (error) {
      last = String(error);
    }
    await sleep(250);
  }
  throw new Error(`timed out waiting for ${what} ${last}`.trim());
}

export function must(holds: boolean, what: string) {
  if (!holds) throw new Error(what);
}

/** "14:02", in the local time the app uses. */
export const clockOf = (date: Date) =>
  `${String(date.getHours()).padStart(2, "0")}:${String(date.getMinutes()).padStart(2, "0")}`;

// ---- The sign-in mails

const mails = () =>
  readdirSync(env("MAIL_DIR")).filter((name) => name.startsWith("mail-"));

const codeAfter = (before: number) =>
  waitFor(
    "the sign-in mail",
    async () => {
      const files = mails();
      if (files.length <= before) return null;
      const mail = readFileSync(
        join(env("MAIL_DIR"), `mail-${files.length}.txt`),
        "utf8",
      );
      return mail.match(/sign-in code: (\d{6})/)?.[1];
    },
    60,
  );

// ---- A desktop app, over WebDriver

const ELEMENT = "element-6066-11e4-a52e-4f735466cecf";
type Handle = string;
const asElement = (handle: Handle) => ({ [ELEMENT]: handle });
export const ESCAPE = "\uE00C";
const ENTER = "\uE007";

const quote = (text: string) =>
  text.includes("'")
    ? `concat('${text.split("'").join(`',"'",'`)}')`
    : `'${text}'`;

const clickableXpath = (text: string) =>
  `(//button|//a|//*[@role='button' or @role='tab' or @role='menuitem' or @role='radio' or @role='option'])` +
  `[normalize-space(.)=${quote(text)} or @aria-label=${quote(text)}]`;

export class DesktopApp {
  private sessionId = "";
  constructor(
    private readonly driverUrl: string,
    readonly deviceName: string,
  ) {}

  private async wd<T = unknown>(
    method: string,
    path: string,
    body?: unknown,
  ): Promise<T> {
    const response = await fetch(`${this.driverUrl}${path}`, {
      method,
      headers: { "content-type": "application/json" },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    const text = await response.text();
    const json = text ? JSON.parse(text) : {};
    if (!response.ok) {
      const { error = "", message = text } = json.value ?? {};
      throw new Error(
        `${method} ${path}: ${response.status} ${error} ${message}`.slice(
          0,
          400,
        ),
      );
    }
    return json.value as T;
  }

  private at = (path: string) => `/session/${this.sessionId}${path}`;

  async open() {
    const { sessionId } = await this.wd<{ sessionId: string }>(
      "POST",
      "/session",
      {
        capabilities: {
          alwaysMatch: {
            browserName: "wry",
            "tauri:options": { application: env("APP_BINARY") },
          },
        },
      },
    );
    this.sessionId = sessionId;
    await this.size(1280, 800);
    await sleep(2000);
  }

  size(width: number, height: number) {
    return this.wd("POST", this.at("/window/rect"), {
      x: 0,
      y: 0,
      width,
      height,
    });
  }

  async close() {
    if (this.sessionId)
      await this.wd("DELETE", this.at("")).catch(() => undefined);
    this.sessionId = "";
  }

  run<T>(script: string, ...args: unknown[]) {
    return this.wd<T>("POST", this.at("/execute/sync"), { script, args });
  }

  text() {
    return this.run<string>("return document.body.innerText");
  }

  async first(xpath: string): Promise<Handle | null> {
    const found = await this.wd<Record<string, string>[]>(
      "POST",
      this.at("/elements"),
      { using: "xpath", value: xpath },
    );
    for (const one of found) {
      const handle = one[ELEMENT];
      if (
        await this.wd<boolean>("GET", this.at(`/element/${handle}/displayed`))
      )
        return handle;
    }
    return null;
  }

  /** Presses it once it is there and nothing, such as a closing sheet, covers it. */
  clickXpath(xpath: string, what = xpath) {
    return waitFor(`${what} to be there`, async () => {
      const handle = await this.first(xpath);
      if (!handle) return false;
      await this.wd("POST", this.at(`/element/${handle}/click`), {});
      return true;
    });
  }

  /** Presses a clickable thing by its visible text or aria-label. */
  click(text: string) {
    return this.clickXpath(clickableXpath(text), `"${text}"`);
  }

  has(text: string) {
    return this.first(clickableXpath(text));
  }

  waitText(text: string, seconds = 30) {
    return waitFor(
      `the text "${text}"`,
      async () => (await this.text()).includes(text),
      seconds,
    );
  }

  waitNoText(text: string, seconds = 30) {
    return waitFor(
      `the text "${text}" to go`,
      async () => !(await this.text()).includes(text),
      seconds,
    );
  }

  private field(label: string) {
    const q = quote(label);
    return waitFor(`the field "${label}"`, () =>
      this.first(
        `//input[@aria-label=${q} or @placeholder=${q}]` +
          `|//label[normalize-space(.)=${q}]/following::input[1]`,
      ),
    );
  }

  async typeInto(label: string, text: string, enter = false) {
    const handle = await this.field(label);
    await this.wd("POST", this.at(`/element/${handle}/click`), {});
    await this.wd("POST", this.at(`/element/${handle}/value`), {
      text: enter ? `${text}${ENTER}` : text,
    });
  }

  /** Replaces what a field holds, and tells React. */
  async setField(label: string, text: string) {
    await this.run(
      `const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set;
       setter.call(arguments[0], arguments[1]);
       arguments[0].dispatchEvent(new Event("input", { bubbles: true }));`,
      asElement(await this.field(label)),
      text,
    );
  }

  private actions(source: object) {
    return this.wd("POST", this.at("/actions"), { actions: [source] });
  }

  press(...keys: string[]) {
    return this.actions({
      type: "key",
      id: "keyboard",
      actions: keys.flatMap((value) => [
        { type: "keyDown", value },
        { type: "keyUp", value },
      ]),
    });
  }

  /** A drag of the pointer through these points, held down. */
  drag(points: { x: number; y: number }[]) {
    const move = ({ x, y }: { x: number; y: number }, duration: number) => ({
      type: "pointerMove",
      duration,
      x: Math.round(x),
      y: Math.round(y),
    });
    return this.actions({
      type: "pointer",
      id: "mouse",
      actions: [
        move(points[0], 0),
        { type: "pointerDown", button: 0 },
        ...points.slice(1).map((point) => move(point, 60)),
        { type: "pointerUp", button: 0 },
      ],
    });
  }

  async shot(name: string) {
    // Let a sheet, a mark or a colour finish its movement first.
    await sleep(700);
    const png = await this.wd<string>("GET", this.at("/screenshot"));
    writeFileSync(join(EVIDENCE, `${name}.png`), Buffer.from(png, "base64"));
  }

  /** Pairs with the server as a personal device, through the first-run panes. */
  async signIn() {
    await this.click("Get started");
    // The server search may find nothing: then the address field already shows.
    if (await this.has("Type the address"))
      await this.click("Type the address");
    await this.typeInto("Server address", `localhost:${HTTPS_PORT}`);
    await this.click("Continue");
    await sleep(2000);
    // A build from before the two packages asks this on a desktop too.
    if ((await this.text()).includes("Whose device is this?"))
      await this.click("Continue");
    const before = mails().length;
    await this.typeInto("Email", EMAIL);
    await this.click("Continue");
    const code = await codeAfter(before);
    // The code's input is invisible (boxes are drawn over it): focus it.
    await waitFor("the code input", () =>
      this.run<boolean>(
        `const input = document.querySelector("input[aria-label='Code']");
         input?.focus();
         return !!input;`,
      ),
    );
    await this.press(...code);
    await sleep(500);
    if (await this.has("Continue")) await this.click("Continue");
    await this.typeInto("Device name", this.deviceName);
    await this.click("Continue");
    await waitFor(
      "the Overview",
      async () => {
        if (await this.has("Not now")) await this.click("Not now");
        return (await this.text()).includes("Talk to Heem");
      },
      60,
    );
  }

  /** What the app paints with its accent now, and the accent on its root. */
  accent() {
    return this.run<{ colour: string; onRoot: string }>(
      `const probe = document.createElement("div");
       probe.style.background = "var(--accent)";
       document.body.append(probe);
       const colour = getComputedStyle(probe).backgroundColor;
       probe.remove();
       const root = document.documentElement;
       const named = [...root.classList].find((name) => name.startsWith("accent-"));
       return { colour, onRoot: named ?? root.style.getPropertyValue("--accent") };`,
    );
  }

  waitAccent(onRoot: string) {
    return waitFor(
      `${this.deviceName} to show ${onRoot}`,
      async () => {
        const now = await this.accent();
        return now.onRoot.includes(onRoot) ? now : null;
      },
      20,
    );
  }
}

// ---- The admin panel, in a browser

export type Panel = { browser: Browser; page: Page };

export async function openPanel(): Promise<Panel> {
  // Playwright is a dependency of the admin panel, not of the root.
  const { chromium } = createRequire(
    join(env("REPO"), "apps/web-admin/package.json"),
  )("@playwright/test") as typeof import("@playwright/test");
  const browser = await chromium.launch({
    args: ["--ignore-certificate-errors"],
  });
  const context = await browser.newContext({
    ignoreHTTPSErrors: true,
    viewport: { width: 1360, height: 900 },
  });
  const page = await context.newPage();
  page.setDefaultTimeout(20_000);
  await page.goto(`https://localhost:${HTTPS_PORT}/`);
  return { browser, page };
}

export async function panelSignIn({ page }: Panel) {
  const before = mails().length;
  await page.getByLabel("Email").fill(EMAIL);
  await page.getByRole("button", { name: "Continue" }).click();
  await page.getByText("Enter the code sent to").waitFor();
  await page.locator("input").first().focus();
  await page.keyboard.type(await codeAfter(before));
  await page.getByRole("button", { name: "Continue" }).click();
  await page.getByRole("heading", { name: "People" }).waitFor();
}

export async function panelShot({ page }: Panel, name: string) {
  await page.waitForTimeout(700);
  await page.screenshot({ path: join(EVIDENCE, `${name}.png`) });
}

// ---- The server, stopped and started again on the same data

let serverPid = Number(env("SERVER_PID"));
let ownServer: ChildProcess | undefined;

const serverListens = () =>
  fetch(`https://localhost:${HTTPS_PORT}/`, {
    tls: { rejectUnauthorized: false },
  } as RequestInit).then(
    () => true,
    () => false,
  );

/** Gives the moment the server was told to stop. */
export async function stopServer(): Promise<Date> {
  const at = new Date();
  process.kill(serverPid, "SIGINT");
  await waitFor("the server to stop", async () => !(await serverListens()));
  return at;
}

export async function startServer() {
  const log = openSync(env("SERVER_LOG"), "a");
  ownServer = spawn(env("SERVER_BINARY"), JSON.parse(env("SERVER_ARGUMENTS")), {
    stdio: ["ignore", log, log],
    env: { ...process.env, TMPDIR: env("SERVER_TMPDIR"), RUST_LOG: "info" },
  });
  serverPid = ownServer.pid as number;
  await waitFor("the server to start", serverListens, 60);
}

export const endOwnServer = () => ownServer?.kill("SIGINT");

type Row = Record<string, string | number | null>;

/** Reads the server's own database, also while the server is stopped. */
export function rows(sql: string, ...values: (string | number)[]): Row[] {
  const database = new Database(join(env("SERVER_DATA"), "heem.db"), {
    readonly: true,
  });
  try {
    return database.query(sql).all(...values) as Row[];
  } finally {
    database.close();
  }
}

const accentColumns =
  "accent_name, accent_own_first_light_colour as first_light, accent_own_first_dark_colour as first_dark, " +
  "accent_own_second_light_colour as second_light, accent_own_second_dark_colour as second_dark";

/** The accent the server keeps for the household. */
export const householdAccent = () =>
  rows(`select ${accentColumns} from household_settings`)[0];

/** The accent the server keeps for a device, by its name. */
export const deviceAccent = (deviceName: string) =>
  rows(
    `select ${accentColumns} from device_settings join devices using (device_id) where device_name = ?`,
    deviceName,
  )[0];

// ---- Clauses

const lines: string[] = [];
let failed = 0;

/**
 * One clause: it passes or fails on its own, with what was seen. `failShot`
 * takes a picture when it fails; a passing one takes its own.
 */
export async function clause(
  name: string,
  body: () => Promise<string>,
  failShot: (file: string) => Promise<unknown>,
) {
  let line: string;
  try {
    line = `${name}: ok (${await body()})`;
  } catch (error) {
    failed += 1;
    const file = `failed-${name.split(" ")[0]}`;
    await failShot(file).catch(() => undefined);
    line = `${name}: failed (${String(error).replace(/\s+/g, " ").slice(0, 400)}) -> ${file}.png`;
  }
  lines.push(line);
  console.log(`[clause] ${line}`);
}

/** Writes the result. False when a clause failed or the drive stopped. */
export function writeClauses(stopped?: unknown): boolean {
  if (stopped !== undefined) lines.push(`stopped: ${String(stopped)}`);
  writeFileSync(join(EVIDENCE, "drive-clauses.txt"), `${lines.join("\n")}\n`);
  return failed === 0 && stopped === undefined;
}
