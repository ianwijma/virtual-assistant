/// <reference types="node" />
// The proof of "Reset and sign out" on the real desktop app (debug build, real
// core, real heem-server), with no person. Run by
// scripts/desktop-screens-proof.sh with DRIVE=1 SCENARIO=reset.
//
// A restart ends the WebDriver session: the new process is not the driver's
// child. So its picture is taken from the virtual display, its process id is
// found in /proc, and the next step opens a fresh session on the same data.
// A second app is started on a session bus of its own (dbus-run-session) for
// the data folder's lock. The machine needs ss, ffmpeg and dbus-run-session.
//
//   DRIVER_URL, APP_BINARY, EVIDENCE, MAIL_DIR, EMAIL, HTTPS_PORT, ADMIN_FILE,
//   REPO, DB, DATA, LOG, SERVER_PID_FILE   as for lists-timers-drive.ts
//   APP_HOME   the XDG_DATA_HOME tauri-driver gives the app
//
// The result lines are written to EVIDENCE/drive-clauses.txt.
import { Database } from "bun:sqlite";
import { spawn, spawnSync } from "node:child_process";
import {
  closeSync,
  existsSync,
  mkdirSync,
  openSync,
  readdirSync,
  readFileSync,
  readlinkSync,
  realpathSync,
  statSync,
  unlinkSync,
  writeFileSync,
} from "node:fs";
import net from "node:net";
import { join } from "node:path";

const env = (name: string): string => {
  const value = process.env[name];
  if (value === undefined) throw new Error(`${name} is not set`);
  return value;
};

const DRIVER_URL = env("DRIVER_URL");
const APP_BINARY = realpathSync(env("APP_BINARY"));
const EVIDENCE = env("EVIDENCE");
const MAIL_DIR = env("MAIL_DIR");
const EMAIL = env("EMAIL");
const HTTPS_PORT = env("HTTPS_PORT");
const ADMIN_FILE = env("ADMIN_FILE");
const REPO = env("REPO");
const DB = env("DB");
const DATA = env("DATA");
const LOG = env("LOG");
const SERVER_PID_FILE = env("SERVER_PID_FILE");
const APP_HOME = env("APP_HOME");
const APP_DIR = join(APP_HOME, "app.heem.client");
const DEVICE_DB = join(APP_DIR, "device.sqlite");
const FOLDERS = [
  "figures",
  "person_photos",
  "wallpapers",
  "clipboard_contents",
];
const KEPT_TABLES = [
  "listening_setting",
  "push_to_talk_shortcuts",
  "chosen_microphones",
];

const ELEMENT = "element-6066-11e4-a52e-4f735466cecf";
const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

function check(condition: unknown, what: string): asserts condition {
  if (!condition) throw new Error(what);
}

async function waitFor<T>(
  what: string,
  probe: () => T | Promise<T>,
  seconds = 30,
): Promise<NonNullable<Exclude<T, false>>> {
  const end = Date.now() + seconds * 1000;
  let last = "";
  while (Date.now() < end) {
    try {
      const found = await probe();
      if (found) return found as NonNullable<Exclude<T, false>>;
    } catch (error) {
      last = String(error);
    }
    await sleep(300);
  }
  throw new Error(`timed out waiting for ${what} ${last}`.trim());
}

// ---- Processes of the app

/** The app's own processes on this run's data folder (not the web view's). */
function appPids(): number[] {
  return readdirSync("/proc")
    .filter((name) => /^\d+$/.test(name))
    .filter((pid) => {
      try {
        return (
          readlinkSync(`/proc/${pid}/exe`) === APP_BINARY &&
          readFileSync(`/proc/${pid}/environ`, "utf8")
            .split("\0")
            .includes(`XDG_DATA_HOME=${currentHome}`)
        );
      } catch {
        return false;
      }
    })
    .map(Number);
}

let currentHome = APP_HOME;

const alive = (pid: number) => {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
};

async function killApps() {
  for (const pid of appPids()) process.kill(pid, "SIGTERM");
  for (let i = 0; i < 50 && appPids().length; i++) await sleep(100);
  for (const pid of appPids()) process.kill(pid, "SIGKILL");
  await waitFor("the app to be gone", () => appPids().length === 0, 10);
}

/** Does this process hold the device database open? */
function holdsDatabase(pid: number): boolean {
  return readdirSync(`/proc/${pid}/fd`).some((fd) => {
    try {
      return readlinkSync(`/proc/${pid}/fd/${fd}`).startsWith(DEVICE_DB);
    } catch {
      return false;
    }
  });
}

/** Has this process a connection to the server? */
function connected(pid: number): boolean {
  const result = spawnSync("ss", ["-tnpH", "state", "established"], {
    encoding: "utf8",
  });
  check(result.status === 0, `ss failed: ${result.stderr}`);
  return result.stdout
    .split("\n")
    .some(
      (line) =>
        line.includes(`:${HTTPS_PORT} `) && line.includes(`pid=${pid},`),
    );
}

/** Start the app with no driver, optionally on a session bus of its own. */
function startDirect(home: string, ownBus = false) {
  const log = openSync(join(LOG, "app-direct.log"), "a");
  const command = ownBus ? "dbus-run-session" : APP_BINARY;
  const child = spawn(command, ownBus ? ["--", APP_BINARY] : [], {
    env: { ...process.env, XDG_DATA_HOME: home },
    stdio: ["ignore", log, log],
    detached: true,
  });
  child.unref();
  closeSync(log);
}

// ---- Pictures

/** A picture of the virtual display. */
function grab(name: string): string {
  const file = join(EVIDENCE, `${name}.png`);
  const result = spawnSync("ffmpeg", [
    ...["-loglevel", "error", "-y", "-f", "x11grab", "-draw_mouse", "0"],
    ...["-i", env("DISPLAY"), "-frames:v", "1", file],
  ]);
  check(result.status === 0, `ffmpeg grab failed: ${result.stderr}`);
  return file;
}

/** How alike the app's default window (960x640) is in two pictures, in dB. */
function likeness(one: string, two: string): number {
  const result = spawnSync(
    "ffmpeg",
    [
      ...["-hide_banner", "-i", one, "-i", two, "-lavfi"],
      "[0]crop=960:640:0:0[a];[1]crop=960:640:0:0[b];[a][b]psnr",
      ...["-f", "null", "-"],
    ],
    { encoding: "utf8" },
  );
  const average = result.stderr.match(/average:(inf|[\d.]+)/)?.[1];
  check(average, `no psnr: ${result.stderr.slice(-300)}`);
  return average === "inf" ? 99 : Number(average);
}

// A picture is "the first-run screen" when it is this close to the reference.
const SAME_SCREEN_DB = 30;
let reference = "";

/** The range of brightness in the app's window: small while it is blank. */
function contrast(file: string): number {
  const result = spawnSync(
    "ffmpeg",
    [
      ...["-hide_banner", "-i", file, "-vf"],
      "crop=960:640:0:0,signalstats,metadata=print",
      ...["-f", "null", "-"],
    ],
    { encoding: "utf8" },
  );
  const value = (key: string) =>
    Number(result.stderr.match(new RegExp(`${key}=([\\d.]+)`))?.[1]);
  return value("YMAX") - value("YMIN");
}

/** A picture of the window once it has drawn and stands still. */
async function painted(name: string): Promise<string> {
  const earlier = join(EVIDENCE, `${name}.png`);
  return waitFor(
    "a painted window that stands still",
    async () => {
      grab(`${name}-before`);
      await sleep(3000);
      grab(name);
      const before = join(EVIDENCE, `${name}-before.png`);
      return contrast(earlier) > 80 && likeness(before, earlier) > 40
        ? earlier
        : null;
    },
    90,
  );
}

/** The restarted app's own window shows first run, by comparison. */
async function showsFirstRun(name: string): Promise<string> {
  let score = 0;
  let file = "";
  await sleep(3000);
  await waitFor(
    "the restarted window to look like first run",
    () => {
      file = grab(name);
      score = likeness(file, reference);
      return score >= SAME_SCREEN_DB;
    },
    30,
  ).catch((error) => {
    throw new Error(`${error.message} (psnr ${score} dB, ${file})`);
  });
  return `psnr ${score.toFixed(1)} dB against first run`;
}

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
    signal: AbortSignal.timeout(60_000),
  });
  const text = await response.text();
  const json = text ? JSON.parse(text) : {};
  if (!response.ok) {
    throw new Error(
      `${method} ${path}: ${response.status} ${json.value?.message ?? text}`.slice(
        0,
        400,
      ),
    );
  }
  return json.value as T;
}

const session = (path: string) => `/session/${sessionId}${path}`;

async function closeSession() {
  if (sessionId) await wd("DELETE", session("")).catch(() => {});
  sessionId = "";
  await killApps();
}

/** A fresh app under the driver, on the same data folder. */
async function openApp() {
  await closeSession();
  const value = await wd<{ sessionId: string }>("POST", "/session", {
    capabilities: {
      alwaysMatch: {
        browserName: "wry",
        "tauri:options": { application: APP_BINARY },
      },
    },
  });
  sessionId = value.sessionId;
  await wd("POST", session("/window/rect"), {
    x: 0,
    y: 0,
    width: 1280,
    height: 800,
  });
  await sleep(2000);
}

/** The one app process. */
async function appPid(): Promise<number> {
  const pids = await waitFor("one app process", () => {
    const found = appPids();
    return found.length === 1 ? found : null;
  });
  return pids[0];
}

const run = <T>(script: string, ...args: unknown[]) =>
  wd<T>("POST", session("/execute/sync"), { script, args });
const bodyText = () => run<string>("return document.body.innerText");

async function first(xpath: string): Promise<string | null> {
  const found = await wd<Record<string, string>[]>(
    "POST",
    session("/elements"),
    { using: "xpath", value: xpath },
  );
  for (const element of found) {
    const handle = element[ELEMENT];
    if (
      await wd<boolean>("GET", session(`/element/${handle}/displayed`)).catch(
        () => false,
      )
    )
      return handle;
  }
  return null;
}

const element = (xpath: string, seconds = 30) =>
  waitFor(xpath, () => first(xpath), seconds);

const clickable = (text: string) =>
  `(//button|//a|//*[@role='button' or @role='tab' or @role='radio'])` +
  `[normalize-space(.)='${text}' or @aria-label='${text}' or .//*[normalize-space(text())='${text}']]`;

const press = (handle: string) =>
  wd("POST", session(`/element/${handle}/click`), {});
const click = async (text: string, seconds = 30) =>
  press(await element(clickable(text), seconds));

const fieldXpath = (label: string) =>
  `//input[@aria-label='${label}' or @placeholder='${label}']` +
  `|//label[normalize-space(.)='${label}']/following::input[1]`;

async function typeInto(label: string, text: string) {
  const handle = await element(fieldXpath(label));
  await press(handle);
  await wd("POST", session(`/element/${handle}/value`), { text });
}

const waitText = (text: string, seconds = 30) =>
  waitFor(
    `the text "${text}"`,
    async () => (await bodyText()).includes(text),
    seconds,
  );

async function screenshot(name: string): Promise<string> {
  const file = join(EVIDENCE, `${name}.png`);
  const png = await wd<string>("GET", session("/screenshot"));
  writeFileSync(file, Buffer.from(png, "base64"));
  return file;
}

// ---- The server

const serverRows = (sql: string, ...values: string[]) => {
  const db = new Database(DB, { readonly: true });
  try {
    return db.query(sql).all(...values) as Record<string, unknown>[];
  } finally {
    db.close();
  }
};

/** The server's one row of this device: null while not revoked. */
function revokedAt(name: string): number | null {
  const rows = serverRows(
    "select revoked_at from devices where device_name = ?",
    name,
  );
  check(rows.length === 1, `${rows.length} device rows named ${name}`);
  return rows[0].revoked_at as number | null;
}

const serverUp = () =>
  new Promise<boolean>((resolve) => {
    const socket = net.connect(Number(HTTPS_PORT), "127.0.0.1");
    socket.on("connect", () => {
      socket.destroy();
      resolve(true);
    });
    socket.on("error", () => resolve(false));
  });

/**
 * The server's process id from its file, only when it names this run's server:
 * anything else is an error, so nothing is signalled (0 would be the group).
 */
function serverPid(): number {
  const text = readFileSync(SERVER_PID_FILE, "utf8").trim();
  check(/^[1-9]\d*$/.test(text), `no process id in the server file: "${text}"`);
  check(
    readlinkSync(`/proc/${text}/exe`) ===
      realpathSync(join(REPO, "target/debug/heem-server")),
    `process ${text} is not this run's heem-server`,
  );
  check(
    readFileSync(`/proc/${text}/cmdline`, "utf8").split("\0").includes(DATA),
    `process ${text} does not run on this run's data folder`,
  );
  return Number(text);
}

async function stopServer() {
  const pid = serverPid();
  process.kill(pid, "SIGTERM");
  for (let i = 0; i < 100 && alive(pid); i++) await sleep(100);
  if (alive(pid)) process.kill(pid, "SIGKILL");
  await waitFor("the server to be down", async () => !(await serverUp()), 30);
}

async function startServer() {
  if (await serverUp()) return;
  const log = openSync(join(LOG, "server.log"), "a");
  const child = spawn(
    join(REPO, "target/debug/heem-server"),
    ["--data-dir", DATA, "--https-port", HTTPS_PORT, "--http-port", "8080"],
    {
      cwd: REPO,
      detached: true,
      stdio: ["ignore", log, log],
      env: { ...process.env, RUST_LOG: "info" },
    },
  );
  child.unref();
  closeSync(log);
  writeFileSync(SERVER_PID_FILE, String(child.pid));
  await waitFor("the server to be up", serverUp, 60);
}

/** A connection of the drive's own, signed in with a device's credential. */
async function signedInSocket(deviceCredential: string) {
  const socket = new WebSocket(`wss://localhost:${HTTPS_PORT}/connection`, {
    tls: { rejectUnauthorized: false },
  } as unknown as string[]);
  const inbox: {
    type: string;
    re?: number;
    body: Record<string, unknown>;
  }[] = [];
  socket.onmessage = (event) => inbox.push(JSON.parse(String(event.data)));
  await waitFor("the drive's socket", () => socket.readyState === 1);
  let id = 0;
  const ask = async (type: string, body: unknown, answer: string) => {
    const sent = ++id;
    socket.send(JSON.stringify({ type, id: sent, body }));
    const reply = await waitFor(`the answer to ${type}`, () =>
      inbox.find((message) => message.re === sent),
    );
    check(reply.type === answer, `${type}: got ${reply.type}`);
    return reply.body;
  };
  const welcome = await ask(
    "session.hello",
    {
      version: { major: 1, minor: 0 },
      app_version: "proof",
      credential: deviceCredential,
      capabilities: {},
    },
    "session.welcome",
  );
  return { ask, welcome, close: () => socket.close() };
}

const adminSocket = () =>
  signedInSocket(JSON.parse(readFileSync(ADMIN_FILE, "utf8")).credential);

/** The admin device approves the waiting household device. */
async function approve(name: string) {
  const { ask, close } = await adminSocket();
  const device = await waitFor("the waiting device", async () => {
    const list = await ask("devices.list_waiting", {}, "devices.waiting_list");
    return (list.devices as { device: string; name: string }[]).find(
      (waiting) => waiting.name === name,
    )?.device;
  });
  await ask("devices.approve", { device }, "devices.done");
  close();
}

// ---- The device's data folder

function deviceQuery(sql: string): Record<string, unknown>[] {
  const db = new Database(DEVICE_DB);
  try {
    return db.query(sql).all() as Record<string, unknown>[];
  } finally {
    db.close();
  }
}

const credential = () => {
  const [row] = deviceQuery("select credential from kept_sign_in");
  check(row, "there is no kept sign-in");
  return String(row.credential);
};
const keptRows = () =>
  JSON.stringify(
    KEPT_TABLES.map((table) => deviceQuery(`select * from ${table}`)),
  );
/** What a kept sign-in consists of, to see that nothing touched it. */
const signInNow = () =>
  JSON.stringify([
    credential(),
    readFileSync(join(APP_DIR, "server.json"), "utf8"),
    existsSync(join(APP_DIR, "page_storage_token")) &&
      readFileSync(join(APP_DIR, "page_storage_token"), "utf8"),
  ]);

/** A file in each of the four folders, so "cleared" means something. */
function plantSentinels() {
  for (const folder of FOLDERS) {
    mkdirSync(join(APP_DIR, folder), { recursive: true });
    writeFileSync(join(APP_DIR, folder, "proof-sentinel"), "old");
  }
}

/** Nothing of the old sign-in is left; says what is there anew. */
function checkCleared(old: string): string {
  const notes: string[] = [];
  for (const name of [
    "server.json",
    "server.json.tmp",
    "pending_reset.json",
    "reset_leftovers",
    "device.sqlite.new",
  ])
    check(!existsSync(join(APP_DIR, name)), `${name} is still there`);
  for (const folder of FOLDERS) {
    const path = join(APP_DIR, folder);
    if (!existsSync(path)) continue;
    check(readdirSync(path).length === 0, `${folder} still holds files`);
    notes.push(`${folder} is there again, empty`);
  }
  check(existsSync(DEVICE_DB), "the restarted app made no device.sqlite");
  check(
    deviceQuery("select * from kept_sign_in").length === 0,
    "kept_sign_in has a row",
  );
  // Every byte of the new database, its log included.
  for (const suffix of ["", "-wal"]) {
    const file = `${DEVICE_DB}${suffix}`;
    check(
      !existsSync(file) || !readFileSync(file).includes(old),
      `the old credential is in device.sqlite${suffix}`,
    );
  }
  return notes.join(", ") || "nothing made anew";
}

// ---- Steps in the app

/** Send one message to the core, with the command the page itself sends with. */
const sendToCore = (type: string, id: number, body: unknown) =>
  run(
    `return window.__TAURI_INTERNALS__.invoke("bridge_send",
       { message: arguments[0] });`,
    JSON.stringify({ type, id, body }),
  );

/**
 * Register a desktop as a household device from the first-run screen. The
 * driver sends what the set-up sends, and the app's own core connects,
 * registers and keeps the grant. The admin approves, the app restarts as a
 * household computer, and it is started again under the driver.
 */
async function registerHousehold(name: string) {
  await element(clickable("Get started"));
  const before = await appPid();
  // Ids far above the page's own, so no answer matches a request of the page.
  await sendToCore("session.connect", 4_000_000_001, {
    address: `localhost:${HTTPS_PORT}`,
  });
  const capabilities = await run<unknown>(
    'return window.__TAURI_INTERNALS__.invoke("device_capabilities");',
  );
  await sendToCore("signin.register", 4_000_000_002, {
    kind: "household",
    form: "desktop",
    name,
    capabilities: {
      ...(capabilities as object),
      always_on: true,
      idle_screen: true,
      window_control: false,
      open_settings: false,
    },
  });
  await approve(name);
  await waitFor(
    "the kept sign-in",
    () => deviceQuery("select * from kept_sign_in").length === 1,
  );
  const rows = serverRows(
    `select device_kind, device_form, revoked_at from devices
       join device_forms using (device_id) where device_name = ?`,
    name,
  );
  check(
    rows.length === 1 &&
      rows[0].device_kind === "household" &&
      rows[0].device_form === "desktop" &&
      rows[0].revoked_at === null,
    `not a household desktop: ${JSON.stringify(rows)}`,
  );
  await restartedFrom(before);
  await openApp();
  // A touch on the idle screen opens the areas.
  await sleep(3000);
  await wd("POST", session("/actions"), {
    actions: [
      {
        type: "pointer",
        id: "mouse",
        actions: [
          { type: "pointerMove", duration: 0, x: 500, y: 400 },
          { type: "pointerDown", button: 0 },
          { type: "pointerUp", button: 0 },
        ],
      },
    ],
  });
}

/** Sign a person's own device in through the set-up's panes. */
async function signInPersonal(name: string, email: string) {
  await click("Get started");
  // The link shows while servers are searched; with no search, the field does.
  await waitFor("the server pane", async () => {
    const link = await first(clickable("Type the address"));
    if (link) await press(link);
    return first(fieldXpath("Server address"));
  });
  await typeInto("Server address", `localhost:${HTTPS_PORT}`);
  await click("Continue");
  // Not every build asks a desktop whose device it is.
  const pane = await waitFor("the pane after the server", async () => {
    if ((await bodyText()).includes("Whose device is this?")) return "kind";
    return (await first(fieldXpath("Email"))) ? "email" : null;
  });
  // Personal is the pane's default choice.
  if (pane === "kind") await click("Continue");
  const mails = () =>
    readdirSync(MAIL_DIR).filter((file) => file.startsWith("mail-")).length;
  const before = mails();
  await typeInto("Email", email);
  await click("Continue");
  const code = await waitFor(
    "the sign-in mail",
    () =>
      mails() > before &&
      readFileSync(join(MAIL_DIR, `mail-${mails()}.txt`), "utf8").match(
        /sign-in code: (\d{6})/,
      )?.[1],
    60,
  );
  await waitText("Enter your code");
  await run("document.querySelector(\"input[aria-label='Code']\").focus()");
  await wd("POST", session("/actions"), {
    actions: [
      {
        type: "key",
        id: "keyboard",
        actions: code.split("").flatMap((key) => [
          { type: "keyDown", value: key },
          { type: "keyUp", value: key },
        ]),
      },
    ],
  });
  await sleep(1000);
  const next = await first(clickable("Continue"));
  if (next) await press(next).catch(() => {});
  await typeInto("Device name", name);
  await click("Continue");
}

/** From the first-run screen to the main screens, as a new device. */
async function setUp(
  kind: "personal" | "household",
  name: string,
  email = EMAIL,
) {
  if (kind === "household") await registerHousehold(name);
  else await signInPersonal(name, email);
  await waitFor(
    "the main screens",
    async () => {
      const notNow = await first(clickable("Not now"));
      if (notNow) await press(notNow);
      return first(clickable("Overview"));
    },
    60,
  );
  const pid = await appPid();
  await waitFor("the app's connection", () => connected(pid));
  check(revokedAt(name) === null, "the new device is already revoked");
}

async function openDanger() {
  await run(
    `window.dispatchEvent(new KeyboardEvent("keydown",
       { key: ",", ctrlKey: true, bubbles: true }));`,
  );
  await click("Dangerous actions");
  await waitText("These cannot be undone.");
}

const dangerButton = (title: string) =>
  `//*[@role='group' and @aria-label='${title}']//button[contains(normalize-space(.),'${title}')]`;

const isDead = (handle: string) =>
  run<boolean>(
    `const button = arguments[0];
     return button.disabled || button.getAttribute("aria-disabled") === "true";`,
    { [ELEMENT]: handle },
  );

async function setWord(word: string) {
  const handle = await element(fieldXpath("Type it here"));
  await run(
    `const input = arguments[0];
     Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")
       .set.call(input, "");
     input.dispatchEvent(new Event("input", { bubbles: true }));`,
    { [ELEMENT]: handle },
  );
  await press(handle);
  await wd("POST", session(`/element/${handle}/value`), { text: word });
}

/** Open the action (unless it is open), type its word and give the button. */
async function arm(title: string, word: string): Promise<string> {
  if (!(await first(dangerButton(title)))) await click(title);
  await setWord(word);
  const button = await element(dangerButton(title));
  await waitFor("the button to be live", async () => !(await isDead(button)));
  return button;
}

/** Press, and wait for another app process to take this one's place. */
async function pressAndRestart(button: string): Promise<string> {
  const before = await appPid();
  // The app may be gone before the driver has its answer.
  await press(button).catch(() => {});
  return restartedFrom(before);
}

/** Wait for another app process to take this one's place. */
async function restartedFrom(before: number): Promise<string> {
  const after = await waitFor(
    "the app to restart by itself",
    () => {
      const pids = appPids();
      return pids.length === 1 && pids[0] !== before ? pids[0] : null;
    },
    60,
  );
  return `process ${before} -> ${after}`;
}

// ---- Clauses

const clauses: string[] = [];
let failed = 0;
async function clause(name: string, body: () => Promise<string>) {
  let line: string;
  try {
    line = `${name}: ok (${await body()})`;
  } catch (error) {
    failed += 1;
    line = `${name}: failed (${String(error).replace(/\s+/g, " ").slice(0, 500)})`;
    const file = `failed-${String(failed).padStart(2, "0")}`;
    grab(file);
    if (sessionId) {
      await bodyText()
        .then((text) => writeFileSync(join(EVIDENCE, `${file}.txt`), text))
        .catch(() => {});
    }
  }
  clauses.push(line);
  console.log(`[clause] ${line}`);
  writeFileSync(join(EVIDENCE, "drive-clauses.txt"), `${clauses.join("\n")}\n`);
  // The next clause starts with a server that runs.
  await startServer();
}

const stored = (key: string) =>
  run<string | null>("return localStorage.getItem(arguments[0])", key);
const store = (key: string, value: string) =>
  run("localStorage.setItem(arguments[0], arguments[1])", key, value);

let settingsPicture = "";
let firstRunPicture = "";
let failurePicture = "";

async function main() {
  // The reference: the first-run screen of an app on an empty data folder.
  currentHome = join(APP_HOME, "..", "reference-home");
  startDirect(currentHome);
  await appPid();
  reference = await painted("00-reference-first-run");
  await killApps();
  currentHome = APP_HOME;

  let persists = false;
  await clause("0. controls for the checks", async () => {
    await openApp();
    await setUp("personal", "reset-first");
    await store("proof.control", "kept");
    await openApp();
    persists = (await stored("proof.control")) === "kept";
    check(persists, "localStorage does not survive a driver restart");
    await closeSession();
    startDirect(APP_HOME);
    const pid = await appPid();
    await waitFor("the connection", () => connected(pid));
    check(holdsDatabase(pid), "the open database is not seen in /proc");
    await sleep(3000);
    const score = likeness(await painted("00-control-main"), reference);
    check(score < SAME_SCREEN_DB - 5, `main screens score ${score} dB`);
    await killApps();
    return `storage survives a restart; connection and open database are seen; main screens score ${score.toFixed(1)} dB against first run`;
  });

  let token = "";
  await clause("1. reset with the server up", async () => {
    await openApp();
    await store("proof.before", "old");
    plantSentinels();
    const old = credential();
    await openDanger();
    settingsPicture = await screenshot("01-settings-section");
    await click("Reset this app");
    await setWord("Rest");
    const dead = await element(dangerButton("Reset this app"));
    check(await isDead(dead), "the button is live with a wrong word");
    await screenshot("01-wrong-word");
    const button = await arm("Reset this app", "Reset");
    await screenshot("01-right-word");
    const restarted = await pressAndRestart(button);
    const seen = await showsFirstRun("01-restarted");
    firstRunPicture = join(EVIDENCE, "01-restarted.png");
    check(revokedAt("reset-first") !== null, "the server row is not revoked");
    const notes = checkCleared(old);
    token = readFileSync(join(APP_DIR, "page_storage_token"), "utf8");
    return `wrong word dead, right word live; row revoked; ${restarted}; data cleared; ${notes}; ${seen}`;
  });

  await clause("2. page storage", async () => {
    check(persists, "no proof that storage persists under the driver");
    check(token, "no reset happened");
    await openApp();
    const before = await stored("proof.before");
    check(before === null, `proof.before is still ${before}`);
    const mark = await stored("heem.reset");
    check(mark === token, `heem.reset is ${mark}, the token is ${token}`);
    await store("proof.after", "new");
    await openApp();
    check((await stored("proof.after")) === "new", "the new key was cleared");
    return "old key gone, heem.reset is the token, a later key survives a normal start";
  });

  await clause("3. set up again as new", async () => {
    await openApp();
    await setUp("personal", "reset-second");
    const rows = serverRows(
      "select device_name from devices where device_name in ('reset-first','reset-second')",
    );
    check(rows.length === 2, `${rows.length} rows`);
    await screenshot("03-main-again");
    return "a second device row, not revoked; main screens open, connected";
  });

  await clause("4. reset with the server stopped", async () => {
    await openApp();
    // A device that clause 3 did not leave signed in is set up here.
    if (await first(clickable("Get started")))
      await setUp("personal", "reset-offline");
    await element(clickable("Overview"));
    const name = serverRows(
      "select device_name from devices where revoked_at is null and device_name like 'reset-%' order by registered_at desc",
    )[0].device_name as string;
    const old = credential();
    plantSentinels();
    await openDanger();
    await stopServer();
    const restarted = await pressAndRestart(
      await arm("Reset this app", "Reset"),
    );
    const seen = await showsFirstRun("04-restarted");
    const notes = checkCleared(old);
    await startServer();
    await sleep(15_000);
    check(revokedAt(name) === null, "the server row is revoked");
    return `${restarted}; data cleared; ${notes}; ${seen}; row of ${name} still not revoked 15 s after the server is back`;
  });

  await clause("5. a household desktop", async () => {
    await openApp();
    await setUp("household", "reset-household");
    const old = credential();
    await click("Settings");
    await element(clickable("For an admin"));
    check(
      !(await bodyText()).includes("Reset this app"),
      "Reset shows without a code while home is reached",
    );
    plantSentinels();
    await stopServer();
    await element(clickable("Reset this app"), 40);
    check((await bodyText()).includes("Needs home"), "Sign out is not greyed");
    await screenshot("05-household-section");
    const restarted = await pressAndRestart(
      await arm("Reset this app", "Reset"),
    );
    const seen = await showsFirstRun("05-restarted");
    const notes = checkCleared(old);
    await startServer();
    await sleep(15_000);
    check(revokedAt("reset-household") === null, "the row is revoked");
    return `no Reset without a code while home is reached; out of reach Reset shows and Sign out is greyed; reset: ${restarted}, cleared; ${notes}; ${seen}, row not revoked`;
  });

  // 7 before 6: the sign out that follows proves the device is still signed in.
  let chosen = "";
  let signOutReady = false;
  await clause("7. sign out with the server stopped", async () => {
    await openApp();
    await setUp("personal", "reset-signout");
    await closeSession();
    // With the app stopped: the computer's own choices, by SQL.
    for (const table of KEPT_TABLES) deviceQuery(`delete from ${table}`);
    deviceQuery("insert into listening_setting values (1, 0, 5)");
    deviceQuery(
      "insert into push_to_talk_shortcuts values ('Control+Shift+F9', 5, 'Ctrl Shift F9')",
    );
    deviceQuery(
      "insert into chosen_microphones values (1, 'proof-mic', 'Proof microphone', 5)",
    );
    await openApp();
    const pid = await appPid();
    await waitFor("the connection", () => connected(pid));
    chosen = keptRows();
    const signIn = signInNow();
    plantSentinels();
    await openDanger();
    await stopServer();
    await press(await arm("Sign out", "Sign out"));
    await waitText("Home cannot be reached. Nothing was cleared.", 30);
    await screenshot("07-sign-out-unreachable");
    await sleep(3000);
    check((await appPid()) === pid, "the app restarted");
    check(signInNow() === signIn, "the sign-in or the token changed");
    check(keptRows() === chosen, "the choices changed");
    for (const folder of FOLDERS)
      check(
        existsSync(join(APP_DIR, folder, "proof-sentinel")),
        `${folder} was cleared`,
      );
    check(
      !existsSync(join(APP_DIR, "pending_reset.json")),
      "a marker is there",
    );
    await startServer();
    await waitFor("the app to connect again", () => connected(pid), 120);
    await sleep(20_000);
    check(revokedAt("reset-signout") === null, "the row is revoked");
    signOutReady = true;
    return "the line shows, same process, data and sign-in unchanged; server back: the app reconnects and 20 s later the row is not revoked";
  });

  await clause("6. sign out with the server up", async () => {
    check(signOutReady, "clause 7 did not leave a signed-in device");
    const old = credential();
    const restarted = await pressAndRestart(await arm("Sign out", "Sign out"));
    const seen = await showsFirstRun("06-restarted");
    check(revokedAt("reset-signout") !== null, "the row is not revoked");
    const notes = checkCleared(old);
    const after = keptRows();
    check(after === chosen, `choices were ${chosen}, are ${after}`);
    return `row revoked; ${restarted}; cleared; ${notes}; ${seen}; the three tables keep their rows (put in by SQL with the app stopped)`;
  });

  await clause("6b. sign out when the server answers an error", async () => {
    const email = "reset-member@example.com";
    const admin = await adminSocket();
    await admin.ask(
      "people.invite",
      { email, role: "member" },
      "people.invited",
    );
    admin.close();
    await openApp();
    await setUp("personal", "reset-member", email);
    const old = credential();
    const pid = await appPid();
    plantSentinels();
    await openDanger();
    const button = await arm("Sign out", "Sign out");

    // The device's own credential, on a second connection made while the row
    // is still the member's: what it is answered, the app is answered.
    const second = await signedInSocket(old);
    const { device, person } = second.welcome;
    const [member] = serverRows(
      "select person_id, role from people where email = ?",
      email,
    );
    check(member?.role === "member", `the role is ${member?.role}`);
    check(person === member.person_id, "the welcome names another person");
    const db = new Database(DB);
    try {
      db.run("pragma busy_timeout = 5000");
      const { changes } = db.run(
        `update devices set person_id = (select person_id from people where email = ?)
           where device_id = ?`,
        [EMAIL, String(device)],
      );
      check(changes === 1, `${changes} rows given away`);
    } finally {
      db.close();
    }
    const denied = await second.ask(
      "devices.revoke",
      { device },
      "permission.denied",
    );
    second.close();
    check(
      denied.reason === "this belongs to another person",
      `the reason is ${denied.reason}`,
    );
    check(revokedAt("reset-member") === null, "the row is revoked");
    check((await appPid()) === pid && connected(pid), "the app lost its link");

    const restarted = await pressAndRestart(button);
    const seen = await showsFirstRun("06b-restarted");
    const notes = checkCleared(old);
    check(revokedAt("reset-member") === null, "the row is revoked");
    const after = keptRows();
    check(after === chosen, `choices were ${chosen}, are ${after}`);
    return `member's device given to the admin by SQL; devices.revoke with its credential answers permission.denied "${denied.reason}"; sign out: ${restarted}, cleared; ${notes}; ${seen}; the three choices kept; row not revoked`;
  });

  await clause("8. the failure page of a reset", async () => {
    await openApp();
    await setUp("personal", "reset-failure");
    await closeSession();
    const old = credential();
    const signIn = signInNow();
    const marker = join(APP_DIR, "pending_reset.json");
    const blocker = join(APP_DIR, "reset_leftovers");
    writeFileSync(marker, '{"kind":"reset"}');
    writeFileSync(blocker, "in the way");
    const files = () =>
      JSON.stringify(
        readdirSync(APP_DIR)
          .filter((name) => name.startsWith("device.sqlite"))
          .map((name) => [name, statSync(join(APP_DIR, name)).mtimeMs]),
      );
    const before = files();
    await openApp();
    await waitText("This device could not be cleared");
    await screenshot("08-failure-page");
    await element(clickable("Try again"));
    check(
      (await first(clickable("Reset this app"))) === null,
      "the page of a reset offers Reset this app",
    );
    const pid = await appPid();
    for (let i = 0; i < 40; i++) {
      check(!connected(pid), "the app connected to the server");
      check(!holdsDatabase(pid), "the app opened the store");
      await sleep(200);
    }
    check(files() === before, `the database files changed: ${files()}`);
    check(signInNow() === signIn, "the sign-in changed");
    check(existsSync(marker), "the marker is gone");
    unlinkSync(blocker);
    const restarted = await pressAndRestart(
      await element(clickable("Try again")),
    );
    const seen = await showsFirstRun("08-restarted");
    const notes = checkCleared(old);
    return `page shows, with Try again and no Reset this app; for 8 s no connection and no open database, files unchanged; Try again: ${restarted}, cleared; ${notes}; ${seen}`;
  });

  await clause("8b. the failure page of a sign out", async () => {
    await openApp();
    await setUp("personal", "reset-broken");
    await closeSession();
    const old = credential();
    // With the app stopped: the other two choices, and a sign out whose copy
    // cannot be made, as one of the three tables is gone.
    for (const table of KEPT_TABLES) deviceQuery(`delete from ${table}`);
    deviceQuery("insert into listening_setting values (1, 0, 5)");
    deviceQuery(
      "insert into push_to_talk_shortcuts values ('Control+Shift+F9', 5, 'Ctrl Shift F9')",
    );
    const others = KEPT_TABLES.filter(
      (table) => table !== "chosen_microphones",
    );
    const planted = others.map((table) =>
      JSON.stringify(deviceQuery(`select * from ${table}`)[0]),
    );
    deviceQuery("drop table chosen_microphones");
    const marker = join(APP_DIR, "pending_reset.json");
    writeFileSync(marker, '{"kind":"sign_out"}');
    plantSentinels();

    // The page as a restarted app shows it: its own window, with no driver.
    startDirect(APP_HOME);
    await appPid();
    const page = await painted("08b-reference-page");
    await killApps();
    const apart = likeness(page, reference);
    check(apart < SAME_SCREEN_DB - 5, `the page scores ${apart} dB`);

    await openApp();
    await waitText("This device could not be cleared");
    await element(clickable("Try again"));
    await element(clickable("Reset this app"));
    failurePicture = await screenshot("08b-failure-page-both");
    const tried = await pressAndRestart(await element(clickable("Try again")));
    await sleep(3000);
    let score = 0;
    await waitFor("the same page again", () => {
      score = likeness(grab("08b-after-try-again"), page);
      return score >= 40;
    });
    check(
      readFileSync(marker, "utf8").includes("sign_out"),
      "the marker changed",
    );

    // The restarted app is not the driver's: a fresh session meets the page.
    await openApp();
    await waitText("This device could not be cleared");
    const restarted = await pressAndRestart(
      await element(clickable("Reset this app")),
    );
    const seen = await showsFirstRun("08b-restarted");
    const notes = checkCleared(old);
    others.forEach((table, i) => {
      const rows = deviceQuery(`select * from ${table}`).map((row) =>
        JSON.stringify(row),
      );
      check(!rows.includes(planted[i]), `${table} keeps the planted row`);
    });
    const microphones = deviceQuery("select * from chosen_microphones");
    check(microphones.length === 0, "chosen_microphones has a row");
    return `both buttons; Try again: ${tried}, the same page (psnr ${score.toFixed(1)} dB), marker still sign_out; Reset this app: ${restarted}, cleared; ${notes}; ${seen}; the other two choices gone too, the dropped table is there again, empty`;
  });

  await clause("9. the lock", async () => {
    await closeSession();
    startDirect(APP_HOME, true);
    const holder = await appPid();
    await waitFor("the first app's store", () => holdsDatabase(holder));
    const started = Date.now();
    const value = await wd<{ sessionId: string }>("POST", "/session", {
      capabilities: {
        alwaysMatch: {
          browserName: "wry",
          "tauri:options": { application: APP_BINARY },
        },
      },
    });
    sessionId = value.sessionId;
    await waitText("Heem is still running", 30);
    const seconds = (Date.now() - started) / 1000;
    check(seconds >= 4, `the page came after only ${seconds} s`);
    const second = appPids().filter((pid) => pid !== holder);
    check(second.length === 1, `${second.length} second apps`);
    check(!holdsDatabase(second[0]), "the second app opened the store");
    check(holdsDatabase(holder), "the first app lost its store");
    await screenshot("09-still-running");
    return `second app (own run, first one on its own session bus) shows the page after ${seconds.toFixed(1)} s and has no database open`;
  });

  await clause("10. revoked while the answer was lost", async () => {
    await openApp();
    // Clause 9 leaves a device that is set up; this one starts from first run.
    if (!(await first(clickable("Get started")))) {
      await openDanger();
      await pressAndRestart(await arm("Reset this app", "Reset"));
      await openApp();
    }
    await setUp("personal", "reset-lost");
    await closeSession();
    const old = credential();
    // With the app stopped: the row as a removal leaves it whose answer never
    // reached the device.
    const db = new Database(DB);
    try {
      db.run("pragma busy_timeout = 5000");
      const { changes } = db.run(
        "update devices set revoked_at = ? where device_name = ?",
        [Date.now(), "reset-lost"],
      );
      check(changes === 1, `${changes} rows revoked`);
    } finally {
      db.close();
    }
    plantSentinels();
    await openApp();
    await sleep(5000);
    const opensOn = (await first(clickable("Get started")))
      ? "first run"
      : (await first(clickable("Overview")))
        ? "the main screens"
        : `another screen: ${(await bodyText()).slice(0, 120)}`;
    await screenshot("10-revoked-start");
    await openDanger();
    await screenshot("10-revoked-danger");
    const restarted = await pressAndRestart(
      await arm("Reset this app", "Reset"),
    );
    const seen = await showsFirstRun("10-restarted");
    const notes = checkCleared(old);
    return `opens on ${opensOn}; Dangerous actions reached; Reset: ${restarted}, cleared; ${notes}; ${seen}`;
  });

  // The server is frozen for less than the 30 seconds after which the app takes
  // the connection for lost, so its answer comes late on the same connection.
  const lateLine =
    "Home has not answered yet. This app signs out when it does.";
  const lateAnswer = async (name: string, email?: string) => {
    await openApp();
    await setUp("personal", name, email);
    const old = credential();
    plantSentinels();
    await openDanger();
    const button = await arm("Sign out", "Sign out");
    // With an address the server will deny: the row is another person's now.
    if (email) giveToAdmin(name);
    const before = await appPid();
    const server = serverPid();
    process.kill(server, "SIGSTOP");
    try {
      await press(button);
      await waitText(lateLine, 15);
      await click("Keep");
      await waitFor(
        "the row to close",
        async () => !(await first(dangerButton("Sign out"))),
        5,
      );
      check((await bodyText()).includes(lateLine), "the closed row is silent");
      await screenshot(`${name}-kept`);
      check((await appPid()) === before, "the app restarted too early");
      check(credential() === old, "the sign-in went before the answer");
    } finally {
      process.kill(server, "SIGCONT");
    }
    const restarted = await restartedFrom(before);
    const seen = await showsFirstRun(`${name}-restarted`);
    const notes = checkCleared(old);
    return `after 10 s the line shows; Keep closes the row, which still says it; answer: ${restarted}, cleared; ${notes}; ${seen}`;
  };

  await clause("11. Keep, then a late yes", async () => {
    const result = await lateAnswer("reset-late-yes");
    check(revokedAt("reset-late-yes") !== null, "the row is not revoked");
    return `${result}; row revoked`;
  });

  await clause("12. Keep, then a late error", async () => {
    const result = await lateAnswer(
      "reset-late-error",
      "reset-member@example.com",
    );
    check(revokedAt("reset-late-error") === null, "the row is revoked");
    return `${result}; row not revoked`;
  });
}

/** Gives a device to the admin in the server's database, so that a member's own
 * removal of it is denied (clause 6b checks that this is the answer). */
function giveToAdmin(name: string) {
  const db = new Database(DB);
  try {
    db.run("pragma busy_timeout = 5000");
    const { changes } = db.run(
      `update devices set person_id = (select person_id from people where email = ?)
         where device_name = ?`,
      [EMAIL, name],
    );
    check(changes === 1, `${changes} rows given away`);
  } finally {
    db.close();
  }
}

/** The three pictures side by side, each with its name. */
function composite() {
  const panels = [
    [settingsPicture, "Settings: Dangerous actions", "iw:ih:0:0"],
    [firstRunPicture, "First run after the reset", "960:640:0:0"],
    [failurePicture, "A sign out that did not finish", "iw:ih:0:0"],
  ];
  if (panels.some(([file]) => !file)) return;
  const filters = panels.map(
    ([, label, crop], i) =>
      `[${i}]crop=${crop},scale=960:-2,pad=976:700:8:52:color=0x808080,` +
      `drawtext=font=Sans:text='${label.replace(":", "\\:")}':x=(w-tw)/2:y=14:fontsize=26:fontcolor=white[p${i}]`,
  );
  const result = spawnSync("ffmpeg", [
    ...["-loglevel", "error", "-y"],
    ...panels.flatMap(([file]) => ["-i", file]),
    "-filter_complex",
    `${filters.join(";")};[p0][p1][p2]hstack=inputs=3`,
    ...["-frames:v", "1", join(EVIDENCE, "desktop-real-app.png")],
  ]);
  if (result.status !== 0) console.error(`composite: ${result.stderr}`);
}

try {
  await main();
  composite();
} catch (error) {
  console.error(error);
  writeFileSync(
    join(EVIDENCE, "drive-clauses.txt"),
    `${clauses.join("\n")}\nstopped: ${String(error).slice(0, 300)}\n`,
  );
  failed += 1;
} finally {
  await closeSession().catch(() => {});
  currentHome = join(APP_HOME, "..", "reference-home");
  await killApps().catch(() => {});
}
process.exit(failed ? 1 : 0);
