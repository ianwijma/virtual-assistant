/// <reference types="node" />
// The desktop app's part of the joined run: the real desktop app (debug build,
// real core, no fake) behind a small HTTP server, so one WebDriver session
// lives through the whole run. run.sh starts it (after tauri-driver) and posts
// a step name; the answer is `ok ...` or `failed ...`. The WebDriver client
// and the page helpers are its own.
//
//   bun apps/server/tests/joined_screens/desktop.ts
//
// Environment: CONTROL_PORT, DRIVER_URL, APP_BINARY, EVIDENCE, MAIL_DIR, EMAIL,
// DEVICE_NAME, HOUSEHOLD_NAME, ASSISTANT_NAME (the new assistant), SET_UP_ASSISTANT
// (the first one), NOTIFICATION_TITLE, TIMER_LABEL, LIST_NAME, ITEM_TEXT,
// TIMER_SECONDS, DENSITY_VALUE, DB, XDOTOOL, DISPLAY.
import { spawnSync } from "node:child_process";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const env = (name: string, fallback?: string): string => {
  const value = process.env[name] ?? fallback;
  if (value === undefined) throw new Error(`${name} is not set`);
  return value;
};

const CONTROL_PORT = Number(env("CONTROL_PORT", "4502"));
const DRIVER_URL = env("DRIVER_URL", "http://127.0.0.1:4444");
const APP_BINARY = env("APP_BINARY");
const EVIDENCE = env("EVIDENCE");
const MAIL_DIR = env("MAIL_DIR");
const EMAIL = env("EMAIL");
const DEVICE_NAME = env("DEVICE_NAME");
const HOUSEHOLD_NAME = env("HOUSEHOLD_NAME");
const ASSISTANT = env("ASSISTANT_NAME");
const SET_UP_ASSISTANT = env("SET_UP_ASSISTANT", "Heem");
const NOTIFICATION_TITLE = env("NOTIFICATION_TITLE");
const TIMER_LABEL = env("TIMER_LABEL");
const LIST_NAME = env("LIST_NAME");
const ITEM_TEXT = env("ITEM_TEXT");
const TIMER_SECONDS = env("TIMER_SECONDS", "45");
// What the chat shows of the stub's reply (the reply tags are not shown).
const STUB_REPLY_SHOWN = env("STUB_REPLY_SHOWN");
const DB = env("DB");
const XDOTOOL = env("XDOTOOL");
const DISPLAY = env("DISPLAY");

const ELEMENT = "element-6066-11e4-a52e-4f735466cecf";
const ENTER = "";
const ESCAPE = "";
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

/** The first displayed element of an xpath, or null. */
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

/** A clickable thing by its visible text or aria-label. */
const clickableXpath = (text: string) =>
  `(//button|//a|//*[@role='button' or @role='tab' or @role='menuitem' or @role='radio' or @role='option'])` +
  `[normalize-space(.)=${quote(text)} or @aria-label=${quote(text)}]`;

async function click(text: string, seconds = 30) {
  const handle = await waitFor(
    `"${text}" to be there`,
    () => first(clickableXpath(text)),
    seconds,
  );
  await wd("POST", session(`/element/${handle}/click`), {});
}

/** A field by its label or aria-label or placeholder. */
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

/** A leaf element with exactly this text (not a heading), or null. */
async function textElement(text: string): Promise<Handle | null> {
  const found = await run<Record<string, string> | null>(
    `const wanted = arguments[0];
     const nodes = [...document.querySelectorAll("body *")].filter(
       (n) => n.children.length === 0 && n.textContent.trim() === wanted
         && n.getBoundingClientRect().height > 0 && !n.closest("h1"));
     return nodes[0] ?? null;`,
    text,
  );
  return found ? handleOf(found) : null;
}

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

// ---- The server's database

function dbAll(sql: string): string[] {
  const result = spawnSync("sqlite3", ["-cmd", ".timeout 5000", DB, sql], {
    encoding: "utf8",
  });
  if (result.status !== 0)
    throw new Error(
      `sqlite3 failed (${result.status}): ${sql}: ${result.stderr}`,
    );
  return result.stdout.split("\n").filter((line) => line !== "");
}

// ---- Mail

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

// ---- The two windows (the main window and the launcher)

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
    handles[search.includes("window=launcher") ? "launcher" : "main"] = handle;
  }
  const wanted = handles[which];
  if (!wanted) throw new Error(`no ${which} window among ${all.length}`);
  await wd("POST", session("/window"), { handle: wanted });
}

function xdotool(...args: string[]) {
  return spawnSync(XDOTOOL, args, {
    env: { ...process.env, DISPLAY },
    encoding: "utf8",
  });
}

const launcherMapped = () => {
  const result = xdotool(
    "search",
    "--onlyvisible",
    "--name",
    "^Heem launcher$",
  );
  return result.status === 0 && result.stdout.trim() !== "";
};

const launcherText = () =>
  run<string>(
    `const box = document.querySelector("[data-launcher-results]");
     return box ? box.innerText : "";`,
  );

const highlightedRow = () =>
  run<string | null>(
    `const row = document.querySelector("[data-launcher-results] [data-highlighted]");
     return row && row.getBoundingClientRect().height > 0 ? row.innerText : null;`,
  );

/** The global key, pressed on the display: the app's own shortcut grab opens the launcher. */
async function openLauncher() {
  let attempts = 0;
  for (;;) {
    attempts += 1;
    const pressed = xdotool("key", "ctrl+space");
    if (pressed.status !== 0)
      throw new Error(`xdotool key ctrl+space failed: ${pressed.stderr}`);
    try {
      await waitFor("the launcher window", async () => launcherMapped(), 6);
      break;
    } catch (error) {
      if (attempts >= 4) throw error;
    }
  }
  await switchTo("launcher");
  await waitFor("the launcher's search line", () =>
    first("//*[@data-launcher-head]//input"),
  );
}

/** Type a line in the Chat field, check the field holds it once, and press Enter. */
async function sendChatText(text: string) {
  const label = `Message ${ASSISTANT}`;
  await typeInto(label, text);
  const held = await run<string>(
    `return document.querySelector("input[aria-label=" + JSON.stringify(arguments[0]) + "], textarea[aria-label=" + JSON.stringify(arguments[0]) + "]")?.value ?? "";`,
    label,
  );
  if (held !== text)
    throw new Error(`the Chat field holds "${held}" after typing "${text}"`);
  await press([ENTER]);
}

// ---- The overview's row of a notification, and its menu

/**
 * The title of the notification's row in the Overview's list: a leaf outside
 * the card layer, in the page that holds "Talk to <assistant>" and a section.
 */
async function overviewRowTitle(): Promise<Handle | null> {
  const found = await run<Record<string, string> | null>(
    `const wanted = arguments[0];
     const list = [...document.querySelectorAll("body *")].find(
       (node) => node.textContent.includes(arguments[1]) && /Needs attention|Being worked on|Settled/.test(node.textContent)
         && !node.closest("[data-notification-cards]") && node.querySelector("[data-notification-cards]") === null
         && node.getBoundingClientRect().height > 0 && node.children.length > 0
         && [...node.querySelectorAll("*")].some((n) => n.children.length === 0 && n.textContent.trim() === wanted));
     if (!list) return null;
     return [...list.querySelectorAll("*")].find(
       (node) => node.children.length === 0 && node.textContent.trim() === wanted
         && !node.closest("[data-notification-cards]") && node.getBoundingClientRect().height > 0) ?? null;`,
    NOTIFICATION_TITLE,
    `Talk to ${ASSISTANT}`,
  );
  return found ? handleOf(found) : null;
}

/** The title on a card of the layer at the top right (not the Chat's text). */
async function cardTitle(): Promise<boolean> {
  return run<boolean>(
    `return [...document.querySelectorAll("[data-notification-cards] *")].some(
       (node) => node.children.length === 0 && node.textContent.trim() === arguments[0]
         && node.getBoundingClientRect().height > 0);`,
    NOTIFICATION_TITLE,
  );
}

async function dispatchContextMenu(handle: Handle) {
  await run(
    `const target = arguments[0];
     const box = target.getBoundingClientRect();
     target.dispatchEvent(new MouseEvent("contextmenu", {
       bubbles: true, cancelable: true,
       clientX: box.left + box.width / 2, clientY: box.top + box.height / 2,
     }));`,
    { [ELEMENT]: handle },
  );
}

/** Records the core's events to the page, so a step can check what the server sent. */
async function recordBridgeMessages() {
  await run(
    `window.__bridgeSeen = [];
     const I = window.__TAURI_INTERNALS__;
     const handler = I.transformCallback((event) => {
       try { window.__bridgeSeen.push(JSON.parse(String(event.payload))); } catch {}
     });
     I.invoke("plugin:event|listen", { event: "heem-bridge:message", target: { kind: "AnyLabel", label: "main" }, handler });`,
  );
}

// ---- The steps

type Step = () => Promise<string | undefined>;

// How long a step waits for the new assistant to show (the query `?wait=`).
let showWait = 90;
// How many bubbles the typed Chat turn added (set by `chat`).
let chatBubblesAdded = 0;

const steps: Record<string, Step> = {
  /** The app starts (tauri-driver starts it) with a fresh data folder. */
  async start() {
    const value = await wd<{ sessionId: string }>("POST", "/session", {
      capabilities: {
        alwaysMatch: {
          browserName: "wry",
          "tauri:options": { application: APP_BINARY },
        },
      },
    });
    sessionId = value.sessionId;
    await switchTo("main");
    await wd("POST", session("/window/rect"), {
      x: 0,
      y: 0,
      width: 1280,
      height: 800,
    });
    await sleep(2000);
    await waitText("Get started", 60);
    return undefined;
  },

  /** Set-up finds the server in the mDNS list, picks the entry (no address typed) and pairs. */
  async pair() {
    await click("Get started");
    await waitText("Find your home server", 30);
    // The found servers are rows with the household's name and the address.
    const row = await waitFor(
      `the mDNS list to hold "${HOUSEHOLD_NAME}"`,
      async () =>
        (await first(clickableXpath(HOUSEHOLD_NAME))) ??
        (await textElement(HOUSEHOLD_NAME)),
      90,
    );
    const listText = await bodyText();
    writeFileSync(join(EVIDENCE, "desktop-mdns-list.txt"), listText);
    await screenshot("desktop-1-mdns-list");
    // The title is a leaf inside the row: press the row that holds it.
    await run(
      `const row = arguments[0].closest("button, [role='button'], [role='option'], li, [tabindex]") ?? arguments[0].parentElement;
       row.click();`,
      { [ELEMENT]: row },
    );
    // The entry is the chosen one: the Row marks itself with aria-current, and
    // no address field is typed.
    const chosen = await waitFor(
      "the discovered entry to be picked",
      async () =>
        run<string | null>(
          `const hit = [...document.querySelectorAll("[aria-current='true']")].find((n) => n.textContent.includes(arguments[0]));
         return hit ? hit.textContent.replace(/\\s+/g, " ") : null;`,
          HOUSEHOLD_NAME,
        ),
    );
    const typed = await first(
      `//input[@aria-label='Server address' or @placeholder='Server address']`,
    );
    if (typed)
      throw new Error("the server address field is shown: typed, not found");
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
    const next = await first(clickableXpath("Continue"));
    if (next) await wd("POST", session(`/element/${next}/click`), {});
    await typeInto("Device name", DEVICE_NAME);
    // The line holds the typed name too, right after its title.
    await click(`Create new device${DEVICE_NAME}`);
    await click("Continue");
    await waitText(`Talk to ${SET_UP_ASSISTANT}`, 90);
    await recordBridgeMessages();
    return `picked the found entry "${HOUSEHOLD_NAME}" (${chosen.slice(0, 80)}); code ${code}`;
  },

  /** The person picks the new assistant from the menu on the name. */
  async pick_assistant() {
    await click("Assistant");
    // The name is a button once the device has several assistants.
    await click(SET_UP_ASSISTANT, showWait);
    await click(ASSISTANT);
    await click("Overview");
    return `picked ${ASSISTANT} from the menu on the name`;
  },

  /** The new assistant shows, and its figure is the one the panel chose. */
  async assistant_shows() {
    await waitText(`Talk to ${ASSISTANT}`, showWait);
    // The new assistant is the one shown: its name, and not the set-up assistant's.
    const shown = await bodyText();
    if (shown.includes(`Talk to ${SET_UP_ASSISTANT}`))
      throw new Error(`the screen still says "Talk to ${SET_UP_ASSISTANT}"`);
    if (new RegExp(`\\b${SET_UP_ASSISTANT}\\b`).test(shown))
      throw new Error(
        `the screen names ${SET_UP_ASSISTANT}: ${shown.replace(/\s+/g, " ").slice(0, 200)}`,
      );
    await click("Assistant");
    const assistantId = dbAll(
      `select assistant_id from assistants where name = '${ASSISTANT}'`,
    )[0];
    const wantedFigure = dbAll(
      `select figure_id from assistants where name = '${ASSISTANT}'`,
    )[0];
    const setUpFigure = dbAll(
      `select figure_id from assistants where name = '${SET_UP_ASSISTANT}'`,
    )[0];
    // The set-up assistant may have no figure of its own (empty).
    if (!assistantId || !wantedFigure)
      throw new Error(`the server holds no figure for ${ASSISTANT}`);
    if (wantedFigure === setUpFigure)
      throw new Error(`${ASSISTANT} has the figure of ${SET_UP_ASSISTANT}`);
    // The canvas the page drew, with the assistant and the package it was
    // given (AssistantFigure.tsx marks them), once the figure loaded and a
    // frame was drawn (data-figure-drawn), and not the placeholder shape. The package is read back from
    // that address in the page, and its own files name the figure.
    const canvas = await waitFor(
      `the figure's canvas of ${ASSISTANT}`,
      () =>
        run<string | null>(
          `const c = document.querySelector("canvas[data-assistant-id]");
           return c && c.getBoundingClientRect().height > 0 && c.getAttribute("data-assistant-id") === arguments[0]
             && c.getAttribute("data-figure-drawn") === "true"
             && !document.querySelector("div.rounded-full.bg-accent-soft")
             ? c.getAttribute("data-figure-package") : null;`,
          assistantId,
        ),
      90,
    );
    const packageBase64 = await wd<string>("POST", session("/execute/async"), {
      script: `const done = arguments[arguments.length - 1];
        fetch(arguments[0]).then((r) => r.arrayBuffer()).then((buffer) => {
          const bytes = new Uint8Array(buffer);
          let text = "";
          for (let i = 0; i < bytes.length; i++) text += String.fromCharCode(bytes[i]);
          done(btoa(text));
        }).catch((e) => done("error " + e));`,
      args: [canvas],
    });
    if (packageBase64 === "" || packageBase64.startsWith("error"))
      throw new Error(
        `the page's figure package of ${ASSISTANT} cannot be read: ${packageBase64}`,
      );
    const zip = join(EVIDENCE, "desktop-figure-package.zip");
    writeFileSync(zip, Buffer.from(packageBase64, "base64"));
    const listing = spawnSync("unzip", ["-l", zip], {
      encoding: "utf8",
    }).stdout;
    writeFileSync(join(EVIDENCE, "desktop-figure-package.txt"), listing);
    if (!listing.includes(`${wantedFigure}.vrm`))
      throw new Error(
        `the package the page loaded for ${ASSISTANT} holds no ${wantedFigure}.vrm: ${listing.slice(0, 200)}`,
      );
    if (setUpFigure && listing.includes(`${setUpFigure}.vrm`))
      throw new Error(
        `the package the page loaded holds the set-up figure ${setUpFigure}.vrm`,
      );
    return `"Talk to ${ASSISTANT}" shows and ${SET_UP_ASSISTANT} does not; the canvas of ${ASSISTANT} was given a package that holds ${wantedFigure}.vrm (the server's figure_id), not the set-up assistant's figure (${setUpFigure || "none"})`;
  },

  /** A typed turn: the assistant notifies; the row, the card and the launcher show it. */
  async notify() {
    await click("Chat");
    await sendChatText("send me a notification");
    // Each place is checked on its own, scoped to its own container.
    await waitFor(
      "the title on a card (the notification layer)",
      () => cardTitle(),
      60,
    );
    await screenshot("desktop-notify-card");
    await click("Overview");
    await waitFor("the row in the Overview's list", () => overviewRowTitle());
    await screenshot("desktop-notify-row");
    // The launcher: the global key, then the Notifications entry.
    await openLauncher();
    await press(["n", "o", "t", "i", "f"]);
    await waitFor(
      "the highlighted row to be Notifications",
      async () => /Notifications/.test((await highlightedRow()) ?? ""),
      10,
    );
    await press([ENTER]);
    await waitFor(
      "the notification in the launcher",
      async () => (await launcherText()).includes(NOTIFICATION_TITLE),
      30,
    );
    const png = await wd<string>("GET", session("/screenshot"));
    writeFileSync(
      join(EVIDENCE, "desktop-notify-launcher.png"),
      Buffer.from(png, "base64"),
    );
    // The first Esc may only leave the notification view or clear the words.
    for (let presses = 0; presses < 4 && launcherMapped(); presses++) {
      await press([ESCAPE]);
      await sleep(800);
    }
    await waitFor("the launcher to hide", async () => !launcherMapped(), 10);
    await switchTo("main");
    return "the title shows on a card, as a row in the Overview's list, and in the launcher's results, each checked on its own";
  },

  /** The notification is answered from the row menu. */
  async acknowledge() {
    await click("Overview");
    const row = await waitFor("the row", () => overviewRowTitle());
    await dispatchContextMenu(row);
    await sleep(400);
    await screenshot("desktop-row-menu");
    await click("Acknowledge");
    await sleep(1500);
    return "Acknowledge";
  },

  /**
   * A typed turn gets the stub's reply for that turn. The stub ends each reply
   * with the user's line ("(You said: hello)"), so the chat turn's reply differs
   * from the notification turn's. Only the bubbles added after the typed line
   * are counted: exactly one of mine, `hello`, and exactly one of the assistant's.
   */
  async chat() {
    await click("Chat");
    const bubbles = () =>
      run<Array<{ side: string; text: string }>>(
        `return [...document.querySelectorAll("[data-side]")]
           .filter((n) => n.getBoundingClientRect().height > 0)
           .map((n) => ({ side: n.getAttribute("data-side"), text: n.textContent.replace(/\\s+/g, " ").trim() }));`,
      );
    const before = (await bubbles()).length;
    await sendChatText("hello");
    await waitFor(
      "the assistant's reply to hello",
      async () =>
        (await bubbles())
          .slice(before)
          .some(
            (bubble) =>
              bubble.side === "assistant" &&
              bubble.text.includes(STUB_REPLY_SHOWN),
          ),
      60,
    );
    // Wait on, so a doubled bubble has time to show.
    await sleep(4000);
    const added = (await bubbles()).slice(before);
    writeFileSync(
      join(EVIDENCE, "desktop-chat-bubbles.json"),
      JSON.stringify(added, null, 2),
    );
    const mine = added.filter((bubble) => bubble.side === "me");
    const assistants = added.filter((bubble) => bubble.side === "assistant");
    if (added.length !== 2 || mine.length !== 1 || assistants.length !== 1)
      throw new Error(
        `the typed turn added ${added.length} bubbles (${mine.length} mine, ${assistants.length} the assistant's), not 1 + 1: ${JSON.stringify(added).slice(0, 300)}`,
      );
    if (mine[0].text !== "hello")
      throw new Error(`my bubble says "${mine[0].text}", not "hello"`);
    const reply = assistants[0].text;
    if (
      !/\(You said: [^)]*hello[^)]*\)/.test(reply) ||
      reply.includes("notification")
    )
      throw new Error(
        `the assistant's bubble is not the reply to hello: "${reply}"`,
      );
    if (/\[\[[^\]]*\]\]/.test(reply))
      throw new Error(`the chat shows reply tags: "${reply}"`);
    chatBubblesAdded = added.length;
    return `the typed turn added one bubble of mine ("hello") and one reply ("${reply.slice(0, 90)}")`;
  },

  /** The core handed the page each reply once (the bubbles were counted by `chat`). */
  async chat_lines_once() {
    const bubblesWrong = chatBubblesAdded !== 2;
    // What the core handed the page: a `voice.text` that came twice would be
    // the server's or the core's doing; once each, the page's.
    const seen = await run<Array<{ type?: string; body?: unknown }>>(
      "return window.__bridgeSeen || []",
    );
    const texts = seen.filter((message) => message.type === "voice.text");
    writeFileSync(
      join(EVIDENCE, "desktop-voice-text-events.json"),
      JSON.stringify(texts, null, 2),
    );
    const ids = texts.map((message) => (message as { id?: number }).id);
    const handedTwice = new Set(ids).size !== ids.length;
    if (bubblesWrong || handedTwice)
      throw new Error(
        `the transcript shows a line twice (typed turn added ${chatBubblesAdded} bubbles, not 2; the page was handed ${texts.length} voice.text events, a repeated id: ${handedTwice}; see desktop-voice-text-events.json)`,
      );
    return "one bubble per line";
  },

  /** A list with an item, made on the Lists screen. */
  async list_item() {
    await click("Lists");
    await click("New list");
    await typeInto("Name", LIST_NAME);
    await sleep(300);
    await click("Create");
    const row = await waitFor(
      `the list "${LIST_NAME}"`,
      () => textElement(LIST_NAME),
      30,
    );
    await run("arguments[0].click()", { [ELEMENT]: row });
    await waitFor("the list open", () =>
      run<boolean>(
        `return [...document.querySelectorAll("h1")].some(
           (h) => h.textContent.trim() === arguments[0] && h.getBoundingClientRect().height > 0)`,
        LIST_NAME,
      ),
    );
    // The sheet fades out over the list: wait until it no longer covers it.
    await waitFor(
      "the New list sheet to be gone",
      async () => !(await first("//*[normalize-space(.)='Create']")),
      15,
    );
    await sleep(800);
    await click("Add an item");
    const add = await field("Add an item");
    await wd("POST", session(`/element/${add}/value`), {
      text: `${ITEM_TEXT}${ENTER}`,
    });
    await waitText(ITEM_TEXT, 15);
    return `${ITEM_TEXT} in ${LIST_NAME}`;
  },

  /** A timer, as short as the sheet allows. */
  async timer() {
    await click("Timers");
    await click("New");
    await click("Timer");
    await setField("Minutes", "0");
    await setField("Seconds", TIMER_SECONDS);
    await setField("Name", TIMER_LABEL);
    await click("Start");
    await waitText(TIMER_LABEL, 15);
    return `${TIMER_SECONDS} s timer "${TIMER_LABEL}"`;
  },

  /** The timer rings on its card and is snoozed. */
  async ring_snooze() {
    await click("Timers");
    await waitFor(
      "the timer ringing on its card (Stop)",
      () => cardButton(TIMER_LABEL, "Stop"),
      180,
    );
    await screenshot("desktop-timer-ringing");
    const snooze = await waitFor("Snooze", () =>
      cardButton(TIMER_LABEL, "Snooze"),
    );
    await wd("POST", session(`/element/${snooze}/click`), {});
    await waitText("Snoozed until", 30);
    return (await bodyText()).match(/Snoozed until \d{1,2}[:.]\d{2}/)?.[0];
  },

  /** Density is changed in the settings view and saved. */
  async density() {
    await run(
      `window.dispatchEvent(new KeyboardEvent("keydown", { key: ",", ctrlKey: true, bubbles: true }));`,
    );
    await waitFor("the Density setting", () =>
      first(`//*[@role='radiogroup' and @aria-label='Density']`),
    );
    // The density run.sh chose (DENSITY_VALUE, "roomy"): the setting starts as
    // "compact", so choosing it is a change.
    const wanted = env("DENSITY_VALUE").toLowerCase();
    const other = await waitFor(`the density ${wanted}`, () =>
      first(
        `//*[@role='radiogroup' and @aria-label='Density']//*[@role='radio' and @aria-checked='false' and (translate(@aria-label,'ABCDEFGHIJKLMNOPQRSTUVWXYZ','abcdefghijklmnopqrstuvwxyz')='${wanted}' or translate(normalize-space(.),'ABCDEFGHIJKLMNOPQRSTUVWXYZ','abcdefghijklmnopqrstuvwxyz')='${wanted}')]`,
      ),
    );
    const chosen = await run<string>(
      `return arguments[0].getAttribute("aria-label") || arguments[0].textContent.trim()`,
      { [ELEMENT]: other },
    );
    await wd("POST", session(`/element/${other}/click`), {});
    await click("Save");
    await sleep(3000);
    return `Density ${chosen}`;
  },

  async stop() {
    if (sessionId) await wd("DELETE", session("")).catch(() => {});
    sessionId = "";
    return undefined;
  },
};

Bun.serve({
  hostname: "127.0.0.1",
  port: CONTROL_PORT,
  idleTimeout: 0,
  async fetch(request) {
    const url = new URL(request.url);
    const name = url.pathname.slice(1);
    showWait = Number(url.searchParams.get("wait") ?? 90);
    const step = steps[name];
    if (!step) return new Response(`failed (no step ${name})\n`);
    try {
      const note = await step();
      if (sessionId && name !== "stop")
        await screenshot(`desktop-${name}`).catch(() => {});
      return new Response(`ok${note ? ` (${note})` : ""}\n`);
    } catch (error) {
      if (sessionId) {
        await screenshot(`desktop-${name}-failed`).catch(() => {});
        try {
          await switchTo("main");
          writeFileSync(
            join(EVIDENCE, `desktop-${name}-failed.txt`),
            await bodyText(),
          );
        } catch {}
      }
      return new Response(
        `failed (${String(error).replace(/\s+/g, " ").slice(0, 400)})\n`,
      );
    }
  },
});
console.log(`[desktop] listening on ${CONTROL_PORT}`);
