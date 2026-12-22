/// <reference types="node" />
// Drives the real desktop app (debug build, real core) through the launcher,
// with no person. A minimal W3C WebDriver client over fetch, talking to
// tauri-driver. Run by scripts/launcher-proof.sh. The global key is pressed
// with xdotool on the virtual display, so the app's own shortcut grab is what
// opens the launcher. Every step asserts through the page (the DOM) and fails
// the run loudly; a screenshot of the whole display is taken either way.
//
// Environment: DRIVER_URL, APP_BINARY, EVIDENCE, XDOTOOL, MAIL_DIR, EMAIL,
// DEVICE_NAME, HTTPS_PORT, ADMIN_FILE, REPO, DB (as scripts/desktop-screens-drive.ts),
// APPS_DIR (a folder of desktop entries the app reads) and APP_MARKER (a file
// the proof application creates when it is started).
import { spawn, spawnSync } from "node:child_process";
import {
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { deflateSync } from "node:zlib";

const env = (name: string, fallback?: string): string => {
  const value = process.env[name] ?? fallback;
  if (value === undefined) throw new Error(`${name} is not set`);
  return value;
};

const DRIVER_URL = env("DRIVER_URL", "http://127.0.0.1:4444");
const APP_BINARY = env("APP_BINARY");
const EVIDENCE = env("EVIDENCE");
const XDOTOOL = env("XDOTOOL");
const WMCTRL = env("WMCTRL");
const MAIL_DIR = env("MAIL_DIR");
const EMAIL = env("EMAIL");
const DEVICE_NAME = env("DEVICE_NAME");
const HTTPS_PORT = env("HTTPS_PORT", "8443");
const ADMIN_FILE = env("ADMIN_FILE");
const REPO = env("REPO");
const APPS_DIR = env("APPS_DIR");
const APP_MARKER = env("APP_MARKER");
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

const ARROW_DOWN = "";
const TAB = "";

// ---- The two windows
//
// The app has two windows on one WebDriver session: "main" and "launcher"
// (the same bundle, the launcher with ?window=launcher). Commands go to the
// window whose handle was switched to last.

type Which = "main" | "launcher";
const handles: Partial<Record<Which, Handle>> = {};

async function switchTo(which: Which) {
  const known = handles[which];
  if (known) {
    await wd("POST", session("/window"), { handle: known });
    return;
  }
  const all = await wd<Handle[]>("GET", session("/window/handles"));
  for (const handle of all) {
    await wd("POST", session("/window"), { handle });
    const search = await run<string>("return window.location.search");
    const found: Which = search.includes("window=launcher")
      ? "launcher"
      : "main";
    handles[found] = handle;
  }
  const wanted = handles[which];
  if (!wanted)
    throw new Error(
      `no ${which} window among ${all.length} handle(s): ${JSON.stringify(handles)}`,
    );
  await wd("POST", session("/window"), { handle: wanted });
}

/** Is the launcher window mapped on the display (what the window system sees)? */
function launcherMapped(): boolean {
  const result = spawnSync(
    XDOTOOL,
    ["search", "--onlyvisible", "--name", "^Heem launcher$"],
    { env: { ...process.env, DISPLAY }, encoding: "utf8" },
  );
  return result.status === 0 && result.stdout.trim() !== "";
}

/** What the display holds, for a failure message. */
function displayWindows(): string {
  const result = spawnSync(
    "bash",
    [
      "-c",
      `for id in $("${XDOTOOL}" search --name ""); do echo "$id $("${XDOTOOL}" getwindowname $id) $("${XDOTOOL}" getwindowgeometry $id | tr '\\n' ' ')"; done`,
    ],
    { env: { ...process.env, DISPLAY }, encoding: "utf8" },
  );
  return result.stdout + result.stderr;
}

/** The name of the window that has the input focus on the display. */
function focusedWindowName(): string {
  const result = spawnSync(XDOTOOL, ["getwindowfocus", "getwindowname"], {
    env: { ...process.env, DISPLAY },
    encoding: "utf8",
  });
  return result.stdout.trim();
}

/** The page's own view: visible, and does it have the focus? */
async function pageState(which: Which) {
  await switchTo(which);
  return run<{ visibility: string; focus: boolean }>(
    `return { visibility: document.visibilityState, focus: document.hasFocus() };`,
  );
}

async function launcherIsHidden() {
  return (
    !launcherMapped() && (await pageState("launcher")).visibility !== "visible"
  );
}

/** The webview's own screenshot of one window (as the desktop screens proof does). */
async function shot(name: string, which: Which = "main") {
  await switchTo(which);
  const png = await wd<string>("GET", session("/screenshot"));
  writeFileSync(join(EVIDENCE, `${name}.png`), Buffer.from(png, "base64"));
}

/** The whole display (the launcher over the main window), with ffmpeg; best effort. */
function captureDisplay(name: string) {
  const result = spawnSync(
    "ffmpeg",
    [
      "-y",
      "-loglevel",
      "error",
      "-f",
      "x11grab",
      "-draw_mouse",
      "0",
      "-i",
      DISPLAY,
      "-frames:v",
      "1",
      join(EVIDENCE, `${name}.png`),
    ],
    { encoding: "utf8" },
  );
  console.log(
    `[display] ${name}: exit ${result.status} ${result.stderr.slice(0, 200)}`,
  );
}

// ---- Steps

const lines: string[] = [];
let failed = 0;
async function step(
  name: string,
  file: string,
  body: () => Promise<string | undefined>,
  window: Which = "launcher",
) {
  let line: string;
  try {
    const note = await body();
    line = `${name}: ok${note ? ` (${note})` : ""}`;
  } catch (error) {
    failed += 1;
    line = `${name}: failed (${String(error).replace(/\s+/g, " ").slice(0, 1500)})`;
  }
  try {
    if (file) await shot(file, window);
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
  const result = spawnSync(XDOTOOL, ["key", "ctrl+space"], {
    env: { ...process.env, DISPLAY },
    encoding: "utf8",
  });
  if (result.status !== 0)
    throw new Error(`xdotool key ctrl+space failed: ${result.stderr}`);
}

/** Press the key; the launcher window must be on show, with the search line focused. */
async function openLauncher(): Promise<string> {
  // The key is pressed again when the window does not show: the window is
  // made, and the key registered, only once the core has started.
  let attempts = 0;
  for (;;) {
    attempts += 1;
    await pressGlobalKey();
    try {
      await waitFor(
        "the launcher window to be mapped",
        async () => launcherMapped(),
        6,
      );
      break;
    } catch (error) {
      if (attempts >= 4)
        throw new Error(`${error} display: ${displayWindows()}`);
      console.log(
        `[launcher] attempt ${attempts}: not mapped; display: ${displayWindows()}`,
      );
    }
  }
  console.log(`[launcher] mapped after ${attempts} key press(es)`);
  await switchTo("launcher");
  await waitFor("the launcher's search line", searchLine, 15);
  await waitFor(
    "the search line to have the focus",
    () =>
      run<boolean>(
        `return document.activeElement === document.querySelector("[data-launcher-head] input");`,
      ),
    10,
  );
  const state = await pageState("launcher");
  if (state.visibility !== "visible")
    throw new Error(`the launcher page is ${state.visibility}`);
  return `mapped, visibility ${state.visibility}, page focus ${state.focus}, display focus "${focusedWindowName()}"`;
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

/** A plain PNG of one colour, square, made here so the proof needs no image file. */
function proofPng(size: number, [red, green, blue]: number[]): Buffer {
  const crcTable = Array.from({ length: 256 }, (_, n) => {
    let c = n;
    for (let k = 0; k < 8; k += 1) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    return c >>> 0;
  });
  const crc = (bytes: Buffer) => {
    let c = 0xffffffff;
    for (const byte of bytes)
      c = (crcTable[(c ^ byte) & 0xff] ?? 0) ^ (c >>> 8);
    return (c ^ 0xffffffff) >>> 0;
  };
  const chunk = (type: string, body: Buffer) => {
    const head = Buffer.alloc(4);
    head.writeUInt32BE(body.length);
    const typed = Buffer.concat([Buffer.from(type, "ascii"), body]);
    const tail = Buffer.alloc(4);
    tail.writeUInt32BE(crc(typed));
    return Buffer.concat([head, typed, tail]);
  };
  const header = Buffer.alloc(13);
  header.writeUInt32BE(size, 0);
  header.writeUInt32BE(size, 4);
  header[8] = 8; // bit depth
  header[9] = 2; // RGB
  const row = Buffer.concat([
    Buffer.from([0]),
    Buffer.from(Array.from({ length: size }, () => [red, green, blue]).flat()),
  ]);
  const pixels = Buffer.concat(Array.from({ length: size }, () => row));
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", header),
    chunk("IDAT", deflateSync(pixels)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

/**
 * The proof application's icon: a name in the icon theme (hicolor, in a folder
 * of XDG_DATA_DIRS). It is made before the app starts: the icon lookup reads
 * the icon folders once, when it is first used.
 */
function makeProofIcon() {
  const iconDir = join(APPS_DIR, "..", "icons", "hicolor");
  mkdirSync(join(iconDir, "48x48", "apps"), { recursive: true });
  writeFileSync(
    join(iconDir, "index.theme"),
    "[Icon Theme]\nName=Hicolor\nComment=proof\nDirectories=48x48/apps\n\n[48x48/apps]\nSize=48\nContext=Applications\nType=Threshold\n",
  );
  writeFileSync(
    join(iconDir, "48x48", "apps", "heem-proof-icon.png"),
    proofPng(48, [230, 90, 30]),
  );
}

async function main() {
  makeProofIcon();
  await startSession();
  await switchTo("main");
  await wd("POST", session("/window/rect"), {
    x: 0,
    y: 0,
    width: 1280,
    height: 800,
  });
  await sleep(2000);

  const setUp = async () => {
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
  };
  await step("set-up to the main screens", "00-setup", setUp, "main");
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
      const note = await openLauncher();
      const text = await launcherText();
      if (!text.includes("Settings"))
        throw new Error(
          `the home list has no Settings row: ${text.slice(0, 200)}`,
        );
      // The main window is not what is in front.
      const main = await pageState("main");
      if (main.focus) throw new Error("the main window still has the focus");
      if (focusedWindowName() !== "Heem launcher")
        throw new Error(
          `the display focus is on "${focusedWindowName()}", not the launcher`,
        );
      await switchTo("launcher");
      // Centred on the 1440x900 display (the panel-less work area).
      const rect = await wd<{
        x: number;
        y: number;
        width: number;
        height: number;
      }>("GET", session("/window/rect"));
      const wantX = (1440 - rect.width) / 2;
      const wantY = (900 - rect.height) / 2;
      if (Math.abs(rect.x - wantX) > 4 || Math.abs(rect.y - wantY) > 4)
        throw new Error(
          `the launcher is not centred: ${JSON.stringify(rect)}, wanted x ${wantX} y ${wantY}`,
        );
      captureDisplay("launcher-window");
      return `${note}; main page focus ${main.focus}; centred at ${rect.x},${rect.y} ${rect.width}x${rect.height}`;
    },
  );

  await step(
    "2 typing sett highlights Settings",
    "launcher-search",
    async () => {
      await switchTo("launcher");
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

  await step(
    "3 Enter shows the settings inside the launcher window",
    "launcher-ran",
    async () => {
      await switchTo("launcher");
      const narrow = await wd<{ width: number }>(
        "GET",
        session("/window/rect"),
      );
      await press([ENTER]);
      await waitFor(
        "the settings view in the launcher window",
        async () => (await bodyText()).includes("Density"),
        15,
      ).catch(async (error) => {
        throw new Error(
          `${error} body: ${JSON.stringify((await bodyText()).slice(0, 300))} html: ${(await run<string>("return document.body.innerHTML")).slice(-900)}`,
        );
      });
      await waitFor(
        "the launcher window to grow",
        async () =>
          (await wd<{ width: number }>("GET", session("/window/rect"))).width >
          narrow.width + 100,
        10,
      );
      await sleep(700);
      const wide = await wd<{
        x: number;
        y: number;
        width: number;
        height: number;
      }>("GET", session("/window/rect"));
      if (wide.width !== 930 || wide.height !== 460)
        throw new Error(
          `the settings window is not 930x460: ${JSON.stringify(wide)}`,
        );
      if (
        Math.abs(wide.x - (1440 - 930) / 2) > 4 ||
        Math.abs(wide.y - (900 - 460) / 2) > 4
      )
        throw new Error(
          `the settings window is not centred: ${JSON.stringify(wide)}`,
        );
      if (!launcherMapped()) throw new Error("the launcher window hid");
      const main = await pageState("main");
      if ((await bodyText()).includes("Density"))
        throw new Error("the main window shows the settings too");
      await switchTo("launcher");
      await sleep(500);
      captureDisplay("launcher-settings");
      return `settings in the launcher, window ${narrow.width} -> ${wide.width}x${wide.height}, main page focus ${main.focus}`;
    },
  );
  // Esc leaves the settings back to the list; the window shrinks again.
  await step("3b Esc leaves the settings back to the list", "", async () => {
    await switchTo("launcher");
    await press([ESCAPE]);
    await waitFor(
      "the settings to close and the list to show",
      async () =>
        !(await bodyText()).includes("Density") &&
        (await launcherText()).includes("Settings"),
      10,
    );
    await waitFor(
      "the launcher window to shrink",
      async () =>
        (await wd<{ width: number }>("GET", session("/window/rect"))).width <
        600,
      10,
    );
    await sleep(700);
    const back = await wd<{
      x: number;
      y: number;
      width: number;
      height: number;
    }>("GET", session("/window/rect"));
    if (back.width !== 440 || back.height !== 500)
      throw new Error(
        `the list window is not 440x500: ${JSON.stringify(back)}`,
      );
    if (
      Math.abs(back.x - (1440 - 440) / 2) > 4 ||
      Math.abs(back.y - (900 - 500) / 2) > 4
    )
      throw new Error(
        `the list window is not centred: ${JSON.stringify(back)}`,
      );
    if (!launcherMapped()) throw new Error("Esc hid the launcher window");
    return `list shown, window ${back.width}x${back.height} at ${back.x},${back.y}`;
  });
  await clearWords();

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
      await shot("launcher-timer", "launcher");
      // Enter on the timer row opens its sheet.
      for (let i = 0; i < 12; i += 1) {
        if (/proof timer/i.test((await highlightedRow()) ?? "")) break;
        await press([ARROW_DOWN]);
        await sleep(150);
      }
      if (!/proof timer/i.test((await highlightedRow()) ?? ""))
        throw new Error("could not highlight the Proof timer row");
      await press([ENTER]);
      await waitFor(
        "the timer sheet",
        async () => {
          const text = await bodyText();
          return text.includes("+1 minute") && /proof timer/i.test(text);
        },
        10,
      );
      await sleep(500);
      await shot("launcher-timer-sheet", "launcher");
      // Esc closes the sheet.
      await press([ESCAPE]);
      await waitFor(
        "the sheet to close",
        async () => !(await bodyText()).includes("+1 minute"),
        10,
      );
      return "row highlighted, sheet opened and closed";
    },
  );

  await step(
    "4b the All chip shows every area inside the launcher",
    "",
    async () => {
      await switchTo("launcher");
      await clearWords();
      const onAll = () =>
        run<boolean>(
          `return (document.activeElement?.textContent ?? "").trim() === "All";`,
        );
      for (let i = 0; i < 8 && !(await onAll()); i += 1) {
        await press([TAB]);
        await sleep(150);
      }
      if (!(await onAll())) throw new Error("Tab did not reach the All chip");
      await press([ENTER]);
      await waitFor(
        "the all-areas sheet",
        async () => {
          const text = await bodyText();
          return (
            text.includes("All areas") &&
            text.includes("Clipboard") &&
            text.includes("Settings")
          );
        },
        10,
      );
      const tile = () =>
        run<string>(
          `return document.activeElement?.getAttribute("data-tile") ?? "";`,
        );
      const first = await tile();
      if (!first) throw new Error("no tile has the focus in the sheet");
      await press([ARROW_DOWN]);
      await sleep(200);
      const second = await tile();
      if (!second || second === first)
        throw new Error(`the arrow did not move the focus (${first})`);
      await sleep(500);
      await shot("launcher-all-areas", "launcher");
      // Esc goes back to the launcher list; the window stays.
      await press([ESCAPE]);
      await waitFor(
        "the sheet to close",
        async () => !(await bodyText()).includes("All areas"),
        10,
      );
      if (!launcherMapped()) throw new Error("Esc hid the launcher window");
      return `sheet shown, focus ${first} -> ${second}, Esc back to the list`;
    },
  );

  await step(
    "7 an area opened from the launcher hides it and shows in the main window",
    "launcher-area",
    async () => {
      await switchTo("launcher");
      await clearWords();
      await press(["t", "i", "m", "e", "l", "i", "n", "e"]);
      await waitFor(
        "the highlighted row to be Timeline",
        async () => /Timeline/.test((await highlightedRow()) ?? ""),
        10,
      );
      await press([ENTER]);
      await waitFor("the launcher window to hide", launcherIsHidden, 10);
      await switchTo("main");
      await waitFor(
        "the Timeline area in the main window",
        () =>
          run<boolean>(
            `return [...document.querySelectorAll("[aria-current]")].some((el) => /timeline/i.test(el.textContent ?? "") || /timeline/i.test(el.getAttribute("aria-label") ?? ""));`,
          ),
        15,
      );
      await sleep(500);
      return "launcher hidden, Timeline open in main";
    },
    "main",
  );

  await step(
    "7b a closed main window comes back from the launcher, signed in",
    "",
    async () => {
      // Closed like the X button: the window system asks the window to close
      // (a WebDriver "close window" leaves the native window behind).
      const closed = spawnSync(WMCTRL, ["-F", "-c", "Heem"], {
        env: { ...process.env, DISPLAY },
        encoding: "utf8",
      });
      if (closed.status !== 0)
        throw new Error(`wmctrl -c failed: ${closed.stderr}`);
      delete handles.main;
      await waitFor(
        "the main window to be gone",
        async () =>
          (await wd<Handle[]>("GET", session("/window/handles"))).length === 1,
        10,
      );
      await openLauncher();
      await clearWords();
      await press(["t", "i", "m", "e", "l", "i", "n", "e"]);
      await waitFor(
        "the highlighted row to be Timeline",
        async () => /Timeline/.test((await highlightedRow()) ?? ""),
        10,
      );
      await press([ENTER]);
      await waitFor("the launcher window to hide", launcherIsHidden, 10);
      try {
        await waitFor(
          "a main window again",
          async () =>
            (await wd<Handle[]>("GET", session("/window/handles"))).length ===
            2,
          20,
        );
      } catch (error) {
        throw new Error(`${error} display: ${displayWindows()}`);
      }
      await switchTo("main");
      await waitFor(
        "the Timeline area in the rebuilt main window",
        () =>
          run<boolean>(
            `return [...document.querySelectorAll("[aria-current]")].some((el) => /timeline/i.test(el.textContent ?? "") || /timeline/i.test(el.getAttribute("aria-label") ?? ""));`,
          ),
        15,
      );
      await sleep(1500);
      const text = await bodyText();
      if (/cannot reach home|home cannot be reached/i.test(text))
        throw new Error("the rebuilt main window says home cannot be reached");
      await shot("launcher-main-rebuilt", "main");
      // The session is live: Chat takes a message (its field is off while
      // home cannot be reached).
      await click("Chat");
      try {
        await field(`Message ${ASSISTANT}`, 15);
      } catch (error) {
        const labels = await run<string[]>(
          `return [...document.querySelectorAll("input,textarea")].map((el) => el.getAttribute("aria-label") + "|" + el.placeholder + "|" + el.disabled);`,
        );
        throw new Error(`${error} inputs: ${JSON.stringify(labels)}`);
      }
      return "main rebuilt on Timeline, signed in (Chat field live)";
    },
    "main",
  );

  await step("6 Esc hides the launcher window", "", async () => {
    await openLauncher();
    await clearWords();
    await switchTo("launcher");
    await press([ESCAPE]);
    await waitFor("the launcher window to hide", launcherIsHidden, 10);
    const state = await pageState("launcher");
    return `unmapped, page visibility ${state.visibility}`;
  });

  await step(
    "5 a notification shows in the notification centre",
    "launcher-notification",
    async () => {
      // Wait until the server has read the routing rule (once a minute).
      await sleep(Math.max(0, routeStart + 65_000 - Date.now()));
      await switchTo("main");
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

  await step(
    "7 the notification delivered before a restart is still listed",
    "launcher-notification-after-restart",
    async () => {
      // Stop the app (the session end closes it), then start it again on the
      // same data folder: still paired, the same server running.
      await wd("DELETE", session(""));
      sessionId = "";
      handles.main = undefined;
      handles.launcher = undefined;
      await waitFor(
        "the launcher window to be gone",
        async () => !launcherMapped(),
        15,
      );
      await sleep(2000);
      await startSession();
      await switchTo("main");
      await waitText(`Talk to ${ASSISTANT}`, 60);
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
        "the notification in the centre after the restart",
        async () => (await launcherText()).includes(NOTIFICATION_TITLE),
        30,
      );
      return undefined;
    },
  );

  // ---- Applications: an installed application is found by name and started;
  // one removed afterwards is gone. The app reads the desktop entries of
  // XDG_DATA_DIRS, which scripts/launcher-proof.sh points at APPS_DIR.
  const entryFile = join(APPS_DIR, "heem-proof-app.desktop");
  const proofRows = async () => {
    await switchTo("launcher");
    await clearWords();
    await press(["H", "e", "e", "m", " ", "P", "r", "o", "o", "f"]);
    await sleep(1000);
  };
  /** Esc until the launcher window is hidden: the index is read when it opens. */
  const closeLauncher = async () => {
    await switchTo("launcher");
    for (let i = 0; i < 4 && launcherMapped(); i += 1) {
      await press([ESCAPE]);
      await sleep(500);
    }
    await waitFor("the launcher window to hide", launcherIsHidden, 10);
  };

  /** The list before anything is typed, with the launcher freshly opened. */
  const rowsBeforeTyping = async () => {
    await closeLauncher();
    await openLauncher();
    await switchTo("launcher");
    await clearWords();
    await sleep(1500);
    return launcherText();
  };
  /** The own icon of the proof application's row: what the image is and whether it loaded. */
  const proofRowIcon = () =>
    run<{ src: string; loaded: boolean } | null>(
      `for (const img of document.querySelectorAll("[data-launcher-results] img")) {
         let row = img.parentElement;
         for (let i = 0; i < 5 && row && !row.innerText.includes("Heem Proof App"); i += 1) row = row.parentElement;
         if (row && row.innerText.includes("Heem Proof App"))
           return { src: img.src.slice(0, 40), loaded: img.complete && img.naturalWidth > 0 };
       }
       return null;`,
    );
  const iconIsShown = async () => {
    const icon = await waitFor(
      "the proof application's own icon in its row, loaded (natural width above 0)",
      async () => {
        const found = await proofRowIcon();
        return found?.loaded ? found : null;
      },
      15,
    );
    if (!icon.src.startsWith("data:image/png;base64,") || !icon.loaded)
      throw new Error(
        `the icon is not a loaded image: ${JSON.stringify(icon)}`,
      );
    return "own icon shown as a loaded image";
  };

  await step(
    "8a an application not yet started is not listed before typing",
    "launcher-application-unused",
    async () => {
      rmSync(APP_MARKER, { force: true });
      // touch is called directly (no shell). The path is quoted as one
      // argument (Exec quoting escapes " ` $ \ and %), then escaped as a
      // desktop entry string (a backslash is doubled).
      const quoted = APP_MARKER.replace(/[\\"`$]/g, "\\$&").replace(/%/g, "%%");
      const exec = `touch "${quoted}"`.replace(/\\/g, "\\\\");
      writeFileSync(
        entryFile,
        `[Desktop Entry]\nType=Application\nName=Heem Proof App\nIcon=heem-proof-icon\nExec=${exec}\n`,
      );
      const text = await rowsBeforeTyping();
      if (/Heem Proof App/.test(text))
        throw new Error(`listed before it was ever started: ${text}`);
      return `rows before typing: ${JSON.stringify(text.slice(0, 80))}`;
    },
  );

  await step(
    "8 an installed application is found by its name, with its own icon",
    "launcher-application-found",
    async () => {
      await switchTo("launcher");
      await proofRows();
      await waitFor(
        "the top row to be Heem Proof App",
        async () =>
          /^Heem Proof App/.test(((await highlightedRow()) ?? "").trim()),
        15,
      ).catch(async (error) => {
        throw new Error(
          `${error} rows: ${JSON.stringify(await launcherText())}`,
        );
      });
      const icon = await iconIsShown();
      return `top row "${((await highlightedRow()) ?? "").trim().split("\n")[0]}", ${icon}`;
    },
  );

  await step(
    "9 Enter starts the application",
    "launcher-application-started",
    async () => {
      await switchTo("launcher");
      await press([ENTER]);
      await waitFor(
        "the application to have started (its marker file)",
        async () => existsSync(APP_MARKER),
        10,
      );
      return "the marker file appeared";
    },
  );

  await step(
    "9b once started from the launcher it is listed before typing, with its icon",
    "launcher-application-listed",
    async () => {
      const text = await rowsBeforeTyping();
      if (!/Heem Proof App/.test(text))
        throw new Error(`not listed after being started: ${text}`);
      const icon = await iconIsShown();
      return `listed before typing, ${icon}`;
    },
  );

  await step(
    "10 a removed application is no longer found",
    "launcher-application-removed",
    async () => {
      rmSync(entryFile, { force: true });
      await closeLauncher();
      await openLauncher();
      await proofRows();
      const text = await launcherText();
      if (/Heem Proof App/.test(text))
        throw new Error(`the removed application is still listed: ${text}`);
      return `rows after removal: ${JSON.stringify(text.slice(0, 120))}`;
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
