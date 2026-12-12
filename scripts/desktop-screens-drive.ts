/// <reference types="node" />
// Drives the real desktop app (debug build, real core) through the clauses of
// "Shared screens in the desktop app", with no person. A minimal W3C WebDriver
// client over fetch, talking to tauri-driver (which starts the app and hands
// the window to WebKitWebDriver). Run by scripts/desktop-screens-proof.sh with
// DRIVE=1; it needs the environment below.
//
//   DRIVER_URL      tauri-driver, default http://127.0.0.1:4444
//   APP_BINARY      the built app (apps/client/src-tauri/target/debug/heem-client)
//   EVIDENCE        folder for screenshots, the film and the notes
//   MAIL_DIR        the mail sink's folder (the sign-in code is read from it)
//   EMAIL, DEVICE_NAME, HTTPS_PORT, ADMIN_FILE, ADMIN_PERSON, ADMIN_CREDENTIAL
//   REPO            the repository root (for the helper scripts and the photo)
//   DB              the server's database (the desktop's device id is read from it)
//
// Each clause is a step: it passes or fails, with a screenshot either way, and
// a failed step does not stop the run. The summary is printed as
// `[clause] name: ok|failed (note)` lines and written to EVIDENCE/drive-clauses.txt.
import { spawn } from "node:child_process";
import {
  appendFileSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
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
const ADMIN_CREDENTIAL = env("ADMIN_CREDENTIAL");
const REPO = env("REPO");
const ASSISTANT = env("ASSISTANT_NAME", "Heem");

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

async function typeInto(label: string, text: string, enter = false) {
  const handle = await field(label);
  await wd("POST", session(`/element/${handle}/click`), {});
  await wd("POST", session(`/element/${handle}/value`), {
    text: enter ? `${text}` : text,
  });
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

// ---- Clauses

const clauses: string[] = [];
// A failed step does not stop the run, but the run then exits non-zero.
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
    line = `${name}: failed (${String(error).replace(/\s+/g, " ").slice(0, 300)})`;
  }
  try {
    await screenshot(file);
  } catch (error) {
    line += ` [no screenshot: ${String(error).slice(0, 80)}]`;
  }
  clauses.push(line);
  console.log(`[clause] ${line} -> ${file}.png`);
}

// ---- Server side helpers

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

/** The title element of the notification's row in the Overview list (not the card above the page). */
async function overviewRowTitle(): Promise<Handle | null> {
  const found = await run<Record<string, string> | null>(
    `const wanted = "Heem desktop proof";
     const deepest = [...document.querySelectorAll("body *")].filter(
       (node) => node.textContent.trim() === wanted && node.getBoundingClientRect().height > 0,
     );
     // The card slides in at the top of the window; the row is lower.
     return deepest.find((node) => node.getBoundingClientRect().top > 150) ?? null;`,
  );
  return found ? handleOf(found) : null;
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

/**
 * Records what the core hands the page (the bridge's events) in
 * window.__bridgeSeen, so a step can check what the server sent: the voice
 * state with its muted flag, and the figure's tags.
 */
async function recordBridgeMessages() {
  await run(
    `window.__bridgeSeen = [];
     const I = window.__TAURI_INTERNALS__;
     const handler = I.transformCallback((event) => {
       try { window.__bridgeSeen.push(JSON.parse(String(event.payload))); } catch {}
     });
     I.invoke("plugin:event|listen", { event: "heem-bridge:message", target: { kind: "Any" }, handler });`,
  );
}

const bridgeSeen = () =>
  run<Array<{ type?: string; body?: Record<string, unknown> }>>(
    "return window.__bridgeSeen || []",
  );

// ---- The walk

async function main() {
  await startSession();
  await wd("POST", session("/window/rect"), {
    x: 0,
    y: 0,
    width: 1280,
    height: 800,
  });
  await sleep(2000);
  await screenshot("00-app-started");

  await clause("set-up to the Overview", "setup-overview", async () => {
    await click("Get started");
    // The server search may find nothing here: then the address field is
    // already shown, otherwise the link opens it.
    const link = await first(clickableXpath("Type the address"));
    if (link) await wd("POST", session(`/element/${link}/click`), {});
    await typeInto("Server address", `localhost:${HTTPS_PORT}`);
    await click("Continue");
    // Personal is the pane's default choice.
    await waitText("Whose device is this?");
    await click("Continue");
    const before = mailCount();
    await typeInto("Email", EMAIL);
    await click("Continue");
    const code = await mailCode(before);
    // The code's input is invisible (the boxes are drawn over it): focus it
    // and send the keys to whatever has the focus.
    const codeInput = await waitFor(
      "the code input",
      async () =>
        (await findAll("css selector", "input[aria-label='Code']"))[0],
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
    await screenshot("00-code-typed");
    // The code may continue by itself on the sixth digit.
    const next = await first(clickableXpath("Continue"));
    if (next) await wd("POST", session(`/element/${next}/click`), {});
    await typeInto("Device name", DEVICE_NAME);
    await click("Continue");
    await waitText(`Talk to ${ASSISTANT}`, 60);
    return `code ${code}`;
  });

  await recordBridgeMessages();

  // A notification reaches a person's phone only, unless a rule names another
  // device: route everything of this person to the desktop. The server reads
  // its settings once a minute.
  const routeStart = Date.now();
  let deviceId = "";
  deviceId = await new Promise<string>((resolve) => {
    const child = spawn("sqlite3", [
      env("DB"),
      `select device_id from devices where device_name='${DEVICE_NAME}'`,
    ]);
    let out = "";
    child.stdout.on("data", (chunk) => {
      out += chunk;
    });
    child.on("close", () => resolve(out.trim()));
  });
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

  await clause(
    "timer from a second device on the Timeline",
    "timeline-timer",
    async () => {
      const notes = join(EVIDENCE, "second-device-timer.txt");
      const code = await runBun(
        [
          "scripts/proof-second-device.ts",
          HTTPS_PORT,
          ADMIN_FILE,
          "timer",
          "Proof timer",
        ],
        notes,
      );
      if (code !== 0) throw new Error(`second device exited ${code}`);
      await click("Timeline");
      await waitText("Proof timer", 30);
    },
  );

  await clause(
    "notification on the Overview and as a card",
    "overview-notification",
    async () => {
      // Wait until the server has read the routing rule (once a minute).
      await sleep(Math.max(0, routeStart + 65_000 - Date.now()));
      await click("Chat");
      await typeInto(`Message ${ASSISTANT}`, "send me a notification", true);
      await waitText("Heem desktop proof", 60);
      const seen = (await bodyText()).split("Heem desktop proof").length - 1;
      await screenshot("03a-card");
      await click("Overview");
      await waitFor("the row on the Overview", () => overviewRowTitle());
      return `title shown ${seen}x while on the chat (the card)`;
    },
  );

  await clause(
    "notification answered from the row menu",
    "row-menu",
    async () => {
      const row = await waitFor("the row", () => overviewRowTitle());
      await dispatchContextMenu(row);
      await sleep(400);
      await screenshot("04a-row-menu");
      await click("Snooze until later");
      await sleep(1500);
      return "Snooze until later";
    },
  );

  await clause("Chat shows the assistant's reply", "chat-reply", async () => {
    await click("Chat");
    await typeInto(`Message ${ASSISTANT}`, "hello", true);
    await waitText("Glad to help", 60);
    return "the stub's reply is shown";
  });
  await clause("the reply shows no reply tags", "chat-no-tags", async () => {
    // Design: tags are never shown (reply-tags.md). The stub's reply carries some.
    const text = await bodyText();
    const shown = text.match(/\[\[[^\]]*\]\]/g);
    if (shown) throw new Error(`the chat shows ${shown.join(" ")}`);
  });

  await clause(
    "a person's photo is uploaded to the server",
    "photo-upload",
    async () => {
      const png = readFileSync(
        join(REPO, "apps/client/src-tauri/icons/icon.png"),
      );
      const response = await fetch(
        `https://localhost:${HTTPS_PORT}/people/${ADMIN_PERSON}/photo`,
        {
          method: "PUT",
          headers: {
            authorization: `Bearer ${ADMIN_CREDENTIAL}`,
            "content-type": "image/png",
          },
          body: png,
          // Bun: trust the server's own authority.
          tls: { rejectUnauthorized: false },
        } as RequestInit,
      );
      writeFileSync(
        join(EVIDENCE, "photo-upload.txt"),
        `PUT photo: HTTP ${response.status}\n`,
      );
      if (response.status !== 200 && response.status !== 204)
        throw new Error(`upload answered ${response.status}`);
      return `HTTP ${response.status}`;
    },
  );

  // The call. The film and the figure's two stills are taken during the reply.
  let filmDone: Promise<number> | undefined;
  await clause("call: start", "call-started", async () => {
    await click("Assistant");
    await click(`Talk to ${ASSISTANT}`);
    await waitFor("the call controls", () => first(clickableXpath("End")), 30);
  });
  await clause(
    "the uploaded photo shows in the person's ring",
    "photo-ring",
    async () => {
      // The ring is a round element whose background is the photo's object URL.
      // On a wide window the ring is in the call's header.
      try {
        await waitFor(
          "a ring with the photo",
          () =>
            run<boolean>(
              `return [...document.querySelectorAll("*")].some(
               (node) => /blob:/.test(node.getAttribute("style") || "") ||
                         (node.tagName === "IMG" && /blob:|data:/.test(node.src)));`,
            ),
          20,
        );
      } catch (error) {
        // What the header holds, for the diagnosis.
        const html = await run<string>(
          `return [...document.querySelectorAll('[class*="border-accent"]')].map((node) => node.outerHTML.slice(0, 1500)).join("\\n\\n")`,
        );
        writeFileSync(join(EVIDENCE, "dom-at-photo-ring.html"), html);
        // What the core answers to the page's own two reads.
        const answers = await wd<string>("POST", session("/execute/async"), {
          script: `const done = arguments[arguments.length - 1];
          const I = window.__TAURI_INTERNALS__;
          const seen = [];
          const handler = I.transformCallback((event) => seen.push(String(event.payload)));
          I.invoke("plugin:event|listen", { event: "heem-bridge:message", target: { kind: "Any" }, handler }).then(async () => {
            const send = (id, type, body) => I.invoke("bridge_send", { message: JSON.stringify({ type, id, body }) });
            await send(900001, "device_copy.people_read", {});
            await new Promise((r) => setTimeout(r, 5000));
            const people = seen.map((t) => JSON.parse(t)).find((m) => m.re === 900001);
            const first = people && people.body && people.body.people && people.body.people[0];
            if (first) await send(900002, "device_copy.person_photo_read", { person_id: first.person_id });
            await new Promise((r) => setTimeout(r, 5000));
            const photo = seen.map((t) => JSON.parse(t)).find((m) => m.re === 900002);
            if (photo && photo.body && photo.body.photo_base64) photo.body.photo_base64 = photo.body.photo_base64.slice(0, 20) + "...";
            done(JSON.stringify({ people, photo }));
          }).catch((e) => done("error " + e));`,
          args: [],
        });
        writeFileSync(
          join(EVIDENCE, "core-people-answers.json"),
          `${answers}\n`,
        );
        throw error;
      }
    },
  );
  await clause("call: mute and unmute", "call-muted", async () => {
    const mutedBefore = (await bridgeSeen()).filter(
      (message) => message.type === "voice.state",
    ).length;
    await click("Mute");
    await waitFor("Muted", () => first(clickableXpath("Muted")));
    await screenshot("07a-muted");
    await click("Muted");
    await waitFor("Mute again", () => first(clickableXpath("Mute")));
    // The server answers each mute with a voice.state carrying the flag: the
    // buttons alone would pass with both messages dropped.
    const flags = await waitFor(
      "the server's voice.state muted true, then false",
      async () => {
        const seen = (await bridgeSeen())
          .filter((message) => message.type === "voice.state")
          .slice(mutedBefore)
          .map((message) => message.body?.muted);
        const on = seen.indexOf(true);
        return on >= 0 && seen.slice(on + 1).includes(false) ? seen : null;
      },
      20,
    );
    return `voice.state muted: ${flags.join(",")}`;
  });
  await clause(
    "call: text in the folded chat, the figure moves",
    "call-reply",
    async () => {
      await click("Chat");
      await sleep(500);
      // The server sends the figure after the assignment and the core stores
      // it asynchronously: wait until the desktop has loaded it (the canvas
      // replaces the soft stand-in) before anything is filmed.
      const canvas = await waitFor(
        "the figure's canvas: the desktop has loaded the assigned figure",
        () => first("//canvas"),
        90,
      );
      // The figure is a WebGL canvas: a grab of the X display shows it black and
      // an element screenshot comes out empty, so the film is made of the
      // webview's own screenshots, taken one after the other.
      const box = await run<{
        x: number;
        y: number;
        width: number;
        height: number;
      }>(
        `const r = arguments[0].getBoundingClientRect();
       return { x: Math.round(r.left), y: Math.round(r.top), width: Math.round(r.width) & ~1, height: Math.round(r.height) & ~1 };`,
        { [ELEMENT]: canvas },
      );
      const frames = join(EVIDENCE, "frames");
      mkdirSync(frames, { recursive: true });
      let frameCount = 0;
      const startedAt = Date.now();
      const times: number[] = [];
      const frame = async () => {
        const png = await wd<string>("GET", session("/screenshot"));
        frameCount += 1;
        times.push(Date.now() - startedAt);
        writeFileSync(
          join(frames, `frame-${String(frameCount).padStart(4, "0")}.png`),
          Buffer.from(png, "base64"),
        );
        return frameCount;
      };
      // The figure's part of a frame, as raw grey pixels.
      const crop = (number: number) =>
        new Promise<Buffer>((resolve, reject) => {
          const child = spawn("ffmpeg", [
            "-loglevel",
            "error",
            "-i",
            join(frames, `frame-${String(number).padStart(4, "0")}.png`),
            "-vf",
            `crop=${box.width}:${box.height}:${box.x}:${box.y},format=gray`,
            "-f",
            "rawvideo",
            "-",
          ]);
          const chunks: Buffer[] = [];
          child.stdout.on("data", (chunk) => chunks.push(chunk));
          child.on("close", (code) =>
            code === 0
              ? resolve(Buffer.concat(chunks))
              : reject(new Error(`ffmpeg ${code}`)),
          );
        });
      // Idle: two frames a second apart, before the turn.
      const idleA = await frame();
      await sleep(1000);
      const idleB = await frame();
      // A figure tag, such as the stub reply's `smile`: a system tag such as
      // `pause` does not move the figure.
      const isFigureTag = (message: { type?: string; body?: unknown }) =>
        message.type === "character.tag" &&
        (message.body as { tag?: string } | undefined)?.tag === "smile";
      const tagsBefore = (await bridgeSeen()).filter(isFigureTag).length;
      await typeInto(`Message ${ASSISTANT}`, "hello", true);
      const sentAt = Date.now() - startedAt;
      // 10 s of frames, as fast as the webview gives them.
      while (Date.now() - startedAt < sentAt + 10_000) await frame();
      const seconds = (Date.now() - startedAt) / 1000;
      const numberAt = (ms: number) => {
        const found = times.findIndex((time) => time >= sentAt + ms);
        return found < 0 ? frameCount : found + 1;
      };
      const stillA = numberAt(1000);
      const stillB = numberAt(2000);
      const grey = async (number: number) =>
        new Bun.CryptoHasher("sha1")
          .update(await crop(number))
          .digest("hex")
          .slice(0, 8);
      const idle = [await grey(idleA), await grey(idleB)];
      const reply = [await grey(stillA), await grey(stillB)];
      // Any two frames of the reply that differ, for the whole film.
      const every = new Set<string>();
      for (let i = idleB; i <= frameCount; i += 3) every.add(await grey(i));
      for (const [name, number] of [
        ["idle-1", idleA],
        ["idle-2", idleB],
        ["reply-1s", stillA],
        ["reply-2s", stillB],
      ] as const)
        writeFileSync(
          join(EVIDENCE, `figure-still-${name}.png`),
          readFileSync(
            join(frames, `frame-${String(number).padStart(4, "0")}.png`),
          ),
        );
      // The film, from the frames.
      filmDone = new Promise((resolve) => {
        const child = spawn("ffmpeg", [
          "-loglevel",
          "error",
          "-y",
          "-framerate",
          String(Math.max(1, Math.round(frameCount / seconds))),
          "-i",
          join(frames, "frame-%04d.png"),
          "-pix_fmt",
          "yuv420p",
          "-vf",
          "scale=1280:800",
          join(EVIDENCE, "call-figure.mp4"),
        ]);
        child.on("close", (code) => resolve(code ?? 1));
      });
      const differ = reply[0] !== reply[1];
      const note =
        `${frameCount} frames in ${seconds.toFixed(1)} s; figure crop idle 1 s apart: ${idle.join(" ")} (${idle[0] === idle[1] ? "same" : "differ"}); ` +
        `1 s and 2 s into the reply: ${reply.join(" ")} (${differ ? "differ" : "same"}); ${every.size} different crops in the film`;
      await waitText("Glad to help", 60);
      writeFileSync(join(EVIDENCE, "figure-compare.txt"), `${note}\n`);
      // Idle motion alone makes frames differ: the reply drives the figure when
      // the page received a figure tag (smile) of the reply.
      const tagsAfter = (await bridgeSeen()).filter(isFigureTag).length;
      if (tagsAfter <= tagsBefore)
        throw new Error(`no smile character.tag reached the page; ${note}`);
      return `${tagsAfter - tagsBefore} smile character.tag events reached the page; ${note}`;
    },
  );
  await clause("call: end", "call-ended", async () => {
    await click("End");
    await waitFor(
      "the call to be over",
      async () => !(await first(clickableXpath("End"))),
      20,
    );
  });
  if (filmDone) {
    const code = await filmDone;
    rmSync(join(EVIDENCE, "frames"), { recursive: true, force: true });
    const filmOk = existsSync(join(EVIDENCE, "call-figure.mp4")) && code === 0;
    if (!filmOk) failedClauses += 1;
    clauses.push(`figure film: ${filmOk ? "ok" : "failed"} (call-figure.mp4)`);
  }

  await clause(
    "a setting changed reaches a second device",
    "settings-saved",
    async () => {
      const notes = join(EVIDENCE, "second-device-setting.txt");
      const follower = runBun(
        [
          "scripts/proof-second-device.ts",
          HTTPS_PORT,
          ADMIN_FILE,
          "follow",
          "100",
        ],
        notes,
      );
      // The follower says when it is ready; only a change after that counts.
      await waitFor(
        "the second device to follow",
        async () => readFileSync(notes, "utf8").includes("following; ready at"),
        30,
      );
      // Note what the page sends to the core, for the evidence.
      await run(
        `window.__sent = [];
       const invoke = window.__TAURI_INTERNALS__.invoke.bind(window.__TAURI_INTERNALS__);
       window.__TAURI_INTERNALS__.invoke = (command, args, options) => {
         if (args && typeof args.message === "string" && args.message.includes("settings"))
           window.__sent.push(args.message);
         return invoke(command, args, options);
       };`,
      );
      await run(
        `window.dispatchEvent(new KeyboardEvent("keydown", { key: ",", ctrlKey: true, bubbles: true }));`,
      );
      await waitFor("the Density setting", () =>
        first(`//*[@role='radiogroup' and @aria-label='Density']`),
      );
      await screenshot("08a-settings");
      // Choose the option that is not on.
      const other = await waitFor("the other density", () =>
        first(
          `//*[@role='radiogroup' and @aria-label='Density']//*[@role='radio' and @aria-checked='false']`,
        ),
      );
      const chosen = await run<string>(
        `return arguments[0].getAttribute("aria-label") || arguments[0].textContent.trim()`,
        { [ELEMENT]: other },
      );
      await wd("POST", session(`/element/${other}/click`), {});
      await click("Save");
      await sleep(3000);
      await screenshot("08b-after-save");
      const sent = await run<string[]>("return window.__sent || []");
      writeFileSync(
        join(EVIDENCE, "settings-sent.txt"),
        `${sent.join("\n")}\n`,
      );
      await follower;
      // A new Density change, for this desktop device, with the chosen value.
      const events = readFileSync(notes, "utf8")
        .split("\n")
        .filter((line) => line.startsWith("[second-device] setting.changed "))
        .map(
          (line) =>
            JSON.parse(
              line.slice("[second-device] setting.changed ".length),
            ) as {
              data?: { setting_key?: string; value?: unknown; owner?: unknown };
            },
        );
      const wanted = String(chosen).trim().toLowerCase();
      const seen = events.some(
        (event) =>
          event.data?.setting_key === "density" &&
          String(event.data.value).toLowerCase() === wanted &&
          JSON.stringify(event.data.owner).includes(deviceId),
      );
      if (!seen)
        throw new Error(
          `no density=${wanted} change for device ${deviceId} after the follower was ready (${events.length} setting.changed seen)`,
        );
      return `setting.changed density=${wanted} for the desktop on the second device`;
    },
  );

  writeFileSync(join(EVIDENCE, "drive-clauses.txt"), `${clauses.join("\n")}\n`);
  if (failedClauses > 0) {
    console.error(`[drive] ${failedClauses} clause(s) failed`);
    process.exitCode = 1;
  }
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
    `${clauses.join("\n")}\nstopped: ${String(error)}\n`,
  );
  process.exitCode = 1;
} finally {
  if (sessionId) await wd("DELETE", session("")).catch(() => {});
}
