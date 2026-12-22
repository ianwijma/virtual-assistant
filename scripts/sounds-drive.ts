/// <reference types="node" />
// The desktop half of the "Sounds and vibration" proof. Run by
// scripts/desktop-screens-proof.sh with DRIVE=1 SCENARIO=sounds, which starts
// the server, the stub AI, Xvfb, tauri-driver, and a null sink the app alone
// plays on (the machine's default sink is never changed).
//
// The real app is driven through tauri-driver: the switches are clicked in the
// settings page, the call is started with its button, and the notification
// comes from the second device over the server. What the app plays is
// recorded from the null sink's monitor with parecord, and judged from the
// samples (scripts/sounds-recording.ts), never from a log.
//
//   DRIVER_URL, APP_BINARY, EVIDENCE, MAIL_DIR, EMAIL, DEVICE_NAME, HTTPS_PORT,
//   ADMIN_FILE, REPO, DB, DATA, LOG, SERVER_PID_FILE, TITLE_FILE, STUB_PORT
//   SINK            the null sink's name (its monitor is recorded)
import { Database } from "bun:sqlite";
import { spawn, spawnSync } from "node:child_process";
import {
  appendFileSync,
  closeSync,
  openSync,
  readdirSync,
  readFileSync,
  writeFileSync,
} from "node:fs";
import net from "node:net";
import { basename, join } from "node:path";
import {
  type Analysis,
  analyse,
  decode,
  MATCH,
  mainFrequency,
} from "./sounds-recording";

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
const REPO = env("REPO");
const DB = env("DB");
const DATA = env("DATA");
const LOG = env("LOG");
const SERVER_PID_FILE = env("SERVER_PID_FILE");
const TITLE_FILE = env("TITLE_FILE");
const STUB_PORT = env("STUB_PORT", "11434");
const SINK = env("SINK", "heem_proof");
const ASSISTANT = env("ASSISTANT_NAME", "Heem");
const NOTIFICATION_WAV = join(REPO, "packages/assets/sounds/notification.wav");
const LISTENING_WAV = join(REPO, "packages/assets/sounds/listening.wav");
const REFERENCES = { notification: NOTIFICATION_WAV, listening: LISTENING_WAV };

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
  await clickHandle(handle);
}

/** A real click, after scrolling the element into view (the settings page is wider than the window). */
async function clickHandle(handle: Handle) {
  await run(
    "arguments[0].scrollIntoView({ block: 'center', inline: 'center' })",
    { [ELEMENT]: handle },
  );
  await wd("POST", session(`/element/${handle}/click`), {});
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

// ---- What the core hands the page

async function recordBridgeMessages() {
  await run(
    `window.__bridgeSeen = [];
     if (window.__bridgeListening) return;
     window.__bridgeListening = true;
     const I = window.__TAURI_INTERNALS__;
     const handler = I.transformCallback((event) => {
       try { window.__bridgeSeen.push(JSON.parse(String(event.payload))); } catch {}
     });
     I.invoke("plugin:event|listen", { event: "heem-bridge:message", target: { kind: "Any" }, handler });`,
  );
}

type Seen = { type?: string; body?: Record<string, unknown> };
const bridgeSeen = () =>
  run<Seen[]>("return window.__bridgeSeen || []").catch(() => [] as Seen[]);
const voiceStates = async () =>
  (await bridgeSeen())
    .filter((message) => message.type === "voice.state")
    .map(
      (message) =>
        `${message.body?.state}${message.body?.muted ? "(muted)" : ""}`,
    );
/** The states in order, a repeat of the same one written once. */
const stateOrder = async () =>
  (await voiceStates()).filter((state, i, all) => state !== all[i - 1]);
const deliveries = async () =>
  (await bridgeSeen()).filter(
    (message) => message.type === "notifications.delivered",
  );

// ---- The server, the stub and the second device

function runBun(args: string[], output: string): Promise<number> {
  return new Promise((resolve) => {
    const child = spawn("bun", args, { cwd: REPO });
    child.stdout.on("data", (chunk) => appendFileSync(output, chunk));
    child.stderr.on("data", (chunk) => appendFileSync(output, chunk));
    child.on("close", (code) => resolve(code ?? 1));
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

function deviceId(): string {
  const database = new Database(DB, { readonly: true });
  try {
    const row = database
      .query("select device_id from devices where device_name = ?")
      .get(DEVICE_NAME) as { device_id: string } | null;
    return row?.device_id ?? "";
  } finally {
    database.close();
  }
}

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

async function stopServer() {
  const pid = Number(readFileSync(SERVER_PID_FILE, "utf8").trim());
  process.kill(pid, "SIGTERM");
  for (let i = 0; i < 100 && pidAlive(pid); i++) await sleep(100);
  if (pidAlive(pid)) process.kill(pid, "SIGKILL");
  await waitFor("the server to be down", async () => !(await serverUp()), 30);
}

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
}

let notifications = 0;
/** A typed turn from the second device: the stub AI answers it with one notification. */
async function sendNotification(title: string) {
  writeFileSync(TITLE_FILE, title);
  // The stub starts armed for one; every later one is armed here.
  if (notifications > 0)
    await fetch(`http://127.0.0.1:${STUB_PORT}/arm`).catch(() => {});
  notifications += 1;
  const code = await runBun(
    [
      "scripts/proof-second-device.ts",
      HTTPS_PORT,
      ADMIN_FILE,
      "notify",
      `send me a notification (${title})`,
    ],
    join(EVIDENCE, "second-device-notify.txt"),
  );
  if (code !== 0) throw new Error(`the second device exited ${code}`);
}

// ---- Recording and judging

const results: string[] = [];
let failed = 0;
function clause(name: string, ok: boolean, note: string) {
  const line = `${name}: ${ok ? "ok" : "failed"} (${note})`;
  if (!ok) failed += 1;
  results.push(line);
  console.log(`[clause] ${line}`);
  writeFileSync(join(EVIDENCE, "drive-clauses.txt"), `${results.join("\n")}\n`);
}

const referenceFrequency = {
  notification: mainFrequency(decode(NOTIFICATION_WAV)),
  listening: mainFrequency(decode(LISTENING_WAV)),
};
const referenceSeconds = {
  notification: decode(NOTIFICATION_WAV).length / 16000,
  listening: decode(LISTENING_WAV).length / 16000,
};

type Recorded = { file: string; analysis: Analysis; result: string };

/** Records the null sink's monitor while `action` runs and for `tail` seconds after. */
async function record(
  name: string,
  tail: number,
  action: () => Promise<unknown>,
): Promise<Recorded> {
  const file = join(EVIDENCE, `rec-${name}.wav`);
  const recorder = spawn(
    "parecord",
    [
      "-d",
      `${SINK}.monitor`,
      "--file-format=wav",
      "--rate=16000",
      "--channels=1",
      file,
    ],
    { stdio: "ignore" },
  );
  // A recorder that cannot start, or ends before it is stopped, fails the run
  // at once: nothing is recorded, and waiting for its `close` would hang.
  let stopping = false;
  const died = new Promise<never>((_, reject) => {
    recorder.on("error", (error) =>
      reject(new Error(`parecord failed: ${error.message}`)),
    );
    recorder.on("exit", (code, signal) => {
      if (!stopping)
        reject(
          new Error(
            `parecord ended early (code ${code}, signal ${signal}) for ${name}`,
          ),
        );
    });
  });
  died.catch(() => {});
  try {
    await Promise.race([
      died,
      (async () => {
        await sleep(1000);
        await action();
        await sleep(tail * 1000);
      })(),
    ]);
  } finally {
    stopping = true;
    if (recorder.exitCode === null && recorder.signalCode === null) {
      const ended = new Promise((resolve) => recorder.once("exit", resolve));
      recorder.kill("SIGINT");
      await ended;
    }
  }
  const analysis = analyse(file, REFERENCES);
  const found = (kind: keyof typeof REFERENCES) => {
    const hits = analysis.matches[kind].filter((m) => m.correlation >= MATCH);
    const where = hits.map(
      (m) => ` @${m.at.toFixed(1)}s=${m.correlation.toFixed(2)}`,
    );
    return `${kind} ${hits.length}${where.join("")}`;
  };
  const sounds = analysis.segments.map((s) => ({
    at: s.start,
    s: s.seconds,
    hz: s.frequency,
  }));
  const result =
    `${analysis.seconds.toFixed(1)} s recorded, peak ${analysis.peak.toFixed(3)}; ` +
    `${analysis.segments.length} sound(s) ${JSON.stringify(sounds)}; ` +
    `WAV matches (correlation >= ${MATCH}): ${found("notification")}, ${found("listening")}`;
  writeFileSync(join(EVIDENCE, `rec-${name}.json`), JSON.stringify(analysis));
  return { file, analysis, result };
}

const matches = (recorded: Recorded, kind: keyof typeof REFERENCES) =>
  recorded.analysis.matches[kind].filter((m) => m.correlation >= MATCH);

/** Exactly one sound, and it is the right WAV (length, main frequency, correlation). */
function judgeOne(recorded: Recorded, kind: keyof typeof REFERENCES) {
  const other = kind === "notification" ? "listening" : "notification";
  const { segments } = recorded.analysis;
  const lengthOk = (s: number) => Math.abs(s - referenceSeconds[kind]) < 0.1;
  const frequencyOk = (hz: number) =>
    Math.abs(hz - referenceFrequency[kind]) <= 40;
  const speechFree = segments.length === 1; // the notification steps hold no speech
  const right =
    matches(recorded, kind).length === 1 &&
    matches(recorded, other).length === 0;
  const shape =
    kind === "listening" ||
    (speechFree &&
      lengthOk(segments[0].seconds) &&
      frequencyOk(segments[0].frequency));
  return right && shape;
}

const silent = (recorded: Recorded) =>
  recorded.analysis.segments.length === 0 && recorded.analysis.peak < 0.002;

// ---- The real switches

async function openSettings() {
  await run(
    `window.dispatchEvent(new KeyboardEvent("keydown", { key: ",", ctrlKey: true, bubbles: true }));`,
  );
  await click("Sound");
}

/** Sets a switch of the Sound group by its row, saves, and leaves the settings. */
async function setSwitch(label: string, on: boolean) {
  await openSettings();
  const toggle = await waitFor(`the switch "${label}"`, () =>
    first(`//button[@role='switch' and @aria-label=${quote(label)}]`),
  );
  const now = await run<string>(
    "return arguments[0].getAttribute('aria-checked')",
    { [ELEMENT]: toggle },
  );
  if ((now === "true") !== on) {
    await clickHandle(toggle);
    await click("Save");
  }
  await sleep(3000);
  await screenshot(`switch-${label.replace(/\W+/g, "-")}-${on ? "on" : "off"}`);
  await run(
    `document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));`,
  );
  await waitFor(
    "the settings to close",
    async () => !(await first("//*[@aria-label='Settings groups']")),
    15,
  );
}

async function startCall() {
  await click("Assistant");
  await click(`Talk to ${ASSISTANT}`);
  await waitFor("the call controls", () => first(clickableXpath("End")), 30);
}

async function endCall() {
  await click("End");
  await waitFor(
    "the call to be over",
    async () => !(await first(clickableXpath("End"))),
    20,
  );
}

/** The sinks and the streams on them: the app's streams must be on the null sink only. */
function sinkInputs(): string {
  const pactl = (...args: string[]) =>
    spawnSync("pactl", args, { encoding: "utf8" }).stdout;
  return `sinks (id, name):\n${pactl("list", "short", "sinks")}\nstreams (id, sink id, client):\n${pactl("list", "short", "sink-inputs")}`;
}

/**
 * Both output streams of the app (the reply's speaker and the own sounds') must
 * sit on the proof sink, or a step that expects silence would pass on an app
 * that plays somewhere else. Throws, so the run stops, when they do not.
 */
function assertAppStreamsOnProofSink() {
  type Listed = {
    index: number;
    name?: string;
    sink?: number;
    properties?: Record<string, unknown>;
  };
  const pactl = (...args: string[]) =>
    JSON.parse(
      spawnSync("pactl", ["-f", "json", ...args], { encoding: "utf8" })
        .stdout || "[]",
    ) as Listed[];
  const sink = pactl("list", "sinks").find((s) => s.name === SINK);
  if (!sink) throw new Error(`the proof sink ${SINK} does not exist`);
  const binary = basename(APP_BINARY);
  const app = pactl("list", "sink-inputs").filter((input) => {
    const p = input.properties ?? {};
    return [p["application.process.binary"], p["application.name"]].some(
      (name) => typeof name === "string" && name.includes(binary),
    );
  });
  const where = app.map(
    (input) =>
      `${input.index}->${input.sink}${input.sink === sink.index ? "" : " (WRONG)"}`,
  );
  writeFileSync(
    join(EVIDENCE, "app-streams-routing.txt"),
    `proof sink ${SINK} is ${sink.index}; the app's streams: ${where.join(", ") || "none"}\n`,
  );
  if (app.length < 2 || app.some((input) => input.sink !== sink.index)) {
    throw new Error(
      `the app's two output streams are not both on ${SINK}: ${where.join(", ") || "none found"}`,
    );
  }
}

// ---- The walk

async function main() {
  await startSession();
  await sleep(2000);
  await screenshot("00-app-started");

  // Set-up: the app pairs with the real server as a personal device.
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
  await recordBridgeMessages();
  await screenshot("01-paired");

  // A notification goes to the person's phone only, unless a rule names this
  // desktop. The server reads its settings about once a minute.
  const routeStart = Date.now();
  await runBun(
    [
      "scripts/proof-second-device.ts",
      HTTPS_PORT,
      ADMIN_FILE,
      "route",
      deviceId(),
    ],
    join(EVIDENCE, "second-device-route.txt"),
  );
  await sleep(Math.max(0, routeStart + 70_000 - Date.now()));
  writeFileSync(
    join(EVIDENCE, "sink-inputs-before.txt"),
    `default sink untouched; the app's streams:\n${sinkInputs()}\n`,
  );
  assertAppStreamsOnProofSink();

  // 1. A notification, other sounds on (the default): one sound.
  const one = await record("1-notification", 5, async () => {
    await sendNotification("Sounds proof one");
    await waitText("Sounds proof one", 60);
  });
  clause(
    "notification, other sounds on: one sound, the notification WAV",
    judgeOne(one, "notification"),
    one.result,
  );
  await screenshot("02-notification-card");
  writeFileSync(
    join(EVIDENCE, "sink-inputs-during.txt"),
    `after the sound (a stream may linger):\n${sinkInputs()}\n`,
  );

  // 1b. The same with the window unmapped.
  spawnSync("xdotool", ["search", "--name", "^Heem$", "windowunmap"]);
  await sleep(1000);
  const seenBefore = (await deliveries()).length;
  const unmapped = await record("1b-unmapped", 5, async () => {
    await sendNotification("Sounds proof unmapped");
    await waitFor(
      "the delivery to reach the page",
      async () => (await deliveries()).length > seenBefore,
      60,
    );
  });
  spawnSync("xdotool", ["search", "--name", "^Heem$", "windowmap"]);
  clause(
    "notification with the window unmapped: one sound",
    judgeOne(unmapped, "notification"),
    unmapped.result,
  );

  // 2. App and server restarted: nothing is replayed.
  const restarted = await record("2-restart", 12, async () => {
    await wd("DELETE", session(""));
    sessionId = "";
    await stopServer();
    await startServer();
    await sleep(3000);
    await startSession();
    await waitText(`Talk to ${ASSISTANT}`, 90);
    await recordBridgeMessages();
  });
  const resent = (await deliveries()).length;
  clause(
    "app and server restarted: no sound replayed",
    silent(restarted),
    `${restarted.result}; deliveries the page saw again after the restart: ${resent}`,
  );

  // The restarted app is a new process: its streams are checked again before
  // the steps that expect silence.
  assertAppStreamsOnProofSink();

  // 3. Other sounds off by its real switch: silence.
  await setSwitch("Other sounds", false);
  const off = await record("3-other-sounds-off", 5, async () => {
    await sendNotification("Sounds proof off");
    await waitText("Sounds proof off", 60);
  });
  clause(
    "other sounds off by its switch, notification: silence (the card still shows)",
    silent(off),
    off.result,
  );

  // 4. A call at the defaults (conversation sounds off): no tone.
  await recordBridgeMessages();
  const defaults = await record("4-call-defaults", 6, async () => {
    await startCall();
    await waitFor(
      "the server's voice.state listening",
      async () => (await voiceStates()).includes("listening"),
      30,
    );
    await sleep(500);
    writeFileSync(
      join(EVIDENCE, "sink-inputs-in-call.txt"),
      `during the call:\n${sinkInputs()}\n`,
    );
  });
  const states4 = (await stateOrder()).join(" > ");
  clause(
    "call at the defaults: no tone",
    silent(defaults) || matches(defaults, "listening").length === 0,
    `${defaults.result}; voice.state seen: ${states4}`,
  );
  await endCall();
  await sleep(2000);

  // 5. Conversation sounds on by its real switch: one tone at the start, none after an answer.
  await setSwitch("Sounds of a conversation", true);
  await recordBridgeMessages();
  const call = await record("5-call-tone", 5, async () => {
    await startCall();
    await waitFor(
      "the server's voice.state listening",
      async () => (await voiceStates()).includes("listening"),
      30,
    );
  });
  const states5 = (await stateOrder()).join(" > ");
  clause(
    "conversation sounds on, call started: exactly one listening tone",
    judgeOne(call, "listening"),
    `${call.result}; voice.state seen: ${states5}`,
  );
  await screenshot("03-call");

  const answered = await record("6-after-answer", 6, async () => {
    await click("Chat");
    await typeInto(`Message ${ASSISTANT}`, "hello");
    const box = await field(`Message ${ASSISTANT}`);
    await wd("POST", session(`/element/${box}/value`), { text: "" });
    await waitText("Glad to help", 60);
    // The reply is spoken; let it play out.
    await sleep(8000);
  });
  const order6 = await stateOrder();
  // The stub's typed turn may end the call's turn at idle: then the return to
  // listening after an answer is not exercised here (the unit test holds it).
  const returned = order6
    .slice(order6.indexOf("thinking"))
    .includes("listening");
  clause(
    "after a typed answer: no second tone",
    matches(answered, "listening").length === 0 && order6.includes("thinking"),
    `${answered.result}; voice.state in order: ${order6.join(" > ")}; ` +
      (returned
        ? "the state returned to listening and played nothing"
        : "the state did NOT return to listening after the answer, so that edge is not exercised here"),
  );
  await endCall().catch(() => {});

  writeFileSync(join(EVIDENCE, "drive-clauses.txt"), `${results.join("\n")}\n`);
  if (failed > 0) process.exitCode = 1;
}

try {
  await main();
} catch (error) {
  console.error(`[drive] stopped: ${String(error)}`);
  try {
    await screenshot("99-stopped");
  } catch {}
  writeFileSync(
    join(EVIDENCE, "drive-clauses.txt"),
    `${results.join("\n")}\nstopped: ${String(error)}\n`,
  );
  process.exitCode = 1;
} finally {
  if (sessionId) await wd("DELETE", session("")).catch(() => {});
}
