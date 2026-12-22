/// <reference types="node" />
// Drives the real desktop app (debug build, real core, the real microphone path
// from a virtual microphone) through the voice enrolment proof, with no person.
// A minimal W3C WebDriver client over fetch, talking to tauri-driver, like
// scripts/desktop-screens-drive.ts. Started by desktop-proof.sh. NOT RUN by
// its author: the first run on a real desktop is the test of this script.
//
//   VARIANT=after   (default) the full proof: points (a), (b) and (c) of the
//                   package's "Done when", and the pictures of the mounted places
//   VARIANT=before  an app built from origin/develop: only the pictures of the
//                   places, as they look before the enrolment screens
//
// Environment (desktop-proof.sh sets all of it):
//   DRIVER_URL APP_BINARY EVIDENCE MAIL_DIR EMAIL DEVICE_NAME HTTPS_PORT
//   ADMIN_FILE ROOM_FILE REPO DB CLIPS (the recorded clips)
//   ASSISTANT_NAME (default Heem), NEW_WAKE_PHRASE (default daybreak)
//
// Each step is a clause: it passes or fails with a note and a picture, and a
// failed step does not stop the run (later steps may then fail too). The
// clauses go to $EVIDENCE/drive-clauses.txt.
import { execFileSync, spawn, spawnSync } from "node:child_process";
import {
  appendFileSync,
  mkdirSync,
  readdirSync,
  readFileSync,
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
const ROOM_FILE = env("ROOM_FILE");
const REPO = env("REPO");
const DB = env("DB");
const CLIPS = env("CLIPS", "");
const ASSISTANT = env("ASSISTANT_NAME", "Heem");
const NEW_WAKE_PHRASE = env("NEW_WAKE_PHRASE", "daybreak");
const VARIANT = env("VARIANT", "after");
const AFTER = VARIANT === "after";
const PROOF = join(REPO, "scripts", "voice-enrolment-proof");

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

async function findAll(xpath: string) {
  const found = await wd<unknown[]>("POST", session("/elements"), {
    using: "xpath",
    value: xpath,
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
  for (const handle of await findAll(xpath)) {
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

const CLICKABLE =
  "(//button|//a|//*[@role='button' or @role='tab' or @role='menuitem' or @role='radio'])";
/** A clickable thing whose text or aria-label is exactly `text`. */
const exact = (text: string) =>
  `${CLICKABLE}[normalize-space(.)=${quote(text)} or @aria-label=${quote(text)}]`;
/** A clickable thing whose text holds `text` (a row has its value in it too). */
const holding = (text: string) =>
  `${CLICKABLE}[contains(normalize-space(.),${quote(text)})]`;

async function press(xpath: string, what: string, seconds = 30) {
  const handle = await waitFor(
    `${what} to be there`,
    () => first(xpath),
    seconds,
  );
  await wd("POST", session(`/element/${handle}/click`), {});
}
const click = (text: string, seconds = 30) =>
  press(exact(text), `"${text}"`, seconds);
const clickRow = (text: string, seconds = 30) =>
  press(holding(text), `the row "${text}"`, seconds);

async function typeInto(label: string, text: string) {
  const q = quote(label);
  const handle = await waitFor(`the field "${label}"`, () =>
    first(
      `//input[@aria-label=${q} or @placeholder=${q}]` +
        `|//label[normalize-space(.)=${q}]/following::input[1]`,
    ),
  );
  await wd("POST", session(`/element/${handle}/click`), {});
  await wd("POST", session(`/element/${handle}/value`), { text });
}

// innerText gives the text as styled, and some labels are styled in capitals.
const hasText = async (text: string) =>
  (await bodyText()).toLowerCase().includes(text.toLowerCase());
const waitText = (text: string, seconds = 30) =>
  waitFor(`the text "${text}"`, () => hasText(text), seconds);

// ---- Pictures and clauses

mkdirSync(join(EVIDENCE, "pictures", VARIANT), { recursive: true });
/** The picture of this moment: pictures/<variant>/desktop-<name>.png. */
async function picture(name: string) {
  const png = await wd<string>("GET", session("/screenshot"));
  writeFileSync(
    join(EVIDENCE, "pictures", VARIANT, `desktop-${name}.png`),
    Buffer.from(png, "base64"),
  );
}

let failedClauses = 0;
async function clause(name: string, body: () => Promise<string | undefined>) {
  let line: string;
  try {
    const detail = await body();
    line = `${name}: ok${detail ? ` (${detail})` : ""}`;
  } catch (error) {
    failedClauses += 1;
    line = `${name}: failed (${String(error).replace(/\s+/g, " ").slice(0, 400)})`;
  }
  appendFileSync(join(EVIDENCE, "drive-clauses.txt"), `${line}\n`);
  console.log(`[clause] ${line}`);
}

// ---- The server's side

const db = (sql: string) =>
  execFileSync("sqlite3", ["-header", "-column", DB, sql], {
    encoding: "utf8",
  }).trim();
const dbValue = (sql: string) =>
  execFileSync("sqlite3", [DB, sql], { encoding: "utf8" }).trim();
const note = (file: string, text: string) =>
  appendFileSync(join(EVIDENCE, file), `${text}\n`);

/** Runs a helper script of this proof and keeps its output in a file. */
function bunScript(file: string, args: string[], output: string) {
  return new Promise<number>((resolve) => {
    const child = spawn("bun", [join(PROOF, file), ...args], { cwd: REPO });
    child.stdout.on("data", (chunk) => appendFileSync(output, chunk));
    child.stderr.on("data", (chunk) => appendFileSync(output, chunk));
    child.on("close", (code) => resolve(code ?? 1));
  });
}

/** One request by a voice to the room, and what the server made of it. */
async function roomHears(label: string, clips: string[]): Promise<string> {
  const output = join(EVIDENCE, `room-${label}.txt`);
  writeFileSync(output, "");
  const baseline = dbValue(
    "select coalesce(max(decision_id),0) from summoning_decisions",
  );
  const code = await bunScript(
    "room-device.ts",
    [
      HTTPS_PORT,
      ADMIN_FILE,
      ROOM_FILE,
      "say",
      ...clips.map((c) => join(CLIPS, c)),
    ],
    output,
  );
  const result = readFileSync(output, "utf8").match(
    /\[room\] result: (.*)/,
  )?.[1];
  note(
    `room-${label}-decisions.txt`,
    db(
      `select decision_id, reason_code, person_id from summoning_decisions where decision_id > ${baseline} and reason_code in ('speaker_recognised','unrecognised_as_guest','unrecognised_refused') order by decision_id`,
    ),
  );
  if (code !== 0 || !result) throw new Error(`the room failed (exit ${code})`);
  return result;
}

// ---- What the page and the recorder report

/** Keeps the recorder's events and the enrolment messages in the page. */
async function recordPageEvents() {
  await run(
    `window.__seen = { levels: [], takes: [], failed: [], bridge: [] };
     const I = window.__TAURI_INTERNALS__;
     const listen = (event, handle) => I.invoke("plugin:event|listen", {
       event, target: { kind: "Any" }, handler: I.transformCallback(handle),
     });
     listen("heem-enrolment:level", (e) => window.__seen.levels.push({ at: Date.now(), level: e.payload.level_dbfs }));
     listen("heem-enrolment:take", (e) => window.__seen.takes.push({
       at: Date.now(), frames: e.payload.frames.length,
       very_quiet: e.payload.very_quiet, cut_at_limit: e.payload.cut_at_limit,
     }));
     listen("heem-enrolment:failed", (e) => window.__seen.failed.push({ at: Date.now(), reason: e.payload.reason }));
     listen("heem-bridge:message", (e) => {
       try {
         const m = JSON.parse(String(e.payload));
         if (/^(enrolment|device_copy\\.enrolment)/.test(m.type)) window.__seen.bridge.push({ at: Date.now(), type: m.type, body: m.body });
       } catch {}
     });`,
  );
}

type Seen = {
  levels: { at: number; level: number }[];
  takes: {
    at: number;
    frames: number;
    very_quiet: boolean;
    cut_at_limit: boolean;
  }[];
  failed: { at: number; reason: string }[];
  bridge: { at: number; type: string; body: unknown }[];
};
const seen = () => run<Seen>("return window.__seen");

// ---- One run of takes

/** What the screen asks for now: the clip to play, from the caption. */
function clipFor(text: string): { clip: string; what: string } | null {
  const sentence = text.match(/Sentence (\d) of (\d)/i);
  if (sentence) {
    return {
      clip: `es${Number(sentence[1]) - 1}.wav`,
      what: `sentence ${sentence[1]}`,
    };
  }
  const wake = text.match(/wake word · (\d) of (\d)/i);
  if (wake) return { clip: `ew${wake[1]}.wav`, what: `wake word ${wake[1]}` };
  return null;
}

/** Plays a clip into the virtual microphone; resolves with the times. */
function playClip(clip: string) {
  return new Promise<{ start: number; end: number }>((resolve, reject) => {
    const start = Date.now();
    const child = spawn("bash", [
      join(PROOF, "play-clip.sh"),
      join(CLIPS, clip),
    ]);
    child.stdout.on("data", (chunk) =>
      appendFileSync(join(EVIDENCE, "play-clip.log"), chunk),
    );
    child.stderr.on("data", (chunk) =>
      appendFileSync(join(EVIDENCE, "play-clip.log"), chunk),
    );
    child.on("close", (code) =>
      code === 0
        ? resolve({ start, end: Date.now() })
        : reject(new Error(`play-clip.sh ${clip} exited ${code}`)),
    );
  });
}

/**
 * Records every take the screen asks for, one clip at a time, until the
 * recording screens are gone. `pictureAt` names the pictures of the takes
 * (a number is added). Notes every take in takes.txt and the level of the
 * quiet before each clip in quiet-levels.txt.
 */
async function recordAllTakes(pictureAt: string, pauseAtTake = 0) {
  let take = 0;
  let lastCaption = "";
  for (;;) {
    // The next prompt, or the end of the recording.
    const prompt = await waitFor(
      "the next prompt or the end of the recording",
      async () => {
        const text = await bodyText();
        const asked = clipFor(text);
        const caption = asked
          ? `${asked.what}|${text.match(/“[^”]+”/)?.[0] ?? ""}`
          : "";
        if (asked && caption !== lastCaption) return { ...asked, caption };
        if (!asked && (await hasText("very quiet"))) return { quiet: true };
        if (!asked && (await hasText("Saving your voice")))
          return { end: true };
        if (!asked && (await hasText("knows your voice now")))
          return { end: true };
        return null;
      },
      40,
    );
    if ("quiet" in prompt) {
      await picture("10-very-quiet");
      throw new Error(
        "the page says a recording is very quiet: record the clips louder (check-clips.sh)",
      );
    }
    if ("end" in prompt) return take;
    take += 1;
    lastCaption = prompt.caption;
    const armedAt = Date.now();
    await picture(
      `${pictureAt}-${String(take).padStart(2, "0")}-${prompt.what.replaceAll(" ", "-")}`,
    );
    if (take === pauseAtTake) {
      // Screens 8 and 9: pause, ask to stop, keep recording, continue.
      await click("Pause");
      await waitText("Nothing is heard while paused.");
      await picture("08-paused");
      await click("Stop");
      await waitText("Stop recording?");
      await picture("09-stop-sheet");
      await click("Keep recording");
      await waitText("Nothing is heard while paused.");
      await click("Continue");
      await waitFor(
        "the take to run again",
        async () => !(await hasText("Nothing is heard while paused.")),
      );
    }
    // The recorder is listening once its level events come; the quiet before
    // the clip is what they say until the clip starts.
    await sleep(1500);
    const before = await seen();
    const playing = playClip(prompt.clip);
    const playStart = Date.now();
    // Only in the first recording: the new wake word's would overwrite it.
    if (take === 1 && pictureAt === "06-take") {
      await sleep(1500);
      await picture("07-take-01-while-speaking");
    }
    const played = await playing;
    const after = await waitFor(
      `the take of ${prompt.what} to end`,
      async () => {
        const now = await seen();
        return now.takes.length > before.takes.length ? now : null;
      },
      15,
    ).catch(() => null);
    const quiet = before.levels
      .filter((level) => level.at >= armedAt && level.at <= playStart)
      .map((level) => level.level);
    note(
      "quiet-levels.txt",
      `take ${take} (${prompt.what}): ${quiet.length} level events in the quiet before the clip, ` +
        (quiet.length
          ? `max ${Math.max(...quiet).toFixed(1)} dBFS, mean ${(quiet.reduce((a, b) => a + b, 0) / quiet.length).toFixed(1)} dBFS`
          : "NO LEVEL EVENTS (the recorder did not report: is it hearing the microphone?)"),
    );
    if (!after) {
      note(
        "takes.txt",
        `take ${take} (${prompt.what}): clip ${prompt.clip}: NO TAKE EVENT within 15 s: the recording did not end (decision 1947)`,
      );
      throw new Error(`the recording of ${prompt.what} did not end`);
    }
    const ended = after.takes[before.takes.length];
    note(
      "takes.txt",
      `take ${take} (${prompt.what}): clip ${prompt.clip}: take event ${ended.at - playStart} ms after the clip started, ${ended.at - played.end} ms after play-clip.sh returned; ${ended.frames} frames; very_quiet ${ended.very_quiet}; cut_at_limit ${ended.cut_at_limit}`,
    );
    if (ended.cut_at_limit) {
      throw new Error(
        `the take of ${prompt.what} ran to its limit: it did not end by itself (decision 1947)`,
      );
    }
  }
}

// ---- The walk

/** Ctrl+, opens the settings; Esc leaves them (the app listens on the window). */
const keyOnWindow = (init: string) =>
  run(`window.dispatchEvent(new KeyboardEvent("keydown", ${init}));`);
const openSettings = () =>
  keyOnWindow(`{ key: ",", ctrlKey: true, bubbles: true }`);
const leaveSettings = () => keyOnWindow(`{ key: "Escape", bubbles: true }`);

// ---- Leaving "Your voice" during a recording (decision 1965)

const ENTER = "";
const ESCAPE = "";

/** Real keys to whatever has the focus (WebDriver actions). */
async function pressKeys(keys: string[]) {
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

// The app has two windows in one session, as scripts/launcher-drive.ts says:
// the launcher is the same bundle with ?window=launcher.
type Which = "main" | "launcher";
async function switchTo(which: Which) {
  for (const handle of await wd<string[]>("GET", session("/window/handles"))) {
    await wd("POST", session("/window"), { handle });
    const search = await run<string>("return window.location.search");
    if (search.includes("window=launcher") === (which === "launcher")) return;
  }
  throw new Error(`no ${which} window`);
}

const xdotool = (...args: string[]) =>
  spawnSync("xdotool", args, { encoding: "utf8" });
const launcherMapped = () => {
  const found = xdotool("search", "--onlyvisible", "--name", "^Heem launcher$");
  return found.status === 0 && found.stdout.trim() !== "";
};

/** The launcher's global key, an area typed and chosen with Enter. */
async function chooseAreaInLauncher(area: string) {
  await waitFor(
    "the launcher window",
    async () => {
      if (launcherMapped()) return true;
      xdotool("key", "ctrl+space");
      await sleep(3000);
      return launcherMapped();
    },
    30,
  );
  await switchTo("launcher");
  await waitFor("the search line to have the focus", () =>
    run<boolean>(
      `return !!document.activeElement && document.activeElement === document.querySelector("[data-launcher-head] input");`,
    ),
  );
  await run(`document.querySelector("[data-launcher-head] input").select();`);
  await pressKeys(area.split(""));
  await waitFor(`the row "${area}" to be highlighted`, async () =>
    (
      await run<string>(
        `return document.querySelector("[data-launcher-results] [data-highlighted]")?.innerText ?? "";`,
      )
    ).includes(area),
  );
  await pressKeys([ENTER]);
  await switchTo("main");
}

/** Opens "Your voice" and starts a recording; no clip is played. */
async function startRecording() {
  await switchTo("main");
  if (await hasText("Sentence 1 of 5")) return; // a failed step left it running
  await openSettings();
  await click("Voice");
  await clickRow("Your voice");
  await click("Start");
  await waitText("Sentence 1 of 5");
  await waitForLevels();
}

/** The recorder hears the microphone now: new level events come in. */
async function waitForLevels() {
  const before = (await seen()).levels.length;
  await waitFor(
    "new level events of the recorder",
    async () => (await seen()).levels.length > before,
    10,
  );
}

/** The sheet shows and the recording is still behind it; with a picture. */
async function sheetShows(name: string) {
  await waitText("Stop recording?", 10);
  await sleep(500);
  await picture(`leave-${name}-sheet`);
  if (!(await hasText("Sentence 1 of 5")))
    throw new Error("the recording is not behind the sheet");
}

async function keepRecording() {
  await click("Keep recording");
  await waitFor(
    "the sheet to close",
    async () => !(await hasText("Stop recording?")),
  );
  if (!(await hasText("Sentence 1 of 5")))
    throw new Error("Keep recording did not stay on the recording");
  await waitForLevels();
}

/** The widths of the settings' columns now; also kept in layout.txt. */
async function measureSettings() {
  const widths = await run<{
    window: number;
    compact: boolean;
    groups: number;
    page: number;
  }>(
    `const nav = document.querySelector("nav[aria-label='Settings groups']");
     const columns = [...nav.parentElement.children].filter((c) => c.offsetParent);
     return { window: innerWidth, compact: !!nav.closest(".compact"), groups: nav.offsetWidth, page: columns.at(-1).offsetWidth };`,
  );
  note("layout.txt", JSON.stringify(widths));
  return widths;
}

const settingsShown = async () =>
  (await first("//input[@aria-label='Search settings']")) !== null;

async function leaveWhileRecording() {
  // A notification reaches a desktop only with a rule, read once a minute.
  const routedAt = Date.now();
  const deviceId = dbValue(
    `select device_id from devices where device_name='${DEVICE_NAME}'`,
  );
  const secondDevice = (...args: string[]) =>
    bunScript(
      "../proof-second-device.ts",
      [HTTPS_PORT, ADMIN_FILE, ...args],
      join(EVIDENCE, "second-device.txt"),
    );
  await secondDevice("route", deviceId);

  const way = (name: string, title: string, leave: () => Promise<void>) =>
    clause(`leave: ${title} asks first, Keep recording stays`, async () => {
      if (!(await hasText("Sentence 1 of 5"))) await startRecording();
      await leave();
      await sheetShows(name);
      await keepRecording();
      return "the sheet showed; the recorder went on after Keep recording";
    });

  await way("back", "Esc", () => pressKeys([ESCAPE]));
  await way("row", "the row Listening", () => clickRow("Listening"));
  await way("group", "the group Sound", () => click("Sound"));
  await way("search", "the search box", () => typeInto("Search settings", "s"));
  await way("launcher", "an area from the launcher", () =>
    chooseAreaInLauncher("Lists"),
  );

  await clause(
    "leave: Stop on the launcher's sheet opens the area",
    async () => {
      await startRecording();
      await chooseAreaInLauncher("Lists");
      await waitText("Stop recording?", 10);
      await click("Stop");
      await waitFor(
        "the settings to be left",
        async () => !(await settingsShown()),
      );
      await sleep(500);
      await picture("leave-launcher-after-stop");
      return "the settings are left; see desktop-leave-launcher-after-stop";
    },
  );

  await clause("leave: the card list asks first, Stop opens it", async () => {
    await startRecording();
    await sleep(Math.max(0, routedAt + 65_000 - Date.now()));
    // The list opens from four cards on, and a card stays 8 s.
    for (let i = 0; i < 4; i++)
      await fetch("http://127.0.0.1:11434/arm", { method: "POST" });
    const sent = [0, 1, 2, 3].map(async (i) => {
      await sleep(i * 700);
      await secondDevice("notify", `send me notification ${i + 1}`);
    });
    await click("Show all notifications", 40);
    await sheetShows("cards");
    await click("Stop");
    await waitFor("the open card list", () => first(holding("Show less")));
    if (await hasText("Sentence 1 of 5"))
      throw new Error("the recording is still there after Stop");
    await picture("leave-cards-after-stop");
    await Promise.all(sent);
    return "the sheet showed; Stop ended the recording and opened the list";
  });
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
  await recordPageEvents();

  await clause("set-up to the device pane", async () => {
    await click("Get started");
    const link = await first(exact("Type the address"));
    if (link) await wd("POST", session(`/element/${link}/click`), {});
    await typeInto("Server address", `localhost:${HTTPS_PORT}`);
    await click("Continue");
    await waitText("Whose device is this?");
    await click("Continue");
    const before = readdirSync(MAIL_DIR).filter((n) =>
      n.startsWith("mail-"),
    ).length;
    await typeInto("Email", EMAIL);
    await click("Continue");
    const code = await waitFor(
      "the sign-in mail",
      async () => {
        const files = readdirSync(MAIL_DIR).filter((n) =>
          n.startsWith("mail-"),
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
    const codeInput = await waitFor(
      "the code input",
      async () => (await findAll("//input[@aria-label='Code']"))[0],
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
    const next = await first(exact("Continue"));
    if (next) await wd("POST", session(`/element/${next}/click`), {});
    await waitText("Name this device", 30);
    await picture("01-device-pane");
    return "pictures/desktop-01-device-pane";
  });

  await clause("the device is named and granted", async () => {
    await typeInto("Device name", DEVICE_NAME);
    await click("Continue");
    if (AFTER) {
      // The last pane of the set-up: teach the assistant the voice (#607).
      await waitText(`Teach ${ASSISTANT} your voice`, 60);
      await picture("02-setup-step");
      await click("Not now");
    }
    await waitText(`Talk to ${ASSISTANT}`, 60);
    return undefined;
  });

  await clause("the assistant's area shows the card", async () => {
    await click("Assistant");
    if (AFTER) {
      await waitText("Record your voice", 30);
      await picture("03-assistant-area-card-first");
    } else {
      await sleep(2000);
      await picture("03-assistant-area");
    }
    return undefined;
  });

  await clause("settings: the Voice group", async () => {
    await openSettings();
    await click("Voice", 30);
    await waitText("Listening");
    if (AFTER) await waitText("Not recorded");
    await picture("04-settings-voice-group");
    return AFTER ? undefined : "before: only the group is pictured";
  });
  if (!AFTER) return;

  await clause("the page Your voice has room beside the groups", async () => {
    await clickRow("Your voice");
    await sleep(1000);
    await picture("05-your-voice-at-normal-width");
    const widths = await measureSettings();
    if (widths.page < 300)
      throw new Error(`the page has no room: ${JSON.stringify(widths)}`);
    // The groups column is as wide as the SideBar (issue #622).
    const wanted = widths.compact ? 216 : 240;
    if (widths.groups !== wanted)
      throw new Error(`groups want ${wanted}: ${JSON.stringify(widths)}`);
    return JSON.stringify(widths);
  });
  // PROOF_WINDOW_WIDTH: the rest of the run in a window of this width, for a
  // build whose settings have no room at the normal width (under 768 the
  // columns stand under each other). The app itself is not changed.
  if (process.env.PROOF_WINDOW_WIDTH) {
    await wd("POST", session("/window/rect"), {
      x: 0,
      y: 0,
      width: Number(process.env.PROOF_WINDOW_WIDTH),
      height: 880,
    });
    await sleep(1000);
  }

  await clause("Start is on the page and takes a click", async () => {
    await clickRow("Your voice");
    const widths = await measureSettings();
    // What a mouse would hit in the middle of the button, before and after
    // the page is scrolled to it.
    const start = await run<{ unscrolled: boolean; scrolled: boolean }>(
      `const button = [...document.querySelectorAll("button")].find((b) => b.innerText.trim() === "Start" && b.offsetParent);
       if (!button) return { unscrolled: false, scrolled: false };
       const hit = () => {
         const r = button.getBoundingClientRect();
         return r.width > 0 && button.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2));
       };
       const unscrolled = hit();
       button.scrollIntoView({ block: "center" });
       return { unscrolled, scrolled: hit() };`,
    );
    await picture("05-start-button");
    const found = JSON.stringify({ ...widths, start });
    if (!start.scrolled) throw new Error(`Start cannot be hit: ${found}`);
    return found;
  });

  await clause("the page Your voice, before the first recording", async () => {
    await clickRow("Your voice");
    await waitText("What it takes");
    await picture("05-your-voice-start");
    return `server state: ${dbValue("select count(*) from voice_recordings")} recordings`;
  });

  // ---- (a) the recording, 10 takes, then enrolment.done
  await clause(
    "(a) the person records the sentences and the wake word",
    async () => {
      await click("Start");
      const takes = await recordAllTakes("06-take", 2);
      await waitText("knows your voice now", 90).catch(async () => {
        await picture("11-sending-or-stuck");
        throw new Error("the page never said that the voice is known");
      });
      await picture("12-done");
      return `${takes} takes`;
    },
  );
  await clause("(a) the server answered enrolment.done", async () => {
    const events = await seen();
    writeFileSync(
      join(EVIDENCE, "enrolment-page-events.json"),
      JSON.stringify(events, null, 2),
    );
    const types = events.bridge.map((event) => event.type);
    if (!types.includes("enrolment.done")) {
      throw new Error(
        `no enrolment.done reached the page (saw ${types.join(", ")})`,
      );
    }
    if (types.includes("enrolment.refused"))
      throw new Error("enrolment.refused came too");
    const rows = Number(dbValue("select count(*) from voice_recordings"));
    note(
      "db-after-enrolment.txt",
      db(
        "select person_id, recording_position, wake_word, sentence_id, length(audio_frames) as bytes from voice_recordings order by recording_position",
      ),
    );
    note(
      "db-after-enrolment.txt",
      db(
        "select person_id, recorded_since, (select count(*) from voiceprints v where v.person_id = r.person_id) as voiceprints from recorded_voices r",
      ),
    );
    if (rows !== 10) throw new Error(`${rows} voice_recordings rows, want 10`);
    const prints = Number(dbValue("select count(*) from voiceprints"));
    if (prints !== 1) throw new Error(`${prints} voiceprints rows, want 1`);
    return "enrolment.done on the page, 10 recordings and a voiceprint on the server";
  });
  await clause("the page says the voice is recorded", async () => {
    await click("Done");
    await waitText("Delete my voice");
    await picture("13-recorded");
    return undefined;
  });

  // ---- (b) the voice is recognised, another one is not
  await clause("(b) the same voice is recognised in a request", async () => {
    const result = await roomHears("same-voice", ["wake.wav", "request1.wav"]);
    if (!result.startsWith("recognised"))
      throw new Error(`the room got: ${result}`);
    return result;
  });
  await clause("(b) another voice is a guest (negative control)", async () => {
    const result = await roomHears("other-voice", ["ow1.wav", "orequest.wav"]);
    if (result !== "guest") throw new Error(`the room got: ${result}`);
    return result;
  });

  // ---- a new wake word: only that one is recorded (#608, #606)
  await clause("a new wake word shows its card and page", async () => {
    await bunScript(
      "add-wake-word.ts",
      [HTTPS_PORT, ADMIN_FILE, NEW_WAKE_PHRASE],
      join(EVIDENCE, "add-wake-word.txt"),
    );
    await leaveSettings();
    await click("Assistant");
    await waitText("has a new wake word", 30);
    await picture("14-assistant-area-card-new-wake-word");
    await openSettings();
    await click("Voice");
    await clickRow("Your voice");
    await waitText("has a new wake word", 30);
    await picture("15-new-wake-word-page");
    return undefined;
  });
  await clause("only the new wake word is recorded", async () => {
    await click("Start");
    const takes = await recordAllTakes("16-new-wake-word-take");
    if (takes !== 5)
      throw new Error(`${takes} takes, want 5 (only the new wake word)`);
    await waitText("knows your voice now", 90);
    await click("Done");
    await waitText("Delete my voice");
    note(
      "db-after-new-wake-word.txt",
      db(
        "select wake_word, sentence_id, count(*) as recordings from voice_recordings group by wake_word, sentence_id",
      ),
    );
    const rows = Number(dbValue("select count(*) from voice_recordings"));
    if (rows !== 15) throw new Error(`${rows} voice_recordings rows, want 15`);
    return "15 recordings: the old 10 kept, 5 of the new wake word added";
  });

  // ---- (c) delete, then the same voice is a guest
  await clause("(c) the person deletes their voice", async () => {
    await clickRow("Delete my voice");
    await waitText("Delete your voice?");
    await picture("17-delete-sheet");
    await click("Delete");
    await waitText("Your voice is deleted.", 20);
    await picture("18-deleted");
    const left = [
      "select count(*) from voice_recordings",
      "select count(*) from voiceprints",
      "select count(*) from recorded_voices",
    ].map(dbValue);
    note(
      "db-after-delete.txt",
      `voice_recordings ${left[0]}, voiceprints ${left[1]}, recorded_voices ${left[2]}`,
    );
    if (left.some((count) => count !== "0")) {
      throw new Error(`the server still holds the voice: ${left.join("/")}`);
    }
    const events = await seen();
    writeFileSync(
      join(EVIDENCE, "enrolment-page-events-after-delete.json"),
      JSON.stringify(events, null, 2),
    );
    return "recordings, voiceprint and recorded_voices are empty";
  });
  await clause("(c) the same voice is now a guest", async () => {
    const result = await roomHears("after-delete", [
      "wake.wav",
      "request1.wav",
    ]);
    if (result !== "guest")
      throw new Error(`the room got: ${result} (want guest)`);
    return result;
  });

  await leaveWhileRecording();

  await switchTo("main");
  const levels = (await seen()).levels.length;
  note("drive-notes.txt", `level events seen in all: ${levels}`);
}

try {
  await main();
} finally {
  await wd("DELETE", session("")).catch(() => {});
}
if (failedClauses > 0) {
  console.error(`${failedClauses} clause(s) failed`);
  process.exit(1);
}
