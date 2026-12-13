/// <reference types="node" />
// Drives the real desktop app (debug build, real core) through the launcher,
// with no person. A minimal W3C WebDriver client over fetch, talking to
// tauri-driver. Run by scripts/launcher-proof.sh. The global key is pressed
// with xdotool on the virtual display, so the app's own shortcut grab is what
// opens the launcher. Every step asserts through the page (the DOM) and fails
// the run loudly; a screenshot of the whole display is taken either way.
//
// Environment: DRIVER_URL, APP_BINARY, EVIDENCE, XDOTOOL, MAIL_DIR, EMAIL,
// DEVICE_NAME, HTTPS_PORT, ADMIN_FILE, REPO, DB (as scripts/desktop-screens-drive.ts).
import { spawn, spawnSync } from "node:child_process";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const env = (name: string, fallback?: string): string => {
  const value = process.env[name] ?? fallback;
  if (value === undefined) throw new Error(`${name} is not set`);
  return value;
};

const DRIVER_URL = env("DRIVER_URL", "http://127.0.0.1:4444");
const APP_BINARY = env("APP_BINARY");
const EVIDENCE = env("EVIDENCE");
const XDOTOOL = env("XDOTOOL");
const MAIL_DIR = env("MAIL_DIR");
const EMAIL = env("EMAIL");
const DEVICE_NAME = env("DEVICE_NAME");
const HTTPS_PORT = env("HTTPS_PORT", "8443");
const ADMIN_FILE = env("ADMIN_FILE");
const REPO = env("REPO");
const ASSISTANT = env("ASSISTANT_NAME", "Heem");
const DISPLAY = env("DISPLAY");
const NOTIFICATION_TITLE = "Heem launcher proof";

const ELEMENT = "element-6066-11e4-a52e-4f735466cecf";
const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

// ---- WebDriver

let sessionId = "";

async function wd<T = unknown>(
  method: string,
  path: string,
  body?: unknown,
): Promise<T> {
  const response = await fetch(`${DRIVER_URL}${path}`, {
    method,
    headers: { "content-type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const text = await response.text();
  const json = text ? JSON.parse(text) : {};
  if (!response.ok) {
    throw new Error(
      `${method} ${path}: ${response.status} ${json.value?.error ?? ""} ${json.value?.message ?? text}`.slice(
        0,
        400,
      ),
    );
  }
  return json.value as T;
}

const session = (path: string) => `/session/${sessionId}${path}`;

async function startSession() {
  const value = await wd<{ sessionId: string }>("POST", "/session", {
    capabilities: {
      alwaysMatch: {
        browserName: "wry",
        "tauri:options": { application: APP_BINARY },
      },
    },
  });
  sessionId = value.sessionId;
}

type Handle = string;
const handleOf = (value: unknown): Handle =>
  (value as Record<string, string>)[ELEMENT];

async function findAll(using: "css selector" | "xpath", value: string) {
  const found = await wd<unknown[]>("POST", session("/elements"), {
    using,
    value,
  });
  return found.map(handleOf);
}

async function displayed(handle: Handle): Promise<boolean> {
  try {
    return await wd<boolean>("GET", session(`/element/${handle}/displayed`));
  } catch {
    return false;
  }
}

async function run<T>(script: string, ...args: unknown[]): Promise<T> {
  return wd<T>("POST", session("/execute/sync"), { script, args });
}

const bodyText = () => run<string>("return document.body.innerText");

async function firstOf(
  using: "css selector" | "xpath",
  value: string,
): Promise<Handle | null> {
  for (const handle of await findAll(using, value)) {
    if (await displayed(handle)) return handle;
  }
  return null;
}

async function waitFor<T>(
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
    await sleep(300);
  }
  throw new Error(`timed out waiting for ${what} ${last}`.trim());
}

const quote = (text: string) =>
  text.includes("'")
    ? `concat('${text.split("'").join(`',"'",'`)}')`
    : `'${text}'`;

const clickableXpath = (text: string) =>
  `(//button|//a|//*[@role='button' or @role='tab' or @role='menuitem' or @role='radio' or @role='option'])` +
  `[normalize-space(.)=${quote(text)} or @aria-label=${quote(text)}]`;

async function click(text: string, seconds = 30) {
  const handle = await waitFor(
    `"${text}" to be there`,
    () => firstOf("xpath", clickableXpath(text)),
    seconds,
  );
  await wd("POST", session(`/element/${handle}/click`), {});
}

async function field(label: string, seconds = 30): Promise<Handle> {
  const q = quote(label);
  return waitFor(
    `the field "${label}"`,
    () =>
      firstOf(
        "xpath",
        `//input[@aria-label=${q} or @placeholder=${q}]` +
          `|//label[normalize-space(.)=${q}]/following::input[1]` +
          `|//textarea[@aria-label=${q} or @placeholder=${q}]`,
      ),
    seconds,
  );
}

async function typeInto(label: string, text: string) {
  const handle = await field(label);
  await wd("POST", session(`/element/${handle}/click`), {});
  await wd("POST", session(`/element/${handle}/value`), { text });
}

async function waitText(text: string, seconds = 30) {
  await waitFor(
    `the text "${text}"`,
    async () => (await bodyText()).includes(text),
    seconds,
  );
}

/** Keys to whatever has the focus (WebDriver actions). */
async function press(keys: string[]) {
  await wd("POST", session("/actions"), {
    actions: [
      {
        type: "key",
        id: "keyboard",
        actions: keys.flatMap((key) => [
          { type: "keyDown", value: key },
          { type: "keyUp", value: key },
        ]),
      },
    ],
  });
}
const ENTER = "";
const ESCAPE = "";

/** The webview's own screenshot (as the desktop screens proof does). */
async function shot(name: string) {
  const png = await wd<string>("GET", session("/screenshot"));
  writeFileSync(join(EVIDENCE, `${name}.png`), Buffer.from(png, "base64"));
}

// ---- Steps

const lines: string[] = [];
let failed = 0;
async function step(
  name: string,
  file: string,
  body: () => Promise<string | undefined>,
) {
  let line: string;
  try {
    const note = await body();
    line = `${name}: ok${note ? ` (${note})` : ""}`;
  } catch (error) {
    failed += 1;
    line = `${name}: failed (${String(error).replace(/\s+/g, " ").slice(0, 400)})`;
  }
  try {
    await shot(file);
  } catch (error) {
    line += ` [no screenshot: ${String(error).slice(0, 80)}]`;
  }
  lines.push(line);
  console.log(`[step] ${line} -> ${file}.png`);
}

function runBun(args: string[], output: string): Promise<number> {
  return new Promise((resolve) => {
    const child = spawn("bun", args, { cwd: REPO });
    const chunks: Buffer[] = [];
    child.stdout.on("data", (chunk) => chunks.push(chunk));
    child.stderr.on("data", (chunk) => chunks.push(chunk));
    child.on("close", (code) => {
      writeFileSync(output, Buffer.concat(chunks));
      resolve(code ?? 1);
    });
  });
}

const mailCount = () =>
  readdirSync(MAIL_DIR).filter((name) => name.startsWith("mail-")).length;

async function mailCode(before: number): Promise<string> {
  return waitFor(
    "the sign-in mail",
    async () => {
      const files = readdirSync(MAIL_DIR).filter((name) =>
        name.startsWith("mail-"),
      );
      if (files.length <= before) return null;
      const mail = readFileSync(
        join(MAIL_DIR, `mail-${files.length}.txt`),
        "utf8",
      );
      return mail.match(/sign-in code: (\d{6})/)?.[1] ?? null;
    },
    60,
  );
}

// ---- The launcher

const searchLine = () => firstOf("css selector", "[data-launcher-head] input");
const highlightedRow = () =>
  run<string | null>(
    `const row = document.querySelector("[data-launcher-results] [data-highlighted]");
     return row && row.getBoundingClientRect().height > 0 ? row.innerText : null;`,
  );
const launcherText = () =>
  run<string>(
    `const box = document.querySelector("[data-launcher-results]");
     return box ? box.innerText : "";`,
  );

/** The global key, pressed on the display: the app's own shortcut grab opens the launcher. */
async function pressGlobalKey() {
  const result = spawnSync(XDOTOOL, ["key", "alt+space"], {
    env: { ...process.env, DISPLAY },
    encoding: "utf8",
  });
  if (result.status !== 0)
    throw new Error(`xdotool key alt+space failed: ${result.stderr}`);
}

async function openLauncher() {
  await pressGlobalKey();
  await waitFor("the launcher's search line", searchLine, 15);
  await waitFor(
    "the search line to have the focus",
    () =>
      run<boolean>(
        `return document.activeElement === document.querySelector("[data-launcher-head] input");`,
      ),
    10,
  );
}

/** The words are kept while the launcher is closed: Esc clears them. */
async function clearWords() {
  const value = await run<string>(
    `return document.querySelector("[data-launcher-head] input").value;`,
  );
  if (value !== "") await press([ESCAPE]);
  await waitFor(
    "an empty search line",
    async () =>
      (await run<string>(
        `return document.querySelector("[data-launcher-head] input").value;`,
      )) === "",
    5,
  );
}

async function main() {
  await startSession();
  await wd("POST", session("/window/rect"), {
    x: 0,
    y: 0,
    width: 1280,
    height: 800,
  });
  await sleep(2000);

  await step("set-up to the main screens", "00-setup", async () => {
    await click("Get started");
    const link = await firstOf("xpath", clickableXpath("Type the address"));
    if (link) await wd("POST", session(`/element/${link}/click`), {});
    await typeInto("Server address", `localhost:${HTTPS_PORT}`);
    await click("Continue");
    await waitText("Whose device is this?");
    await click("Continue");
    const before = mailCount();
    await typeInto("Email", EMAIL);
    await click("Continue");
    const code = await mailCode(before);
    const codeInput = await waitFor(
      "the code input",
      async () =>
        (await findAll("css selector", "input[aria-label='Code']"))[0],
    );
    await run("arguments[0].focus()", { [ELEMENT]: codeInput });
    await press(code.split(""));
    const next = await firstOf("xpath", clickableXpath("Continue"));
    if (next) await wd("POST", session(`/element/${next}/click`), {});
    await typeInto("Device name", DEVICE_NAME);
    await click("Continue");
    await waitText(`Talk to ${ASSISTANT}`, 60);
    return `code ${code}`;
  });
  if (failed) return;

  // A notification reaches a person's phone only, unless a rule names another
  // device: route everything of this person to the desktop (read once a minute).
  const routeStart = Date.now();
  const deviceId = spawnSync(
    "sqlite3",
    [
      env("DB"),
      `select device_id from devices where device_name='${DEVICE_NAME}'`,
    ],
    { encoding: "utf8" },
  ).stdout.trim();
  await runBun(
    [
      "scripts/proof-second-device.ts",
      HTTPS_PORT,
      ADMIN_FILE,
      "route",
      deviceId,
    ],
    join(EVIDENCE, "second-device-route.txt"),
  );

  await step(
    "1 the global key opens the launcher",
    "launcher-open",
    async () => {
      await openLauncher();
      const text = await launcherText();
      if (!text.includes("Settings"))
        throw new Error(
          `the home list has no Settings row: ${text.slice(0, 200)}`,
        );
      return "search line focused";
    },
  );

  await step(
    "2 typing sett highlights Settings",
    "launcher-search",
    async () => {
      await press(["s", "e", "t", "t"]);
      await waitFor(
        "the highlighted row to be Settings",
        async () => /Settings/.test((await highlightedRow()) ?? ""),
        10,
      );
      const value = await run<string>(
        `return document.querySelector("[data-launcher-head] input").value;`,
      );
      if (value !== "sett") throw new Error(`the search line holds "${value}"`);
      return undefined;
    },
  );

  await step("3 Enter opens the settings view", "launcher-ran", async () => {
    await press([ENTER]);
    await waitFor(
      "the launcher to be gone",
      async () => !(await searchLine()),
      10,
    );
    await waitFor(
      "the settings view",
      async () => (await bodyText()).includes("Density"),
      15,
    );
    await sleep(500);
    return undefined;
  });
  // Escape back out of the settings (it leaves to the screen before).
  await press([ESCAPE]);
  await waitFor(
    "the settings to close",
    async () => !(await bodyText()).includes("Density"),
    10,
  ).catch(() => undefined);

  await step(
    "4 a server timer shows under Running now",
    "launcher-timer",
    async () => {
      const code = await runBun(
        [
          "scripts/proof-second-device.ts",
          HTTPS_PORT,
          ADMIN_FILE,
          "timer",
          "Proof timer",
        ],
        join(EVIDENCE, "second-device-timer.txt"),
      );
      if (code !== 0) throw new Error(`second device exited ${code}`);
      await openLauncher();
      await clearWords();
      await waitFor(
        "Running now with Proof timer in the home list",
        async () => {
          // The group titles are drawn in capitals (innerText follows the CSS).
          const text = (await launcherText()).toLowerCase();
          const now = text.indexOf("running now");
          const timer = text.indexOf("proof timer");
          const all = text.indexOf("all actions");
          return now >= 0 && timer > now && all > timer;
        },
        30,
      );
      return undefined;
    },
  );
  await press([ESCAPE]);
  await waitFor("the launcher to close", async () => !(await searchLine()), 10);

  await step(
    "5 a notification shows in the notification centre",
    "launcher-notification",
    async () => {
      // Wait until the server has read the routing rule (once a minute).
      await sleep(Math.max(0, routeStart + 65_000 - Date.now()));
      await click("Chat");
      await typeInto(`Message ${ASSISTANT}`, "send me a notification");
      await waitText(NOTIFICATION_TITLE, 60);
      await openLauncher();
      await clearWords();
      await press(["n", "o", "t", "i", "f"]);
      await waitFor(
        "the highlighted row to be Notifications",
        async () => /Notifications/.test((await highlightedRow()) ?? ""),
        10,
      );
      await press([ENTER]);
      await waitFor(
        "the notification in the centre",
        async () => (await launcherText()).includes(NOTIFICATION_TITLE),
        30,
      );
      return undefined;
    },
  );

  writeFileSync(join(EVIDENCE, "drive-steps.txt"), `${lines.join("\n")}\n`);
}

main()
  .catch((error) => {
    failed += 1;
    console.error(`drive crashed: ${error}`);
  })
  .finally(async () => {
    try {
      writeFileSync(join(EVIDENCE, "drive-steps.txt"), `${lines.join("\n")}\n`);
      if (sessionId) await wd("DELETE", session(""));
    } catch {}
    console.log(failed ? `FAILED: ${failed} step(s)` : "all steps held");
    process.exit(failed ? 1 : 0);
  });
