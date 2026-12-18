/// <reference types="node" />
// Drives the real desktop app (debug build, real core) for the device-control
// proof, with no person. Run by scripts/device-control-proof.sh. A minimal W3C
// WebDriver client over fetch, talking to tauri-driver (as launcher-drive.ts).
//
// 1. The app is paired through its screens, then a typed turn "open the
//    settings" is sent from the app's own chat. The stub AI answers it with a
//    call of the tool open_device_settings. The proof asserts the app's Settings
//    view opens, and that a second paired device, listening at the same time,
//    receives no device_control.command.
// 2. When TARGET_APP (the xeyes binary) is set and the app announced
//    window_control (a window manager that speaks EWMH runs on the display), the
//    four window actions are asked for by typed turns, against an xeyes window
//    of another application, and checked
//    on the display with xdotool and wmctrl.
//
// Environment: DRIVER_URL, APP_BINARY, EVIDENCE, XDOTOOL, WMCTRL, TOOL_LIBS,
// TARGET_APP (optional), MAIL_DIR, EMAIL, DEVICE_NAME, HTTPS_PORT, ADMIN_FILE,
// REPO, DB.
import { spawn, spawnSync } from "node:child_process";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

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
const TOOL_LIBS = env("TOOL_LIBS", "");
const TARGET_APP = env("TARGET_APP", "");
const STUB_LOG = env("STUB_LOG", "");
const MAIL_DIR = env("MAIL_DIR");
const EMAIL = env("EMAIL");
const DEVICE_NAME = env("DEVICE_NAME");
const HTTPS_PORT = env("HTTPS_PORT", "8443");
const ADMIN_FILE = env("ADMIN_FILE");
const REPO = env("REPO");
const ASSISTANT = env("ASSISTANT_NAME", "Heem");
const DISPLAY = env("DISPLAY");
const TARGET_TITLE = "heemproof-target";

const ELEMENT = "element-6066-11e4-a52e-4f735466cecf";
const ENTER = "";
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

async function mainWindow() {
  // The app may also hold the launcher window (the same bundle, with
  // ?window=launcher); the main window is the other one.
  for (const handle of await wd<Handle[]>("GET", session("/window/handles"))) {
    await wd("POST", session("/window"), { handle });
    const search = await run<string>("return window.location.search");
    if (!search.includes("window=launcher")) return;
  }
  throw new Error("no main window");
}

async function shot(name: string) {
  const png = await wd<string>("GET", session("/screenshot"));
  writeFileSync(join(EVIDENCE, `${name}.png`), Buffer.from(png, "base64"));
}

/** The whole display, with ffmpeg; best effort. */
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
  console.log(`[display] ${name}: exit ${result.status}`);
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
    line = `${name}: failed (${String(error).replace(/\s+/g, " ").slice(0, 1500)})`;
    if (TARGET_APP) {
      console.log(`[x] diagnostics: ${targetDiagnostics()}`);
      captureDisplay(`${file}-failed-display`);
    }
  }
  try {
    if (file) await shot(file);
  } catch (error) {
    line += ` [no screenshot: ${String(error).slice(0, 80)}]`;
  }
  lines.push(line);
  console.log(`[step] ${line} -> ${file}.png`);
}

function runBun(
  args: string[],
  output: string,
  onOutput?: (text: string) => void,
): Promise<number> {
  return new Promise((resolve) => {
    const child = spawn("bun", args, { cwd: REPO });
    const chunks: Buffer[] = [];
    child.stdout.on("data", (chunk) => {
      chunks.push(chunk);
      onOutput?.(Buffer.concat(chunks).toString());
    });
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

// ---- The display (window system), for the window actions

function x(tool: string, args: string[]): string {
  const result = spawnSync(tool, args, {
    env: { ...process.env, DISPLAY, LD_LIBRARY_PATH: TOOL_LIBS },
    encoding: "utf8",
  });
  return `${result.stdout}${result.stderr}`.trim();
}
const windowList = () => x(WMCTRL, ["-lG"]);
const targetLine = () =>
  windowList()
    .split("\n")
    .find((line) => line.includes(TARGET_TITLE));
const targetVisible = () =>
  x(XDOTOOL, ["search", "--onlyvisible", "--name", TARGET_TITLE]) !== "";
/** The state of the target window as X11 sees it, for a failed step. */
function targetDiagnostics(): string {
  const id = targetLine()?.split(/\s+/)[0];
  if (!id) return "target window not listed";
  return [
    x("xprop", ["-id", id, "WM_STATE", "_NET_WM_STATE", "_NET_WM_DESKTOP"]),
    `visible: ${x(XDOTOOL, ["search", "--onlyvisible", "--name", TARGET_TITLE])}`,
    `all: ${x(XDOTOOL, ["search", "--name", TARGET_TITLE])}`,
    `list: ${windowList()}`,
  ].join(" | ");
}
/** The window on top of the window manager's stacking order (obxprop is openbox's). */
function stackingTop(): number | undefined {
  const line = x(join(dirname(WMCTRL), "obxprop"), ["--root"])
    .split("\n")
    .find((row) => row.startsWith("_NET_CLIENT_LIST_STACKING"));
  // The ids are decimal: "_NET_CLIENT_LIST_STACKING(WINDOW) = 4194314, 12582922".
  const ids = line?.split("=")[1]?.match(/\d+/g) ?? [];
  const last = ids[ids.length - 1];
  return last ? Number.parseInt(last, 10) : undefined;
}

// ---- Main

const secondDeviceOutput = join(EVIDENCE, "second-device-commands.txt");

async function typed(text: string) {
  await mainWindow();
  await click("Chat");
  await typeInto(`Message ${ASSISTANT}`, `${text}${ENTER}`);
}

async function main() {
  await startSession();
  await mainWindow();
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

  await step(
    "1 the assistant opens the settings of the device spoken to",
    "settings-opened",
    async () => {
      // The second device listens while the typed turn runs.
      // It prints a ready line once it is paired and welcomed: wait for that.
      let secondDeviceReady = false;
      const second = runBun(
        [
          "scripts/proof-second-device.ts",
          HTTPS_PORT,
          ADMIN_FILE,
          "commands",
          "40",
        ],
        secondDeviceOutput,
        (text) => {
          if (text.includes("listening for commands")) secondDeviceReady = true;
        },
      );
      await waitFor(
        "the second device paired and connected",
        async () => secondDeviceReady,
        40,
      );
      await mainWindow();
      await click("Chat");
      // The Settings view is told apart by its search line and its sections.
      const inSettings = async () =>
        (await firstOf(
          "xpath",
          "//input[@aria-label='Search settings' or @placeholder='Search settings']",
        )) !== null && (await bodyText()).includes("Voice");
      if (await inSettings())
        throw new Error("the settings were already open before the request");
      await typeInto(`Message ${ASSISTANT}`, `open the settings${ENTER}`);
      await waitFor(
        "the Settings view (its search line and sections) in the app",
        inSettings,
        40,
      );
      captureDisplay("settings-opened-display");
      await shot("settings-opened");
      const code = await second;
      const output = readFileSync(secondDeviceOutput, "utf8");
      if (code !== 0) throw new Error(`the second device failed: ${output}`);
      if (!output.includes("listening for commands"))
        throw new Error(`the second device did not listen: ${output}`);
      const received = output.match(/commands received: (\d+)/)?.[1];
      if (received !== "0")
        throw new Error(`the second device received ${received}: ${output}`);
      return "Settings shown in the app; second device received 0 commands";
    },
  );

  if (!TARGET_APP) {
    lines.push("2 window actions: not run (no TARGET_APP)");
  } else {
    await windowActions();
  }
  writeFileSync(join(EVIDENCE, "drive-steps.txt"), `${lines.join("\n")}\n`);
}

async function windowActions() {
  // The connection that paired the app carries the capabilities the pairing
  // sent (window_control false); a restart makes the app say its own in the
  // hello, as a later start of the app does.
  await wd("DELETE", session(""));
  sessionId = "";
  await sleep(3000);
  await startSession();
  await mainWindow();
  await waitText(`Talk to ${ASSISTANT}`, 60);
  await sleep(3000);

  // The window of another application: xeyes, an X11 client that needs no terminal.
  const target = spawn(
    TARGET_APP,
    ["-title", TARGET_TITLE, "-geometry", "400x300+100+100"],
    {
      env: { ...process.env, DISPLAY, LD_LIBRARY_PATH: TOOL_LIBS },
      stdio: ["ignore", "inherit", "inherit"],
    },
  );
  target.on("exit", (code) => console.log(`[x] target exited with ${code}`));
  await waitFor(
    "the target window",
    async () => targetLine() !== undefined,
    15,
  ).catch((error) => {
    throw new Error(`${error} windows: ${windowList()}`);
  });
  console.log(`[x] windows:\n${windowList()}`);

  // The stub AI logs the result of each tool call it is given back. A window
  // action must end in the outcome "done": the device saw the new state.
  const toolResults = () =>
    readFileSync(STUB_LOG, "utf8")
      .split("\n")
      .filter((line) => line.includes("tool result="));
  const doneResults = () =>
    toolResults().filter((line) => /outcome\\*":\\*"done/.test(line)).length;
  const asks = async (action: string) => {
    const before = doneResults();
    await typed(`window ${action} xeyes`);
    await waitFor(
      `the outcome done of ${action}`,
      async () => doneResults() > before,
      30,
    ).catch((error) => {
      throw new Error(`${error} last tool result: ${toolResults().at(-1)}`);
    });
  };

  await step("3 bring_forward", "window-bring-forward", async () => {
    // Make the app the active, top window first, so the target has to be
    // raised. xeyes does not take the keyboard focus (it asks for none), so
    // "in front" is read from the window manager's stacking order, top last.
    x(WMCTRL, ["-a", "Heem"]);
    await sleep(500);
    const targetId = Number.parseInt(targetLine()?.split(/\s+/)[0] ?? "", 16);
    const before = stackingTop();
    if (before === targetId)
      throw new Error("the target is on top before the request");
    await asks("bring_forward");
    await waitFor(
      "the target to be the top window",
      async () => stackingTop() === targetId,
      30,
    ).catch((error) => {
      throw new Error(
        `${error} top before 0x${before?.toString(16)}, now 0x${stackingTop()?.toString(16)}, target 0x${targetId.toString(16)}`,
      );
    });
    captureDisplay("window-bring-forward-display");
    return `top window before: 0x${before?.toString(16)} (the app), after: 0x${targetId.toString(16)} (the target)`;
  });

  await step("4 minimize", "window-minimize", async () => {
    x(WMCTRL, ["-a", "Heem"]);
    await sleep(500);
    if (!targetVisible()) throw new Error("the xterm is not visible to begin");
    await asks("minimize");
    await waitFor("the xterm to be hidden", async () => !targetVisible(), 30);
    captureDisplay("window-minimize-display");
    return `window list: ${targetLine()}`;
  });

  await step("5 maximize", "window-maximize", async () => {
    // A minimized window is brought back first (bring_forward), then maximized.
    await asks("bring_forward");
    await waitFor("the xterm to be shown", async () => targetVisible(), 30);
    const small = targetLine();
    await asks("maximize");
    await waitFor(
      "the xterm to be large",
      async () => {
        const parts = targetLine()?.split(/\s+/) ?? [];
        return Number(parts[4]) >= 1300 && Number(parts[5]) >= 800;
      },
      30,
    );
    captureDisplay("window-maximize-display");
    return `before: ${small}; after: ${targetLine()}`;
  });

  await step("6 close", "window-close", async () => {
    await asks("close");
    await waitFor(
      "the target window to be gone",
      async () => targetLine() === undefined,
      30,
    ).catch((error) => {
      throw new Error(`${error} windows: ${windowList()}`);
    });
    captureDisplay("window-close-display");
    return `xterm exited: ${target.exitCode !== null || target.killed}`;
  });
  target.kill();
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
