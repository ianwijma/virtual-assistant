/// <reference types="node" />
// Drives the real desktop app (debug build, real core, real heem-server)
// through "Report a bug from the apps": a bug report and a suggestion are filed
// from the settings, their rows are read from the server's database, and the
// admin panel's page Feedback is opened in a browser. Then the server is
// stopped, a bug is filed, the app and the server are started again, and the
// report that waited reaches home once. Run by
// scripts/desktop-screens-proof.sh with DRIVE=1 SCENARIO=feedback. A minimal
// W3C WebDriver client over fetch, as in lists-timers-drive.ts.
//
//   DRIVER_URL, APP_BINARY, EVIDENCE, MAIL_DIR, EMAIL, DEVICE_NAME, HTTPS_PORT,
//   DB   as for desktop-screens-drive.ts
//   REPO, DATA, LOG, SERVER_PID_FILE   to stop and start the server
//
// Each clause passes or fails, with a screenshot either way. The result lines
// are written to EVIDENCE/drive-clauses.txt.
import { Database } from "bun:sqlite";
import { spawn } from "node:child_process";
import {
  closeSync,
  openSync,
  readdirSync,
  readFileSync,
  writeFileSync,
} from "node:fs";
import net from "node:net";
import { join } from "node:path";
import { chromium } from "../apps/web-admin/node_modules/@playwright/test";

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
const DB = env("DB");
const ASSISTANT = env("ASSISTANT_NAME", "Heem");
const MARKER = "feedback proof marker";
const OFFLINE_MARKER = "marker from before the restart";
const REPO = env("REPO");
const DATA = env("DATA");
const LOG = env("LOG");
const SERVER_PID_FILE = env("SERVER_PID_FILE");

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
      `${method} ${path}: ${response.status} ${json.value?.message ?? text}`.slice(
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

const run = <T>(script: string, ...args: unknown[]) =>
  wd<T>("POST", session("/execute/sync"), { script, args });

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

/** The first element on show that this selector finds and whose text or label is `text`. */
const element = (selector: string, text?: string, seconds = 30) =>
  waitFor(
    `${selector} "${text ?? ""}"`,
    () =>
      run<Record<string, string> | null>(
        `const [selector, text] = arguments;
         return [...document.querySelectorAll(selector)].find((n) =>
           n.getBoundingClientRect().height > 0 &&
           (text === null || n.textContent.trim() === text ||
             n.getAttribute("aria-label") === text ||
             n.getAttribute("placeholder") === text ||
             [...(n.labels ?? [])].some((l) => l.textContent.trim() === text))) ?? null;`,
        selector,
        text ?? null,
      ),
    seconds,
  );

const press = async (selector: string, text: string) => {
  await run("arguments[0].click()", await element(selector, text));
};
const click = (text: string) => press("button, a, [role='button']", text);

async function type(selector: string, label: string | undefined, text: string) {
  // A page in motion may draw the field again: look for it until it takes the text.
  await waitFor(`to type in ${label ?? selector}`, async () => {
    const found = await element(selector, label);
    const path = session(`/element/${found[ELEMENT]}`);
    await wd("POST", `${path}/click`, {});
    await wd("POST", `${path}/value`, { text });
    return true;
  });
}

async function keys(...pressed: string[]) {
  await wd("POST", session("/actions"), {
    actions: [
      {
        type: "key",
        id: "keyboard",
        actions: [
          ...pressed.map((value) => ({ type: "keyDown", value })),
          ...[...pressed].reverse().map((value) => ({ type: "keyUp", value })),
        ],
      },
    ],
  });
}

const waitText = (text: string, seconds = 30) =>
  waitFor(
    `the text "${text}"`,
    () =>
      run<boolean>(
        "return document.body.innerText.includes(arguments[0])",
        text,
      ),
    seconds,
  );

async function screenshot(name: string) {
  // Let a page that just opened finish its motion.
  await sleep(800);
  const png = await wd<string>("GET", session("/screenshot"));
  writeFileSync(join(EVIDENCE, `${name}.png`), Buffer.from(png, "base64"));
}

// ---- Pairing

const mails = () =>
  readdirSync(MAIL_DIR).filter((name) => name.startsWith("mail-"));

const mailCode = (before: number) =>
  waitFor(
    "the sign-in mail",
    async () => {
      const count = mails().length;
      if (count <= before) return null;
      const mail = readFileSync(join(MAIL_DIR, `mail-${count}.txt`), "utf8");
      return mail.match(/sign-in code: (\d{6})/)?.[1] ?? null;
    },
    60,
  );

async function pairApp() {
  await click("Get started");
  await sleep(1000);
  await run(
    `[...document.querySelectorAll("button, a")]
       .find((n) => n.textContent.trim() === "Type the address")?.click()`,
  );
  await type("input", "Server address", `localhost:${HTTPS_PORT}`);
  await click("Continue");
  await waitText("Whose device is this?");
  await click("Continue");
  const before = mails().length;
  await type("input", "Email", EMAIL);
  await click("Continue");
  const code = await mailCode(before);
  await run("arguments[0].focus()", await element("input[aria-label='Code']"));
  for (const digit of code) await keys(digit);
  await sleep(1000);
  await run(
    `[...document.querySelectorAll("button")]
       .find((n) => n.textContent.trim() === "Continue" && !n.disabled
         && n.getBoundingClientRect().height > 0)?.click()`,
  );
  await type("input", undefined, DEVICE_NAME);
  await click("Continue");
  // A new person is offered to teach the assistant their voice.
  await click("Not now");
  await waitText(`Talk to ${ASSISTANT}`, 60);
}

// ---- The server's database

type Row = Record<string, unknown>;
function dbAll(sql: string, ...params: string[]): Row[] {
  const database = new Database(DB, { readonly: true });
  try {
    return database.query(sql).all(...params) as Row[];
  } finally {
    database.close();
  }
}

/** The one report of this kind has the app's facts and its log lines. */
function checkReport(kind: string, words: string): string {
  const reports = dbAll(
    "select report_key, words from feedback_reports where report_kind = ?",
    kind,
  );
  if (reports.length !== 1) throw new Error(`${reports.length} ${kind} rows`);
  if (reports[0].words !== words) throw new Error(`words ${reports[0].words}`);
  const attachments = dbAll(
    "select attachment_kind, fact_label, attachment_text from feedback_attachments where report_key = ? order by attachment_position",
    String(reports[0].report_key),
  );
  writeFileSync(
    join(EVIDENCE, `db-${kind}.json`),
    JSON.stringify({ reports, attachments }, null, 2),
  );
  const facts = attachments
    .filter((row) => row.attachment_kind === "fact")
    .map((row) => String(row.attachment_text));
  for (const wanted of ["linux", "Desktop"]) {
    if (!facts.includes(wanted)) throw new Error(`no fact ${wanted}: ${facts}`);
  }
  const appLines = attachments.filter((row) =>
    String(row.attachment_text).startsWith("[app] "),
  );
  if (!appLines.some((row) => String(row.attachment_text).includes(MARKER))) {
    throw new Error(`no [app] line with the marker in ${appLines.length}`);
  }
  return `facts ${facts.join(", ")}; ${appLines.length} [app] lines, with the marker`;
}

// ---- Clauses

const clauses: string[] = [];
let failed = 0;
async function clause(
  name: string,
  shot: string,
  body: () => Promise<string | undefined>,
) {
  const file = `${String(clauses.length + 1).padStart(2, "0")}-${shot}`;
  let line: string;
  try {
    const note = await body();
    line = `${name}: ok${note ? ` (${note})` : ""}`;
  } catch (error) {
    failed += 1;
    line = `${name}: failed (${String(error).replace(/\s+/g, " ").slice(0, 400)})`;
  }
  await screenshot(file).catch(() => {});
  clauses.push(line);
  console.log(`[clause] ${line} -> ${file}.png`);
}

async function fileReport(
  row: string,
  label: string,
  kind: string,
  words: string,
  sentLine: string,
) {
  await clause(`${row}: the page`, `${kind}-page`, async () => {
    await press("span, div", row);
    await waitText(label);
    return undefined;
  });
  await clause(`${row}: words typed`, `${kind}-typed`, async () => {
    await type("textarea", undefined, words);
    return undefined;
  });
  await clause(`${row}: sent, and kept by home`, `${kind}-sent`, async () => {
    await click("Send");
    await waitText(sentLine);
    return checkReport(kind, words);
  });
}

async function adminPanel() {
  const browser = await chromium.launch({
    args: ["--ignore-certificate-errors"],
  });
  try {
    const page = await browser.newPage({
      ignoreHTTPSErrors: true,
      viewport: { width: 1280, height: 900 },
    });
    await page.goto(`https://localhost:${HTTPS_PORT}/`);
    await page.getByLabel("Email").fill(EMAIL);
    const before = mails().length;
    await page.getByRole("button", { name: "Continue" }).click();
    await page.getByText("Enter the code sent to").waitFor();
    await page.locator("input").first().focus();
    await page.keyboard.type(await mailCode(before));
    await page.getByRole("button", { name: "Continue" }).click();
    await page
      .getByRole("button", { name: /^Feedback/ })
      .first()
      .click();
    for (const words of [bugWords, suggestionWords]) {
      await page.getByText(words).first().waitFor();
    }
    await page.screenshot({
      path: join(EVIDENCE, "08-admin-feedback.png"),
      fullPage: true,
    });
  } finally {
    await browser.close();
  }
}

// ---- The server, stopped and started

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

async function stopServer() {
  const pid = Number(readFileSync(SERVER_PID_FILE, "utf8").trim());
  process.kill(pid, "SIGTERM");
  await waitFor("the server to be down", async () => !(await serverUp()), 30);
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
}

// ---- A report that waits for home

const offlineWords = "The list does not load on the train.";
const oneWaiting = "1 change waiting";

const escapeKey = () => keys("\uE00C");

async function openFeedback() {
  await keys("\uE009", ",");
  await click("Feedback");
  await waitText("Suggest a feature");
}

const bugReports = () =>
  dbAll(
    "select report_key, words from feedback_reports where report_kind = 'bug_report'",
  );

const rowWaits = () =>
  run<boolean>("return document.body.innerText.includes('Waiting to send')");

async function waitsForHome() {
  await clause("server stopped", "offline", async () => {
    await escapeKey();
    await waitText(`Talk to ${ASSISTANT}`);
    await stopServer();
    await waitText("Home cannot be reached", 60);
    return undefined;
  });
  await clause(
    "a bug filed: the row says Waiting to send",
    "waiting-row",
    async () => {
      await run("console.error(arguments[0])", OFFLINE_MARKER);
      await openFeedback();
      await press("span, div", "Report a bug");
      await type("textarea", undefined, offlineWords);
      await click("Send");
      await waitText("Waiting to send");
      return undefined;
    },
  );
  await clause(
    "the count on the Overview went up by one",
    "waiting-count",
    async () => {
      await escapeKey();
      await waitText(oneWaiting);
      return undefined;
    },
  );
  await clause(
    "the app restarted: still counted",
    "restarted-count",
    async () => {
      await wd("DELETE", session(""));
      sessionId = "";
      await sleep(2000);
      await startSession();
      await waitText(oneWaiting, 90);
      return undefined;
    },
  );
  await clause(
    "the app restarted: the row still waits",
    "restarted-row",
    async () => {
      await openFeedback();
      await waitText("Waiting to send");
      if (bugReports().length !== 1) throw new Error("home has it already");
      return undefined;
    },
  );
  await clause("server started: the mark goes", "sent-later", async () => {
    await startServer();
    await waitFor("the mark to go", async () => !(await rowWaits()), 120);
    return undefined;
  });
  await clause(
    "exactly one new report, with the line from before",
    "one-report",
    async () => {
      // Time for a second copy to arrive, if one were sent.
      await sleep(5000);
      const reports = bugReports();
      const added = reports.filter((report) => report.words === offlineWords);
      if (reports.length !== 2 || added.length !== 1) {
        throw new Error(
          `${reports.length} bug reports, ${added.length} with the words`,
        );
      }
      const attachments = dbAll(
        "select attachment_kind, attachment_text from feedback_attachments where report_key = ? order by attachment_position",
        String(added[0].report_key),
      );
      writeFileSync(
        join(EVIDENCE, "db-waited.json"),
        JSON.stringify({ reports, attachments }, null, 2),
      );
      const marked = attachments.find((row) =>
        String(row.attachment_text).includes(OFFLINE_MARKER),
      );
      if (!marked) throw new Error("no line with the marker");
      await escapeKey();
      await waitText(`Talk to ${ASSISTANT}`);
      await waitFor(
        "no count",
        () =>
          run<boolean>(
            "return !document.body.innerText.includes(arguments[0])",
            oneWaiting,
          ),
        30,
      );
      return `${marked.attachment_text}`;
    },
  );
  // The groups of the settings, down to "Dangerous actions" at the end.
  await openFeedback();
  await waitText("Dangerous actions");
  await screenshot("17-settings-groups");
}

const bugWords = "The timer stays silent after a restart.";
const suggestionWords = "A dark theme that follows the sunset.";

async function main() {
  await startSession();
  await sleep(2000);

  await clause("set-up to the Overview", "setup-overview", async () => {
    await pairApp();
    return undefined;
  });
  await clause("Ctrl+, then Feedback shows the two rows", "rows", async () => {
    await run("console.error(arguments[0])", MARKER);
    // Control and the comma.
    await keys("\uE009", ",");
    await click("Feedback");
    await waitText("Something does not work");
    await waitText("Something you would like");
    return undefined;
  });
  await fileReport(
    "Report a bug",
    "What went wrong?",
    "bug_report",
    bugWords,
    "Bug report sent. An admin looks at it first.",
  );
  await fileReport(
    "Suggest a feature",
    "What would you like?",
    "suggestion",
    suggestionWords,
    "Suggestion sent. An admin looks at it first.",
  );
  try {
    await adminPanel();
    clauses.push("the admin panel lists both: ok");
  } catch (error) {
    failed += 1;
    clauses.push(`the admin panel lists both: failed (${String(error)})`);
  }
  console.log(`[clause] ${clauses.at(-1)}`);
  await waitsForHome();
}

try {
  await main();
} catch (error) {
  failed += 1;
  clauses.push(`stopped: ${String(error)}`);
} finally {
  writeFileSync(join(EVIDENCE, "drive-clauses.txt"), `${clauses.join("\n")}\n`);
  if (sessionId) await wd("DELETE", session("")).catch(() => {});
  process.exit(failed > 0 ? 1 : 0);
}
