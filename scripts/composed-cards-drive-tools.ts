/// <reference types="node" />
// What the steps of the composed cards drive are written with: a minimal W3C
// WebDriver client for the app (through tauri-driver), the server's own
// connection, the server's stop and start, and the clauses.
// scripts/composed-cards-proof.sh sets the environment.
import { type ChildProcess, spawn } from "node:child_process";
import { openSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

export const env = (name: string): string => {
  const value = process.env[name];
  if (value === undefined) throw new Error(`${name} is not set`);
  return value;
};

export const EVIDENCE = env("EVIDENCE");
export const HTTPS_PORT = env("HTTPS_PORT");

const ELEMENT = "element-6066-11e4-a52e-4f735466cecf";
export const KEYS = { control: "\uE009", enter: "\uE007", escape: "\uE00C" };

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
    await sleep(300);
  }
  throw new Error(`timed out waiting for ${what} ${last}`.trim());
}

// ---- The app, over WebDriver

let sessionId = "";

export async function wd<T = unknown>(
  method: string,
  path: string,
  body?: unknown,
): Promise<T> {
  const response = await fetch(`${env("DRIVER_URL")}${path}`, {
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

export const session = (path: string) => `/session/${sessionId}${path}`;

export async function openApp() {
  const value = await wd<{ sessionId: string }>("POST", "/session", {
    capabilities: {
      alwaysMatch: {
        browserName: "wry",
        "tauri:options": { application: env("APP_BINARY") },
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

export async function closeApp() {
  if (sessionId) await wd("DELETE", session("")).catch(() => {});
  sessionId = "";
}

export type Handle = string;

/** An element as a script's argument. */
export const element = (handle: Handle) => ({ [ELEMENT]: handle });

export async function findAll(using: "css selector" | "xpath", value: string) {
  const found = await wd<Record<string, string>[]>(
    "POST",
    session("/elements"),
    { using, value },
  );
  return found.map((one) => one[ELEMENT]);
}

export const run = <T>(script: string, ...args: unknown[]) =>
  wd<T>("POST", session("/execute/sync"), { script, args });

/** The first displayed element of an xpath, or null. */
export async function first(xpath: string): Promise<Handle | null> {
  for (const handle of await findAll("xpath", xpath)) {
    if (await wd<boolean>("GET", session(`/element/${handle}/displayed`)))
      return handle;
  }
  return null;
}

const quote = (text: string) =>
  text.includes("'")
    ? `concat('${text.split("'").join(`',"'",'`)}')`
    : `'${text}'`;

/** A clickable thing by its visible text or aria-label. */
export const clickableXpath = (text: string) =>
  `(//button|//a|//*[@role='button' or @role='tab' or @role='menuitem' or @role='radio' or @role='option'])` +
  `[normalize-space(.)=${quote(text)} or @aria-label=${quote(text)}]`;

export const clickHandle = (handle: Handle) =>
  wd("POST", session(`/element/${handle}/click`), {});

export async function click(text: string) {
  await clickHandle(
    await waitFor(`"${text}" to be there`, () => first(clickableXpath(text))),
  );
}

export const sendKeys = (handle: Handle, text: string) =>
  wd("POST", session(`/element/${handle}/value`), { text });

/** Types into a field named by its label, aria-label or placeholder. */
export async function typeInto(label: string, text: string) {
  const q = quote(label);
  const handle = await waitFor(`the field "${label}"`, () =>
    first(
      `//input[@aria-label=${q} or @placeholder=${q}]` +
        `|//label[normalize-space(.)=${q}]/following::input[1]` +
        `|//textarea[@aria-label=${q} or @placeholder=${q}]`,
    ),
  );
  await clickHandle(handle);
  await sendKeys(handle, text);
}

const actions = (source: object) =>
  wd("POST", session("/actions"), { actions: [source] });

/** Keys pressed together on the keyboard, then let go. */
export const pressKeys = (...keys: string[]) =>
  actions({
    type: "key",
    id: "keyboard",
    actions: [
      ...keys.map((value) => ({ type: "keyDown", value })),
      ...keys.toReversed().map((value) => ({ type: "keyUp", value })),
    ],
  });

/** A pointer's click at a place in the window. */
export const clickAt = (x: number, y: number) =>
  actions({
    type: "pointer",
    id: "mouse",
    actions: [
      {
        type: "pointerMove",
        duration: 0,
        x: Math.round(x),
        y: Math.round(y),
      },
      { type: "pointerDown", button: 0 },
      { type: "pointerUp", button: 0 },
    ],
  });

/** A turn of the mouse wheel over a place; a negative amount goes up. */
export const wheel = (x: number, y: number, deltaY: number) =>
  actions({
    type: "wheel",
    id: "wheel",
    actions: [{ type: "scroll", x, y, deltaX: 0, deltaY }],
  });

export const bodyText = () => run<string>("return document.body.innerText");

export async function waitText(text: string, seconds = 30) {
  await waitFor(
    `the text "${text}"`,
    async () => (await bodyText()).includes(text),
    seconds,
  );
}

export async function screenshot(name: string) {
  if (!sessionId) return;
  const png = await wd<string>("GET", session("/screenshot"));
  writeFileSync(join(EVIDENCE, `${name}.png`), Buffer.from(png, "base64"));
}

// ---- The admin's device, over the server's own connection

type Body = Record<string, unknown>;
type Envelope = { type: string; id: number; re?: number; body: Body };

/** Asks the server one thing as the admin device that proof-setup.ts kept. */
export async function withDevice<T>(
  work: (
    ask: (type: string, body: Body, answer: string) => Promise<Body>,
  ) => Promise<T>,
): Promise<T> {
  const admin = JSON.parse(readFileSync(env("ADMIN_FILE"), "utf8")) as {
    credential: string;
  };
  // Bun: trust the server's own authority.
  const socket = new WebSocket(`wss://localhost:${HTTPS_PORT}/connection`, {
    tls: { rejectUnauthorized: false },
  } as unknown as string[]);
  const inbox: Envelope[] = [];
  let next = 1;
  await new Promise<void>((resolve, reject) => {
    socket.onopen = () => resolve();
    socket.onerror = () => reject(new Error("no connection to the server"));
  });
  socket.onmessage = (event) => {
    if (typeof event.data === "string") inbox.push(JSON.parse(event.data));
  };
  const ask = async (type: string, body: Body, answer: string) => {
    const id = next++;
    socket.send(JSON.stringify({ type, id, body }));
    const reply = await waitFor(answer, async () =>
      inbox.find((message) => message.re === id),
    );
    if (reply.type !== answer)
      throw new Error(
        `${type}: wanted ${answer}, got ${reply.type} ${JSON.stringify(reply.body)}`,
      );
    return reply.body;
  };
  try {
    await ask(
      "session.hello",
      {
        version: { major: 1, minor: 0 },
        app_version: "proof",
        credential: admin.credential,
        capabilities: {},
      },
      "session.welcome",
    );
    return await work(ask);
  } finally {
    socket.close();
  }
}

// ---- The server, stopped and started again

/** The server the script started, until this drive starts its own. */
let serverPid = Number(env("SERVER_PID"));
let ownServer: ChildProcess | undefined;

const serverListens = () =>
  fetch(`https://localhost:${HTTPS_PORT}/`, {
    tls: { rejectUnauthorized: false },
  } as RequestInit).then(
    () => true,
    () => false,
  );

export async function stopServer() {
  process.kill(serverPid, "SIGINT");
  await waitFor("the server to stop", async () => !(await serverListens()));
}

/** On the same data, with the same settings as the script gave the first. */
export async function startServer() {
  const log = openSync(env("SERVER_LOG"), "a");
  ownServer = spawn(
    env("SERVER_BINARY"),
    [
      "--data-dir",
      env("SERVER_DATA"),
      "--https-port",
      HTTPS_PORT,
      "--http-port",
      env("HTTP_PORT"),
    ],
    {
      stdio: ["ignore", log, log],
      env: {
        ...process.env,
        TMPDIR: env("SERVER_TMPDIR"),
        RUST_LOG: "info",
        HEEM_TEST_OPENROUTER_URL: env("STUB_URL"),
        SSL_CERT_FILE: join(env("MAIL_SERVER_FOLDER"), "ca.pem"),
      },
    },
  );
  serverPid = ownServer.pid as number;
  await waitFor("the server to start", serverListens, 60);
}

export const endOwnServer = () => ownServer?.kill("SIGINT");

// ---- Clauses

const clauses: string[] = [];
let failed = 0;

/** A fault that has its GitHub issue: said, and not counted as a failure. */
export class KnownIssue extends Error {
  constructor(
    readonly issue: number,
    what: string,
  ) {
    super(what);
  }
}

/** One clause: it passes or fails on its own, with what was seen. */
export async function clause(
  name: string,
  body: () => Promise<string>,
  shot?: string,
) {
  let line: string;
  try {
    line = `${name}: ok (${await body()})`;
  } catch (error) {
    const what = String(error).replace(/\s+/g, " ").slice(0, 300);
    if (error instanceof KnownIssue) {
      line = `${name}: known, issue ${error.issue} (${what})`;
    } else {
      failed += 1;
      line = `${name}: failed (${what})`;
    }
  }
  if (shot) {
    try {
      await screenshot(shot);
    } catch (error) {
      line += ` [no picture: ${String(error).slice(0, 80)}]`;
    }
  }
  clauses.push(line);
  console.log(`[clause] ${line}`);
}

/** Writes the result. False when a clause failed or the drive stopped. */
export function writeClauses(stopped?: unknown): boolean {
  if (stopped !== undefined) clauses.push(`stopped: ${String(stopped)}`);
  writeFileSync(join(EVIDENCE, "drive-clauses.txt"), `${clauses.join("\n")}\n`);
  return failed === 0 && stopped === undefined;
}
