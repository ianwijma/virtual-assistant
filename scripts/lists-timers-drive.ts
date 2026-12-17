/// <reference types="node" />
// Drives the real desktop app (debug build, real core, real heem-server)
// through the "Done when" of "Shared screens: lists and timers", with no
// person. Run by scripts/desktop-screens-proof.sh with DRIVE=1
// SCENARIO=lists-timers. A minimal W3C WebDriver client over fetch (as in
// desktop-screens-drive.ts), plus control of the server process: it is cut off
// and started again on the same data, and the database is read with bun:sqlite.
//
//   DRIVER_URL, APP_BINARY, EVIDENCE, MAIL_DIR, EMAIL, DEVICE_NAME, HTTPS_PORT,
//   ADMIN_FILE, REPO, DB   as for desktop-screens-drive.ts
//   DATA, LOG              the server's data folder and the run's log folder
//   SERVER_PID_FILE        holds the server's process id; rewritten on a restart
//   SNOOZE_WAIT_SECONDS    how long to wait for the snoozed alarm (default 610,
//                          the real ten minutes). FAST=1 skips the wait and the
//                          clauses that need it, for trying the script out.
//
// Each clause passes or fails, with a screenshot either way. The result lines
// are written to EVIDENCE/drive-clauses.txt.
import { Database } from "bun:sqlite";
import { type ChildProcess, spawn } from "node:child_process";
import {
  appendFileSync,
  closeSync,
  copyFileSync,
  openSync,
  readdirSync,
  readFileSync,
  writeFileSync,
} from "node:fs";
import net from "node:net";
import { join } from "node:path";

const env = (name: string, fallback?: string): string => {
  const value = process.env[name] ?? fallback;
  if (value === undefined) throw new Error(`${name} is not set`);
  return value;
};

const DRIVER_URL = env("DRIVER_URL", "http://127.0.0.1:4444");
const APP_BINARY = env("APP_BINARY");
const EVIDENCE = env("EVIDENCE");
const MAIL_DIR = env("MAIL_DIR");
const EMAIL = env("EMAIL");
const DEVICE_NAME = env("DEVICE_NAME");
const HTTPS_PORT = env("HTTPS_PORT", "8443");
const ADMIN_FILE = env("ADMIN_FILE");
const ADMIN_PERSON = env("ADMIN_PERSON");
const REPO = env("REPO");
const DB = env("DB");
const DATA = env("DATA");
const LOG = env("LOG");
const SERVER_PID_FILE = env("SERVER_PID_FILE");
const ASSISTANT = env("ASSISTANT_NAME", "Heem");
const FAST = process.env.FAST === "1";
const SNOOZE_WAIT_SECONDS = Number(env("SNOOZE_WAIT_SECONDS", "610"));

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
  await wd("POST", session("/window/rect"), {
    x: 0,
    y: 0,
    width: 1280,
    height: 800,
  });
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

async function first(xpath: string): Promise<Handle | null> {
  for (const handle of await findAll("xpath", xpath)) {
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
    () => first(clickableXpath(text)),
    seconds,
  );
  try {
    await wd("POST", session(`/element/${handle}/click`), {});
  } catch (error) {
    // Something draws over the button (a menu's own layer): press it by script.
    if (!String(error).includes("intercepted")) throw error;
    await run("arguments[0].click()", { [ELEMENT]: handle });
  }
}

async function field(label: string, seconds = 30): Promise<Handle> {
  const q = quote(label);
  return waitFor(
    `the field "${label}"`,
    () =>
      first(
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

/** Replace what a field holds (a controlled React input) and tell React. */
async function setField(label: string, text: string) {
  const handle = await field(label);
  await run(
    `const input = arguments[0];
     const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set;
     setter.call(input, arguments[1]);
     input.dispatchEvent(new Event("input", { bubbles: true }));`,
    { [ELEMENT]: handle },
    text,
  );
}

async function waitText(text: string, seconds = 30) {
  await waitFor(
    `the text "${text}"`,
    async () => (await bodyText()).includes(text),
    seconds,
  );
}

async function screenshot(name: string) {
  const png = await wd<string>("GET", session("/screenshot"));
  writeFileSync(join(EVIDENCE, `${name}.png`), Buffer.from(png, "base64"));
}

/** A leaf element with exactly this text (not a heading), or null. */
async function textElement(
  text: string,
  rowWithout?: string,
): Promise<Handle | null> {
  const found = await run<Record<string, string> | null>(
    `const wanted = arguments[0];
     const without = arguments[1];
     const rowOf = (n) => n.closest("button, [role='button'], [role='option'], li, a")
       ?? n.parentElement?.parentElement ?? n;
     const nodes = [...document.querySelectorAll("body *")].filter(
       (n) => n.children.length === 0 && n.textContent.trim() === wanted
         && n.getBoundingClientRect().height > 0 && !n.closest("h1")
         && (!without || !rowOf(n).textContent.includes(without)),
     );
     return nodes[0] ?? null;`,
    text,
    rowWithout ?? null,
  );
  return found ? handleOf(found) : null;
}

/** Force the light or the dark tokens (the app follows the device otherwise). */
const setTheme = (theme: "light" | "dark") =>
  run(
    `const root = document.documentElement;
     root.classList.remove("light", "dark");
     root.classList.add(arguments[0]);`,
    theme,
  );

/** A button with this text inside the card that holds this label (and no other such button). */
async function cardButton(label: string, text: string): Promise<Handle | null> {
  const found = await run<Record<string, string> | null>(
    `const label = arguments[0];
     const text = arguments[1];
     const visible = (n) => n.getBoundingClientRect().height > 0;
     const same = (root) => [...root.querySelectorAll("button")].filter(
       (b) => b.textContent.trim() === text && visible(b));
     for (const b of same(document.body)) {
       let n = b.parentElement;
       while (n && n !== document.body) {
         if (n.textContent.includes(label)) {
           if (same(n).length === 1) return b;
           break;
         }
         n = n.parentElement;
       }
     }
     return null;`,
    label,
    text,
  );
  return found ? handleOf(found) : null;
}

async function dumpPage(name: string) {
  try {
    const html = await run<string>(
      "return document.body.outerHTML.slice(0, 200000)",
    );
    writeFileSync(join(EVIDENCE, `dump-${name}.html`), html);
    writeFileSync(join(EVIDENCE, `dump-${name}.txt`), await bodyText());
  } catch {}
}

/** The "On" switch of the card that holds this label, and whether it is on. */
async function cardToggle(
  label: string,
): Promise<{ handle: Handle; on: boolean } | null> {
  const found = await run<[Record<string, string>, boolean] | null>(
    `const label = arguments[0];
     const visible = (n) => n.getBoundingClientRect().height > 0;
     const all = (root) => [...root.querySelectorAll('[aria-label="On"]')].filter(visible);
     for (const t of all(document.body)) {
       let n = t.parentElement;
       while (n && n !== document.body) {
         if (n.textContent.includes(label)) {
           if (all(n).length === 1) {
             const on = t.getAttribute("aria-checked") === "true" || t.checked === true;
             return [t, on];
           }
           break;
         }
         n = n.parentElement;
       }
     }
     return null;`,
    label,
  );
  return found ? { handle: handleOf(found[0]), on: found[1] } : null;
}

/** Press the card's switch (found and pressed in one go: the card is drawn again every second). */
async function pressToggle(label: string) {
  await waitFor(`the switch of "${label}"`, async () => {
    const toggle = await cardToggle(label);
    if (!toggle) return false;
    try {
      await run("arguments[0].click()", { [ELEMENT]: toggle.handle });
      return true;
    } catch {
      return false;
    }
  });
}

/** Set an alarm from the sheet, due in about a minute or two; returns its "HH:MM" and its server row. */
async function setAlarmFromSheet(label: string) {
  await openTimers();
  await click("New");
  await click("Alarm");
  const now = new Date();
  const target = new Date(
    now.getTime() + (now.getSeconds() > 20 ? 120_000 : 60_000),
  );
  const time = clockOf(target);
  await setField("Time", time);
  await setField("Name", label);
  await click("Save");
  const row = await waitFor(
    `the alarm "${label}" on the server`,
    async () =>
      dbAll(
        "select timer_id, switched_on, timer_state, next_due_at from timers where label = ?",
        label,
      )[0],
    60,
  );
  return { time, target, timerId: String(row.timer_id) };
}

const switchedOn = (timerId: string) =>
  Number(
    dbAll("select switched_on from timers where timer_id = ?", timerId)[0]
      ?.switched_on,
  );

// ---- Clauses

const clauses: string[] = [];
let failedClauses = 0;
let stepNo = 0;
async function clause(
  name: string,
  shot: string,
  // biome-ignore lint/suspicious/noConfusingVoidType: a step may return nothing
  body: () => Promise<string | void>,
) {
  stepNo += 1;
  const file = `${String(stepNo).padStart(2, "0")}-${shot}`;
  let line: string;
  try {
    const note = await body();
    line = `${name}: ok${note ? ` (${note})` : ""}`;
  } catch (error) {
    failedClauses += 1;
    line = `${name}: failed (${String(error).replace(/\s+/g, " ").slice(0, 400)})`;
    await dumpPage(file);
  }
  try {
    await screenshot(file);
  } catch (error) {
    line += ` [no screenshot: ${String(error).slice(0, 80)}]`;
  }
  clauses.push(line);
  console.log(`[clause] ${line} -> ${file}.png`);
  writeFileSync(join(EVIDENCE, "drive-clauses.txt"), `${clauses.join("\n")}\n`);
}

/** An extra picture inside a clause, named after the clause's number. */
async function extraShot(name: string) {
  await screenshot(`${String(stepNo).padStart(2, "0")}${name}`);
}

// ---- The server and its database

type Row = Record<string, unknown>;
function dbAll(sql: string, ...params: (string | number)[]): Row[] {
  const database = new Database(DB, { readonly: true });
  try {
    return database.query(sql).all(...params) as Row[];
  } finally {
    database.close();
  }
}
const dbCount = (sql: string, ...params: (string | number)[]) =>
  Number(Object.values(dbAll(sql, ...params)[0] ?? { n: 0 })[0]);

function serverUp(): Promise<boolean> {
  return new Promise((resolve) => {
    const socket = net.connect(Number(HTTPS_PORT), "127.0.0.1");
    socket.on("connect", () => {
      socket.destroy();
      resolve(true);
    });
    socket.on("error", () => resolve(false));
  });
}

const pidAlive = (pid: number) => {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
};

/** Cut the server off: stop its process, keep its data. */
async function stopServer() {
  const pid = Number(readFileSync(SERVER_PID_FILE, "utf8").trim());
  process.kill(pid, "SIGTERM");
  for (let i = 0; i < 100 && pidAlive(pid); i++) await sleep(100);
  if (pidAlive(pid)) process.kill(pid, "SIGKILL");
  await waitFor("the server to be down", async () => !(await serverUp()), 30);
  console.log(`[drive] server ${pid} stopped at ${Date.now()}`);
}

/** Start the server again on the same data. */
async function startServer() {
  const logFd = openSync(join(LOG, "server.log"), "a");
  const child = spawn(
    join(REPO, "target/debug/heem-server"),
    ["--data-dir", DATA, "--https-port", HTTPS_PORT, "--http-port", "8080"],
    {
      cwd: REPO,
      detached: true,
      stdio: ["ignore", logFd, logFd],
      env: { ...process.env, RUST_LOG: "info" },
    },
  );
  child.unref();
  closeSync(logFd);
  writeFileSync(SERVER_PID_FILE, String(child.pid));
  await waitFor("the server to be up", serverUp, 60);
  await sleep(1500);
  console.log(`[drive] server ${child.pid} started at ${Date.now()}`);
}

// ---- The second device

function runBun(args: string[], output: string): Promise<number> {
  return new Promise((resolve) => {
    const child = spawn("bun", args, { cwd: REPO });
    child.stdout.on("data", (chunk) => appendFileSync(output, chunk));
    child.stderr.on("data", (chunk) => appendFileSync(output, chunk));
    child.on("close", (code) => resolve(code ?? 1));
  });
}

const second = (...args: string[]) => [
  "scripts/proof-second-device.ts",
  HTTPS_PORT,
  ADMIN_FILE,
  ...args,
];

async function secondDevice(notes: string, ...args: string[]) {
  const code = await runBun(second(...args), join(EVIDENCE, notes));
  if (code !== 0) throw new Error(`second device (${args[0]}) exited ${code}`);
  return readFileSync(join(EVIDENCE, notes), "utf8");
}

/** A follower that stays on the second device and notes events and notifications. */
const watchers: ChildProcess[] = [];
function startWatch(notes: string, seconds: number): ChildProcess {
  const child = spawn("bun", second("watch", String(seconds)), { cwd: REPO });
  const file = join(EVIDENCE, notes);
  child.stdout.on("data", (chunk) => appendFileSync(file, chunk));
  child.stderr.on("data", (chunk) => appendFileSync(file, chunk));
  watchers.push(child);
  return child;
}
const stopWatchers = () => {
  for (const child of watchers.splice(0)) child.kill("SIGTERM");
};

type SecondList = {
  list_id: string;
  list_name: string;
  owner?: string;
  lines: { item_id: string; item_text: string; ticked: boolean }[];
};

async function secondLists(notes: string): Promise<SecondList[]> {
  // The server may still be starting its engines: ask again when it is silent.
  let text = "";
  for (let attempt = 1; ; attempt++) {
    try {
      text = await secondDevice(notes, "lists");
      break;
    } catch (error) {
      if (attempt >= 3) throw error;
      await sleep(5000);
    }
  }
  const line = text
    .split("\n")
    .filter((one) => one.startsWith("[second-device] lists "))
    .pop();
  if (!line) throw new Error("the second device printed no lists");
  return (
    JSON.parse(line.slice("[second-device] lists ".length)) as {
      lists: SecondList[];
    }
  ).lists;
}

// ---- The app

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

async function pairApp() {
  await click("Get started");
  const link = await first(clickableXpath("Type the address"));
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
    async () => (await findAll("css selector", "input[aria-label='Code']"))[0],
  );
  await run("arguments[0].focus()", { [ELEMENT]: codeInput });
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
  const next = await first(clickableXpath("Continue"));
  if (next) await wd("POST", session(`/element/${next}/click`), {});
  await typeInto("Device name", DEVICE_NAME);
  await click("Continue");
  await waitText(`Talk to ${ASSISTANT}`, 60);
}

const openLists = () => click("Lists");
const openTimers = () => click("Timers");

/** Open a list by its name in the list column. */
async function openList(name: string) {
  await openLists();
  // The server holds a household list "Shopping" of its own, with no items:
  // the proof's list of that name is the other one.
  const row = await waitFor(
    `the list "${name}"`,
    () => textElement(name, name === "Shopping" ? "0 items" : undefined),
    60,
  );
  await run("arguments[0].click()", { [ELEMENT]: row });
  await waitFor(
    `the list "${name}" open`,
    () =>
      run<boolean>(
        `return [...document.querySelectorAll("h1")].some(
           (h) => h.textContent.trim() === arguments[0] && h.getBoundingClientRect().height > 0)`,
        name,
      ),
    15,
  );
}

async function newFromMenu(kind: "Timer" | "Alarm" | "Reminder") {
  await click("New");
  await click(kind);
}

/** The "HH:MM" of a moment, in the local time the app uses. */
function clockOf(date: Date): string {
  return `${String(date.getHours()).padStart(2, "0")}:${String(date.getMinutes()).padStart(2, "0")}`;
}

const itemTicked = (text: string) =>
  run<boolean | null>(
    `const box = document.querySelector('input[aria-label=' + JSON.stringify(arguments[0]) + ']');
     return box ? box.checked : null;`,
    text,
  );

const serverListId = (name: string) =>
  String(
    dbAll("select list_id from lists where list_name = ?", name)[0]?.list_id ??
      "",
  );

// ---- The walk

async function main() {
  await startSession();
  await sleep(2000);
  await screenshot("00-app-started");

  await setTheme("light");
  await clause("set-up to the Overview", "setup-overview", async () => {
    await pairApp();
    await setTheme("light");
  });
  const deviceId = String(
    dbAll("select device_id from devices where device_name = ?", DEVICE_NAME)[0]
      ?.device_id ?? "",
  );

  // BEFORE_SHOTS=1: the app is a build of origin/develop, where both areas are
  // still the Placeholder. Only the two "before" pictures are taken.
  if (process.env.BEFORE_SHOTS === "1") {
    await clause(
      "before: the Lists area is the Placeholder",
      "before-lists",
      async () => {
        await openLists();
        await sleep(1500);
      },
    );
    await clause(
      "before: the Timers area is the Placeholder",
      "before-timers",
      async () => {
        await openTimers();
        await sleep(1500);
      },
    );
    return;
  }

  // ---- 1. A list and a timer made on a second device show in the app
  let shoppingId = "";
  await clause(
    "a list and a timer made on a second device show in the app",
    "second-device-list",
    async () => {
      const listNotes = await secondDevice(
        "second-device-list.txt",
        "list",
        "Shopping",
        "Milk",
      );
      shoppingId = listNotes.match(/\[second-device\] list (\S+) /)?.[1] ?? "";
      await secondDevice(
        "second-device-timer.txt",
        "timer",
        "Proof tea",
        "120000",
      );
      await openLists();
      await waitText("Shopping", 60);
      await openList("Shopping");
      await waitText("Milk", 30);
      await extraShot("a-lists");
      await openTimers();
      await waitText("Proof tea", 60);
      await extraShot("b-timers");
      return `list ${shoppingId}`;
    },
  );

  // ---- 2. A new list from a sheet in the app
  await clause(
    "a new list from the sheet reaches the server",
    "new-list",
    async () => {
      await openLists();
      await click("New list");
      await typeInto("Name", "Weekend");
      await sleep(300);
      await extraShot("a-sheet");
      await click("Create");
      await waitFor(
        "the list on the server",
        async () => serverListId("Weekend") !== "",
        60,
      );
      const rows = dbAll(
        "select list_id, list_name, list_kind, owner_person_id, created_by_person_id from lists where list_name = 'Weekend'",
      );
      writeFileSync(
        join(EVIDENCE, "db-weekend.txt"),
        JSON.stringify(rows, null, 2),
      );
      await waitText("Weekend", 15);
      return `server row ${JSON.stringify(rows[0])}`;
    },
  );

  // ---- 3. An alarm: rings, Snooze, rings again at its time, Stop
  const alarmLabel = "Proof alarm";
  let alarmId = "";
  let ringsAfterFirst = 0;
  await clause(
    "an alarm set from the sheet rings on the card",
    "alarm-ringing",
    async () => {
      await openTimers();
      await newFromMenu("Alarm");
      const now = new Date();
      const target = new Date(
        now.getTime() + (now.getSeconds() > 20 ? 120_000 : 60_000),
      );
      const time = clockOf(target);
      await setField("Time", time);
      await setField("Name", alarmLabel);
      await sleep(300);
      await extraShot("a-sheet");
      await click("Save");
      await waitFor(
        "the alarm on the server",
        async () =>
          dbCount("select count(*) from timers where label = ?", alarmLabel) ===
          1,
        60,
      );
      const server = dbAll(
        "select timer_id, timer_kind, timer_state, minute_of_day, next_due_at from timers where label = ?",
        alarmLabel,
      )[0];
      alarmId = String(server?.timer_id);
      writeFileSync(join(EVIDENCE, "db-alarm-set.txt"), JSON.stringify(server));
      // The second device watches while the alarm rings, snoozes and stops.
      startWatch("second-device-watch-alarm.txt", 1500);
      const stop = await waitFor(
        "the alarm ringing on its card",
        () => cardButton(alarmLabel, "Stop"),
        180,
      );
      void stop;
      const ringAt = Date.now();
      await sleep(500);
      return `set for ${time}, rang ${new Date(ringAt).toISOString()}, server ${JSON.stringify(server)}`;
    },
  );

  let snoozedUntilText = "";
  await clause(
    "Snooze on the card: the card says snoozed",
    "alarm-snoozed",
    async () => {
      const snooze = await waitFor("Snooze", () =>
        cardButton(alarmLabel, "Snooze"),
      );
      await wd("POST", session(`/element/${snooze}/click`), {});
      await waitText("Snoozed until", 30);
      snoozedUntilText =
        (await bodyText()).match(/Snoozed until (\d{1,2}[:.]\d{2})/)?.[0] ?? "";
      await sleep(3000);
      ringsAfterFirst = dbCount(
        "select count(*) from notification_timer_rings where timer_id = ?",
        alarmId,
      );
      writeFileSync(
        join(EVIDENCE, "db-alarm-snoozed.txt"),
        JSON.stringify(
          {
            timer: dbAll("select * from timers where timer_id = ?", alarmId),
            ring_notifications: dbAll(
              "select n.notification_id, n.section, r.due_at from notifications n join notification_timer_rings r on r.notification_id = n.notification_id where r.timer_id = ?",
              alarmId,
            ),
            snoozes: dbAll("select * from notification_snoozes"),
          },
          null,
          2,
        ),
      );
      return `${snoozedUntilText}; ring notifications on the server: ${ringsAfterFirst}`;
    },
  );

  if (FAST) {
    clauses.push(
      "the alarm rings again after its real ten minutes: skipped (FAST=1)",
    );
  } else {
    await clause(
      "the snoozed alarm rings again at its real time (ten minutes)",
      "alarm-rings-again",
      async () => {
        const wait = await waitFor(
          "the alarm ringing again",
          () => cardButton(alarmLabel, "Stop"),
          SNOOZE_WAIT_SECONDS + 30,
        );
        void wait;
        return `rang again; ${snoozedUntilText}`;
      },
    );
  }
  if (!FAST) {
    await clause(
      "Stop: the server timer is done, the phone got no second ring",
      "alarm-stopped",
      async () => {
        const stop = await waitFor("Stop", () =>
          cardButton(alarmLabel, "Stop"),
        );
        await wd("POST", session(`/element/${stop}/click`), {});
        await waitFor(
          "the timer done on the server",
          async () =>
            String(
              dbAll(
                "select timer_state from timers where timer_id = ?",
                alarmId,
              )[0]?.timer_state,
            ) === "done",
          60,
        );
        await sleep(3000);
        const ringsNow = dbCount(
          "select count(*) from notification_timer_rings where timer_id = ?",
          alarmId,
        );
        const notes = readFileSync(
          join(EVIDENCE, "second-device-watch-alarm.txt"),
          "utf8",
        );
        const kinds = dbAll(
          "select seq, kind, at from events where record_key = ? order by seq",
          `timer:${alarmId}`,
        );
        writeFileSync(
          join(EVIDENCE, "db-alarm-stopped.txt"),
          JSON.stringify(
            {
              event_log_of_the_alarm: kinds,
              timer: dbAll("select * from timers where timer_id = ?", alarmId),
              ring_notifications: dbAll(
                "select n.notification_id, n.section, r.due_at from notifications n join notification_timer_rings r on r.notification_id = n.notification_id where r.timer_id = ?",
                alarmId,
              ),
            },
            null,
            2,
          ),
        );
        const kindList = kinds.map((one) => String(one.kind));
        for (const wanted of [
          "timer.rang_on_device",
          "timer.snoozed_on_device",
          "timer.stopped",
        ])
          if (!kindList.includes(wanted))
            throw new Error(
              `the server's log of the alarm has no ${wanted}: ${kindList.join(", ")}`,
            );
        if (ringsNow > ringsAfterFirst)
          throw new Error(
            `a ring notification came after the snooze (${ringsAfterFirst} then ${ringsNow})`,
          );
        const notified = notes
          .split("\n")
          .filter((line) => line.startsWith("[second-device] notification "));
        const ofTheAlarm = notified.filter((line) => line.includes(alarmId));
        if (ofTheAlarm.length > 0)
          throw new Error(
            `the second device was sent ${ofTheAlarm.length} notification(s) of the alarm`,
          );
        return `server ring notifications ${ringsAfterFirst} then ${ringsNow}; the watching second device was sent ${ofTheAlarm.length} notification(s) of the alarm (${notified.length} other)`;
      },
    );
  }

  // ---- 3b. The alarm switch: off does not ring and is dimmed, on again is saved
  await clause(
    "an alarm switched off does not ring and is dimmed; on again is saved",
    "alarm-switch",
    async () => {
      const label = "Proof switch";
      const { time, target, timerId } = await setAlarmFromSheet(label);
      await waitFor("the alarm card", async () =>
        (await bodyText()).includes(label),
      );
      await pressToggle(label);
      await waitFor(
        "switched_on = 0 on the server",
        async () => switchedOn(timerId) === 0,
        30,
      );
      await sleep(800);
      await extraShot("a-switch-off");
      // Past its time (and a little more): it did not ring, here or on the server.
      await sleep(Math.max(0, target.getTime() + 15_000 - Date.now()));
      const rang = await cardButton(label, "Stop");
      const reports = dbCount(
        "select count(*) from timer_device_rings where timer_id = ?",
        timerId,
      );
      await extraShot("b-switch-off-after-its-time");
      if (rang || reports > 0)
        throw new Error(
          `the switched-off alarm rang (card ${Boolean(rang)}, ${reports} device ring report(s))`,
        );
      await pressToggle(label);
      await waitFor(
        "switched_on = 1 on the server",
        async () => switchedOn(timerId) === 1,
        30,
      );
      await sleep(800);
      await extraShot("c-switch-on-again");
      return `alarm ${time} switched off: no ring, server switched_on 0; on again: switched_on ${switchedOn(timerId)}`;
    },
  );

  // ---- 3c. A stop from another device ends the ring on the desktop
  await clause(
    "a ringing alarm stopped from the second device leaves the ringing state",
    "remote-stop",
    async () => {
      const label = "Proof remote stop";
      const { timerId } = await setAlarmFromSheet(label);
      await waitFor(
        "the alarm ringing on its card",
        () => cardButton(label, "Stop"),
        180,
      );
      await extraShot("a-ringing");
      const dueAt = await waitFor(
        "the device's ring report on the server",
        async () =>
          dbAll(
            "select due_at from timer_device_rings where timer_id = ?",
            timerId,
          )[0]?.due_at,
        30,
      );
      await secondDevice(
        "second-device-stop.txt",
        "stop",
        timerId,
        String(dueAt),
      );
      await waitFor(
        "the card to leave the ringing state",
        async () => !(await cardButton(label, "Stop")),
        30,
      );
      await sleep(800);
      return `stopped from the second device (due_at ${dueAt}); the card left ringing`;
    },
  );

  // ---- 4. Cut off: one list edit and one timer firing
  let cutTimerId = "";
  await clause(
    "cut off from the server: a list edit and a timer firing work",
    "cut-off",
    async () => {
      await openTimers();
      await newFromMenu("Timer");
      await setField("Minutes", "0");
      await setField("Seconds", "20");
      await setField("Name", "Proof 20s");
      await click("Start");
      await waitFor(
        "the 20 second timer on the server",
        async () =>
          dbCount("select count(*) from timers where label = 'Proof 20s'") ===
          1,
        30,
      );
      cutTimerId = String(
        dbAll("select timer_id from timers where label = 'Proof 20s'")[0]
          ?.timer_id,
      );
      stopWatchers();
      await stopServer();
      const cutAt = Date.now();
      await openList("Shopping");
      const box = await waitFor("the Milk tick", async () =>
        (await itemTicked("Milk")) === null ? null : "yes",
      );
      void box;
      await run("document.querySelector('input[aria-label=\"Milk\"]').click()");
      await waitFor(
        "Milk ticked",
        async () => (await itemTicked("Milk")) === true,
        10,
      );
      await click("Add an item");
      const add = await field("Add an item");
      await wd("POST", session(`/element/${add}/value`), { text: "Eggs" });
      await waitText("Eggs", 10);
      await extraShot("a-list-offline");
      await openTimers();
      await waitFor(
        "the 20 second timer ringing on its card",
        () => cardButton("Proof 20s", "Stop"),
        60,
      );
      await extraShot("b-timer-ringing-offline");
      return `server cut off at ${new Date(cutAt).toISOString()}; Milk ticked and Eggs added in the app; timer ${cutTimerId} rings on the card`;
    },
  );

  // ---- 5. Reconnect: one Eggs, Milk ticked, no second ring
  await clause(
    "reconnecting: one Eggs, Milk ticked, no second ring",
    "reconnected",
    async () => {
      writeFileSync(join(EVIDENCE, "second-device-watch-reconnect.txt"), "");
      // The Stop buttons the app shows while the server is still cut off.
      const preCount = await run<number>(
        `return [...document.querySelectorAll("button")].filter(
           (b) => b.textContent.trim() === "Stop" && b.getBoundingClientRect().height > 0).length`,
      );
      await startServer();
      const startedAt = Date.now();
      startWatch("second-device-watch-reconnect.txt", 120);
      // The page stays on the Timers area: every half second, how many Stop
      // buttons the app shows (one per ringing card). A second ring would be
      // a second episode or two cards at once.
      const stops = () =>
        run<number>(
          `return [...document.querySelectorAll("button")].filter(
             (b) => b.textContent.trim() === "Stop" && b.getBoundingClientRect().height > 0).length`,
        );
      let reconnectSeconds = 0;
      let episodes = preCount > 0 ? 1 : 0;
      let peak = preCount;
      let before = preCount;
      let endedAfterSeconds: number | undefined;
      const timeline: string[] = [];
      for (;;) {
        const now = Date.now();
        const count = await stops();
        if (count > 0 && before === 0) episodes += 1;
        if (count === 0 && before > 0 && endedAfterSeconds === undefined)
          endedAfterSeconds = Math.round((now - startedAt) / 100) / 10;
        before = count;
        peak = Math.max(peak, count);
        timeline.push(`${((now - startedAt) / 1000).toFixed(1)}s:${count}`);
        const synced =
          dbCount(
            "select count(*) from list_items where list_id = ? and item_text = 'Eggs'",
            shoppingId,
          ) === 1 &&
          dbCount(
            "select count(*) from list_items where list_id = ? and item_text = 'Milk' and ticked = 1",
            shoppingId,
          ) === 1;
        if (synced && reconnectSeconds === 0)
          reconnectSeconds = Math.round((now - startedAt) / 1000);
        // Give a duplicate time to show: the outbox is resent, the server rings.
        if (synced && now - startedAt > reconnectSeconds * 1000 + 30_000) break;
        if (now - startedAt > 180_000)
          throw new Error(
            "Eggs and the tick did not reach the server in 180 s",
          );
        await sleep(500);
      }
      writeFileSync(
        join(EVIDENCE, "stop-buttons-timeline.txt"),
        timeline.join("\n"),
      );
      const lists = await secondLists("second-device-read.txt");
      const shopping = lists.find((one) => one.list_id === shoppingId);
      const eggs =
        shopping?.lines.filter((line) => line.item_text === "Eggs") ?? [];
      const milk = shopping?.lines.find((line) => line.item_text === "Milk");
      const rings = dbAll(
        "select n.notification_id, n.section, r.due_at from notifications n join notification_timer_rings r on r.notification_id = n.notification_id where r.timer_id = ?",
        cutTimerId,
      );
      const reports = dbAll(
        "select * from timer_device_rings where timer_id = ?",
        cutTimerId,
      );
      writeFileSync(
        join(EVIDENCE, "db-reconnect.txt"),
        JSON.stringify(
          {
            lines: shopping?.lines,
            ring_notifications_of_the_20s_timer: rings,
            device_ring_reports: reports,
            timer: dbAll("select * from timers where timer_id = ?", cutTimerId),
          },
          null,
          2,
        ),
      );
      await extraShot("a-timers-after");
      if (eggs.length !== 1)
        throw new Error(`the second device reads Eggs ${eggs.length} times`);
      if (!milk?.ticked)
        throw new Error("Milk is not ticked on the second device");
      if (rings.length > 0)
        throw new Error(
          `${rings.length} ring notification(s) of the 20 s timer reached people`,
        );
      const watched = readFileSync(
        join(EVIDENCE, "second-device-watch-reconnect.txt"),
        "utf8",
      )
        .split("\n")
        .filter((line) => line.startsWith("[second-device] notification "));
      const ringsOfIt = watched.filter((line) => line.includes(cutTimerId));
      if (ringsOfIt.length > 0)
        throw new Error(
          `the second device was sent ${ringsOfIt.length} notification(s) of the 20 s timer`,
        );
      if (peak > 1 || episodes > 1)
        throw new Error(
          `the app showed ${episodes} ring episode(s), at most ${peak} Stop button(s) at once`,
        );
      if (endedAfterSeconds !== undefined || before !== 1)
        throw new Error(
          `the offline-rung card did not stay ringing after the reconnect (left ringing after ${endedAfterSeconds}s, ${before} Stop button(s) at the end)`,
        );
      await openLists();
      await openList("Shopping");
      return `reconnected in about ${reconnectSeconds}s; second device reads Eggs once, Milk ticked; 0 ring notifications; ${reports.length} device ring report(s); the app showed ${episodes} ring episode(s), at most ${peak} Stop button(s) at once${endedAfterSeconds === undefined ? "" : `; the card left the ringing state ${endedAfterSeconds}s after the server came back`}`;
    },
  );
  // The 20 second timer is stopped, so the later pictures are quiet.
  await clause(
    "the offline-rung card still rings, and Stop ends it",
    "stop-after-reconnect",
    async () => {
      await openTimers();
      // The card is drawn again every second: find and press in one go, again if it was replaced.
      await waitFor("Stop on the 20 s card", async () => {
        const stop = await cardButton("Proof 20s", "Stop");
        if (!stop) return false;
        try {
          await run("arguments[0].click()", { [ELEMENT]: stop });
          return true;
        } catch {
          return false;
        }
      });
      await waitFor(
        "the card no longer ringing",
        async () => !(await cardButton("Proof 20s", "Stop")),
        10,
      );
      await sleep(1500);
    },
  );

  // ---- 6. Dark theme pair
  await clause(
    "the lists and the timers area in the dark theme",
    "dark-lists",
    async () => {
      await setTheme("dark");
      await openList("Shopping");
      await sleep(800);
      await extraShot("a-dark-lists");
      await openTimers();
      await sleep(800);
      await extraShot("b-dark-timers");
      await setTheme("light");
      await sleep(500);
    },
  );

  // ---- 7. A newer layout sent by the server replaces the bundled one
  await clause(
    "a newer timers layout (v3) from the server replaces the bundled one",
    "layout-v3",
    async () => {
      await stopServer();
      const fixture = join(
        REPO,
        "packages/screens/layouts/fixtures/timers-v3.json",
      );
      const database = new Database(DB);
      const columns = database.query("pragma table_info(screen_layouts)").all();
      writeFileSync(
        join(EVIDENCE, "db-screen-layouts-columns.txt"),
        JSON.stringify(columns),
      );
      const layout = JSON.parse(readFileSync(fixture, "utf8")) as {
        screen: string;
        layout_version: number;
        min_a2ui_catalog: number;
        a2ui_layout: unknown;
      };
      database
        .query(
          "insert into screen_layouts (screen, layout_version, min_a2ui_catalog, a2ui_layout_json, published_at) values (?, ?, ?, ?, ?) on conflict(screen) do update set layout_version = excluded.layout_version, min_a2ui_catalog = excluded.min_a2ui_catalog, a2ui_layout_json = excluded.a2ui_layout_json, published_at = excluded.published_at",
        )
        .run(
          layout.screen,
          layout.layout_version,
          layout.min_a2ui_catalog,
          JSON.stringify(layout.a2ui_layout),
          Date.now(),
        );
      const stored = database
        .query("select screen, layout_version from screen_layouts")
        .all();
      database.close();
      writeFileSync(
        join(EVIDENCE, "db-screen-layouts.txt"),
        JSON.stringify(stored),
      );
      await startServer();
      // The app reconnects, asks for newer layouts, and the area draws the new one.
      await waitFor(
        "the v3 layout drawn",
        async () => {
          await openLists();
          await openTimers();
          return (await bodyText()).includes("Timers from the server");
        },
        180,
      );
      return `screen_layouts now ${JSON.stringify(stored)}`;
    },
  );

  // ---- 8. Pin list, and still pinned after the app restarts
  await clause(
    "Pin list puts Shopping on the bar and it opens that list",
    "pinned",
    async () => {
      await openList("Shopping");
      await click("List menu");
      await click("Pin list");
      await sleep(600);
      await extraShot("a-choosing-slot");
      // The bar goes into its change mode: a touch on slot 4 puts the list there.
      await click("Slot 4, Chat");
      await sleep(800);
      await waitFor("Shopping on the bar", () =>
        first(clickableXpath("Shopping")),
      );
      await extraShot("b-on-the-bar");
      // The bar's entry opens that list.
      await openTimers();
      await click("Shopping");
      await waitFor(
        "the list open from the bar",
        () =>
          run<boolean>(
            `return [...document.querySelectorAll("h1")].some(
             (h) => h.textContent.trim() === "Shopping" && h.getBoundingClientRect().height > 0)`,
          ),
        15,
      );
      await waitText("Milk", 15);
      // The save goes to the server through the outbox: give it a moment.
      await waitFor(
        "the pinned slot on the server",
        async () =>
          JSON.stringify(dbAll("select * from device_pinned_areas")).includes(
            shoppingId,
          ),
        30,
      ).catch(() => {});
      const saved = dbAll("select * from device_pinned_areas");
      writeFileSync(
        join(EVIDENCE, "db-pinned-areas.txt"),
        JSON.stringify(saved, null, 2),
      );
      if (!JSON.stringify(saved).includes(shoppingId))
        throw new Error(
          `the server holds no pinned slot for ${shoppingId}: ${JSON.stringify(saved)}`,
        );
      return `server device_pinned_areas ${JSON.stringify(saved)}`;
    },
  );

  await clause(
    "the app restarted: Shopping is still pinned",
    "pinned-after-restart",
    async () => {
      await wd("DELETE", session(""));
      sessionId = "";
      await sleep(3000);
      await startSession();
      await setTheme("light");
      await waitText(`Talk to ${ASSISTANT}`, 90);
      try {
        await waitFor(
          "Shopping still on the bar",
          () => first(clickableXpath("Shopping")),
          60,
        );
      } catch (error) {
        // Evidence for the report: what the core hands the page when it reads the setting.
        await run(
          `window.__bridgeSeen = [];
         const I = window.__TAURI_INTERNALS__;
         const handler = I.transformCallback((event) => {
           try { window.__bridgeSeen.push(JSON.parse(String(event.payload))); } catch {}
         });
         I.invoke("plugin:event|listen", { event: "heem-bridge:message", target: { kind: "Any" }, handler }).then(() => {
           I.invoke("bridge_send", { message: JSON.stringify({ type: "device_copy.settings_read", id: 99999, body: {} }) });
         });`,
        ).catch(() => {});
        await sleep(3000);
        const seen = await run<unknown[]>(
          "return window.__bridgeSeen || []",
        ).catch(() => []);
        writeFileSync(
          join(EVIDENCE, "probe-settings-read-after-restart.json"),
          JSON.stringify(seen, null, 2),
        );
        throw error;
      }
      await click("Shopping");
      await waitText("Milk", 20);
    },
  );

  // ---- 9. Make private
  await clause(
    "Make private moves Weekend to the person's log",
    "private",
    async () => {
      await openList("Weekend");
      await click("List menu");
      await click("Make private");
      await waitFor(
        "the list owned on the server",
        async () =>
          dbCount(
            "select count(*) from lists where list_name = 'Weekend' and owner_person_id = ?",
            ADMIN_PERSON,
          ) === 1,
        60,
      );
      const moves = dbAll("select * from list_moves");
      writeFileSync(
        join(EVIDENCE, "db-list-moves.txt"),
        JSON.stringify(moves, null, 2),
      );
      // What a second client of the household sees: the list leaves the household log.
      const weekendId = serverListId("Weekend");
      const watched = await secondDevice(
        "second-device-after-private.txt",
        "watch",
        "8",
      );
      const left = watched
        .split("\n")
        .some(
          (line) =>
            line.includes('"list.moved_out"') && line.includes(weekendId),
        );
      if (!left)
        throw new Error(
          "the household log holds no list.moved_out for Weekend",
        );
      await sleep(500);
      return `list_moves ${JSON.stringify(moves)}; household log has list.moved_out for ${weekendId} (no second person was set up: the check is the server rows and the household log)`;
    },
  );

  // ---- 11. The held-row menu and the item menu dim the page
  const holdAt = (selector: string, text: string, without?: string) =>
    run<boolean>(
      `const [selector, text, without] = arguments;
       const target = [...document.querySelectorAll(selector)].find(
         (n) => n.getBoundingClientRect().height > 0 && n.textContent.includes(text)
           && !(without && n.textContent.includes(without)));
       if (!target) return false;
       const box = target.getBoundingClientRect();
       target.dispatchEvent(new MouseEvent("contextmenu", {
         bubbles: true, cancelable: true,
         clientX: box.left + box.width / 2, clientY: box.top + box.height / 2,
       }));
       return true;`,
      selector,
      text,
      without ?? null,
    );
  const pressEscape = () =>
    wd("POST", session("/actions"), {
      actions: [
        {
          type: "key",
          id: "keyboard",
          actions: [
            { type: "keyDown", value: "" },
            { type: "keyUp", value: "" },
          ],
        },
      ],
    });
  await clause(
    "the item menu and the held-row menu",
    "held-menus",
    async () => {
      await openList("Shopping");
      await waitText("Eggs", 15);
      await waitFor("the item held", () => holdAt("[data-item-id]", "Eggs"));
      await waitFor("the item menu", () => first(clickableXpath("Delete")));
      await sleep(600);
      await extraShot("a-item-menu-wide");
      await pressEscape();
      await sleep(500);
      // The held row lives on the narrow page: a phone-width window.
      await wd("POST", session("/window/rect"), {
        x: 0,
        y: 0,
        width: 500,
        height: 800,
      });
      await sleep(1500);
      await click("Shopping");
      await waitText("Eggs", 15);
      await click("Lists");
      await waitFor("the held row", () =>
        holdAt("[data-list-id]", "Shopping", "0 items"),
      );
      await waitFor("the row menu", () => first(clickableXpath("Pin list")));
      await sleep(600);
      await extraShot("b-row-menu-narrow");
      await pressEscape();
      await sleep(500);
      await wd("POST", session("/window/rect"), {
        x: 0,
        y: 0,
        width: 1280,
        height: 800,
      });
      await sleep(1000);
    },
  );

  void deviceId;
  void copyFileSync;
}

try {
  await main();
} catch (error) {
  console.error(`[drive] stopped: ${String(error)}`);
  try {
    await screenshot("99-stopped");
  } catch {}
  clauses.push(`stopped: ${String(error)}`);
  failedClauses += 1;
} finally {
  writeFileSync(join(EVIDENCE, "drive-clauses.txt"), `${clauses.join("\n")}\n`);
  stopWatchers();
  if (sessionId) await wd("DELETE", session("")).catch(() => {});
  if (failedClauses > 0) process.exitCode = 1;
  process.exit(process.exitCode ?? 0);
}
