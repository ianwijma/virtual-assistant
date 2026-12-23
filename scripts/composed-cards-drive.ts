/// <reference types="node" />
// Drives the composed cards proof with no person. Run by
// scripts/composed-cards-proof.sh, which starts the server, the stand-in for
// OpenRouter, the music server and tauri-driver, and sets the environment.
//
// The clauses, in order:
//   1. a person signs in in the real desktop app,
//   2. the admin connects the music source, and its track streams,
//   3. in the app's Chat: a typed line brings one card (after a mistake of the
//      model), Save sends what was entered and switches it off, the model gets
//      the values, a normal line is answered, a link button opens its address
//      only when pressed, the thread keeps its end in view unless the person
//      scrolled up, and an answer while the server is stopped is taken once
//      after it is back, with pictures,
//   4. the media player in the app's Chat
//      (scripts/composed-cards-media-drive.ts),
//   5. from a second device that says it draws cards: the card is composed,
//      sent and answered, and the values come back to the model,
//   6. from that device: a player card is made from what `media.find` found.
//
// Each clause passes or fails on its own, and a failed one does not stop the
// run. It passes only when the thing it names was seen. The result is written
// to EVIDENCE/drive-clauses.txt.
import { type ChildProcess, spawn } from "node:child_process";
import {
  existsSync,
  openSync,
  readdirSync,
  readFileSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { mediaInTheApp } from "./composed-cards-media-drive";

const env = (name: string): string => {
  const value = process.env[name];
  if (value === undefined) throw new Error(`${name} is not set`);
  return value;
};

const DRIVER_URL = env("DRIVER_URL");
const APP_BINARY = env("APP_BINARY");
const EVIDENCE = env("EVIDENCE");
const MAIL_DIR = env("MAIL_DIR");
const EMAIL = env("EMAIL");
const DEVICE_NAME = env("DEVICE_NAME");
const HTTPS_PORT = env("HTTPS_PORT");
const ADMIN_FILE = env("ADMIN_FILE");
const MUSIC_FOLDER = env("MUSIC_FOLDER");
const REQUESTS_FILE = env("REQUESTS_FILE");
const OPENED_FILE = env("OPENED_FILE");
const ASSISTANT = "Heem";

/** What a person types; scripts/stub-openrouter.ts chooses its reply by it. */
const CARD_LINE = "show me a card with inputs";
const MUSIC_LINE = "play the test track";
const TRACK_TITLE = "Heem Proof Tone";
/** A name that a careless text would garble. */
const EMOJI = "🎉";
const TYPED_NAME = `Ada "A" <b>O'Neil</b> café ${EMOJI}`;
/** The address of the link card of scripts/stub-openrouter.ts. */
const LINK_ADDRESS = "https://example.org/heem-proof?from=card";

const ELEMENT = "element-6066-11e4-a52e-4f735466cecf";
const ENTER = "\uE007";
const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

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
}

type Handle = string;

async function findAll(using: "css selector" | "xpath", value: string) {
  const found = await wd<Record<string, string>[]>(
    "POST",
    session("/elements"),
    { using, value },
  );
  return found.map((element) => element[ELEMENT]);
}

const run = <T>(script: string, ...args: unknown[]) =>
  wd<T>("POST", session("/execute/sync"), { script, args });

/** The first displayed element of an xpath, or null. */
async function first(xpath: string): Promise<Handle | null> {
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
const clickableXpath = (text: string) =>
  `(//button|//a|//*[@role='button' or @role='tab' or @role='menuitem' or @role='radio' or @role='option'])` +
  `[normalize-space(.)=${quote(text)} or @aria-label=${quote(text)}]`;

const clickHandle = (handle: Handle) =>
  wd("POST", session(`/element/${handle}/click`), {});

async function click(text: string, seconds = 30) {
  await clickHandle(
    await waitFor(
      `"${text}" to be there`,
      () => first(clickableXpath(text)),
      seconds,
    ),
  );
}

/** Types into a field named by its label, aria-label or placeholder. */
async function typeInto(label: string, text: string) {
  const q = quote(label);
  const handle = await waitFor(`the field "${label}"`, () =>
    first(
      `//input[@aria-label=${q} or @placeholder=${q}]` +
        `|//label[normalize-space(.)=${q}]/following::input[1]` +
        `|//textarea[@aria-label=${q} or @placeholder=${q}]`,
    ),
  );
  await clickHandle(handle);
  await wd("POST", session(`/element/${handle}/value`), { text });
}

const bodyText = () => run<string>("return document.body.innerText");

async function waitText(text: string, seconds = 30) {
  await waitFor(
    `the text "${text}"`,
    async () => (await bodyText()).includes(text),
    seconds,
  );
}

async function screenshot(name: string) {
  if (!sessionId) return;
  const png = await wd<string>("GET", session("/screenshot"));
  writeFileSync(join(EVIDENCE, `${name}.png`), Buffer.from(png, "base64"));
}

// ---- A device over the server's own connection

type Body = Record<string, unknown>;
type Envelope = { type: string; id: number; re?: number; body: Body };

/** The admin device that proof-setup.ts kept, connected with these abilities. */
async function connectDevice(capabilities: Body) {
  const admin = JSON.parse(readFileSync(ADMIN_FILE, "utf8")) as {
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
  const send = (type: string, body: Body) => {
    const id = next++;
    socket.send(JSON.stringify({ type, id, body }));
    return id;
  };
  /** Takes the first message that fits, waiting for it. */
  const take = (what: string, fits: (message: Envelope) => boolean) =>
    waitFor(what, async () => {
      const at = inbox.findIndex(fits);
      return at >= 0 ? inbox.splice(at, 1)[0] : null;
    });
  const ask = async (type: string, body: Body, answer: string) => {
    const id = send(type, body);
    const reply = await take(answer, (message) => message.re === id);
    if (reply.type !== answer)
      throw new Error(
        `${type}: wanted ${answer}, got ${reply.type} ${JSON.stringify(reply.body)}`,
      );
    return reply.body;
  };
  /** The assistant's next whole line. */
  const line = async () => {
    let words = "";
    for (;;) {
      const { body } = await take(
        "the assistant's words",
        (message) =>
          message.type === "voice.text" && message.body.from === "assistant",
      );
      words += body.append as string;
      if (body.done) return words;
    }
  };
  await ask(
    "session.hello",
    {
      version: { major: 1, minor: 0 },
      app_version: "proof",
      credential: admin.credential,
      capabilities,
    },
    "session.welcome",
  );
  /** A message of this type that has arrived already. */
  const arrived = (type: string) =>
    inbox.find((message) => message.type === type);
  return { send, take, arrived, ask, line, close: () => socket.close() };
}

// ---- Clauses

const clauses: string[] = [];
let failed = 0;
/** What a step returns when the thing it names cannot be seen yet. */
type Pending = { pending: string };
async function clause(
  name: string,
  body: () => Promise<string | Pending>,
  shot?: string,
) {
  let line: string;
  try {
    const seen = await body();
    line =
      typeof seen === "string"
        ? `${name}: ok (${seen})`
        : `${name}: pending (${seen.pending})`;
  } catch (error) {
    failed += 1;
    line = `${name}: failed (${String(error).replace(/\s+/g, " ").slice(0, 300)})`;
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

const mails = () =>
  readdirSync(MAIL_DIR).filter((name) => name.startsWith("mail-"));

async function signIn() {
  await click("Get started");
  // The server search may find nothing: then the address field is already
  // shown, otherwise the link opens it.
  const link = await first(clickableXpath("Type the address"));
  if (link) await clickHandle(link);
  await typeInto("Server address", `localhost:${HTTPS_PORT}`);
  await click("Continue");
  await waitText("Whose device is this?");
  await click("Continue");
  const before = mails().length;
  await typeInto("Email", EMAIL);
  await click("Continue");
  const code = await waitFor(
    "the sign-in mail",
    async () => {
      const files = mails();
      if (files.length <= before) return null;
      const mail = readFileSync(
        join(MAIL_DIR, `mail-${files.length}.txt`),
        "utf8",
      );
      return mail.match(/sign-in code: (\d{6})/)?.[1];
    },
    60,
  );
  // The code's input is invisible (boxes are drawn over it): focus it and
  // send the keys to it.
  const input = await waitFor(
    "the code input",
    async () => (await findAll("css selector", "input[aria-label='Code']"))[0],
  );
  await run("arguments[0].focus()", { [ELEMENT]: input });
  await wd("POST", session("/actions"), {
    actions: [
      {
        type: "key",
        id: "keyboard",
        actions: [...code].flatMap((key) => [
          { type: "keyDown", value: key },
          { type: "keyUp", value: key },
        ]),
      },
    ],
  });
  await sleep(500);
  // The code may continue by itself on the sixth digit.
  const next = await first(clickableXpath("Continue"));
  if (next) await clickHandle(next);
  await typeInto("Device name", DEVICE_NAME);
  await click("Continue");
  // With a microphone the app offers to learn the person's voice first.
  await waitFor(
    "the Overview",
    async () => {
      const later = await first(clickableXpath("Not now"));
      if (later) await clickHandle(later);
      return (await bodyText()).includes(`Talk to ${ASSISTANT}`);
    },
    60,
  );
}

async function connectMusic() {
  const read = (name: string) =>
    readFileSync(join(MUSIC_FOLDER, name), "utf8").trim();
  const device = await connectDevice({});
  try {
    const answer = await device.ask(
      "media.source.connect",
      {
        source_kind: "open_subsonic",
        display_name: "Proof music",
        base_url: read("address"),
        account_name: read("account"),
        secret: read("password"),
      },
      "media.source.connected",
    );
    const found = (await device.ask(
      "media.find",
      { query: TRACK_TITLE, find_kind: "track" },
      "media.found",
    )) as { items: { source_id: string; item_id: string; title: string }[] };
    const track = found.items.find((item) => item.title === TRACK_TITLE);
    if (!track) throw new Error(`${TRACK_TITLE} was not found`);
    const ready = (await device.ask(
      "media.play",
      { source_id: track.source_id, item_id: track.item_id },
      "media.play_ready",
    )) as { playback: { stream_url: string } };
    const url = new URL(
      ready.playback.stream_url,
      `https://localhost:${HTTPS_PORT}`,
    );
    const sound = await fetch(url, {
      headers: { range: "bytes=0-999" },
      tls: { rejectUnauthorized: false },
    } as RequestInit);
    const bytes = (await sound.arrayBuffer()).byteLength;
    if (sound.status !== 206 || bytes !== 1000)
      throw new Error(`the stream answered ${sound.status}, ${bytes} bytes`);
    return `source ${(answer.source as Body).source_id}, ${TRACK_TITLE} streams`;
  } finally {
    device.close();
  }
}

/** A YouTube source, whose search the server asks of the stand-in. */
async function connectVideos() {
  const device = await connectDevice({});
  try {
    await device.ask(
      "media.source.connect",
      {
        source_kind: "youtube",
        display_name: "Proof videos",
        base_url: null,
        account_name: null,
        // Made up: it only reaches the stand-in.
        secret: "not-a-real-key",
      },
      "media.source.connected",
    );
    return "connected";
  } finally {
    device.close();
  }
}

const cardDevice = () =>
  connectDevice({
    screen: true,
    text_input: true,
    a2ui_catalog: 2,
    media: true,
  });

async function assistantId(device: Awaited<ReturnType<typeof cardDevice>>) {
  const listed = (await device.ask(
    "assistants.list",
    {},
    "assistants.listed",
  )) as { assistants: { assistant: string }[] };
  return listed.assistants[0].assistant;
}

async function cardAndAnswer() {
  const device = await cardDevice();
  try {
    const assistant = await assistantId(device);
    device.send("voice.typed", { assistant, text: CARD_LINE });
    const card = (
      await device.take("a2ui.card", (message) => message.type === "a2ui.card")
    ).body;
    writeFileSync(
      join(EVIDENCE, "card.json"),
      `${JSON.stringify(card, null, 2)}\n`,
    );
    await device.line();
    const result = await device.ask(
      "a2ui.answer",
      {
        card_id: card.card_id,
        assistant,
        action_name: "save",
        action_values: { name: TYPED_NAME },
        entered_values: { form: { name: TYPED_NAME, updates: true } },
      },
      "a2ui.answer_result",
    );
    if (result.outcome !== "accepted")
      throw new Error(`the answer was ${String(result.outcome)}`);
    const words = await device.line();
    // The values arrive as JSON, so the typed text is escaped as JSON is.
    if (!words.includes(JSON.stringify(TYPED_NAME)))
      throw new Error(`the reply does not repeat the name: ${words}`);
    return `card ${String(card.card_id)}, the reply repeats the name`;
  } finally {
    device.close();
  }
}

async function playerCard() {
  const device = await cardDevice();
  try {
    const assistant = await assistantId(device);
    device.send("voice.typed", { assistant, text: MUSIC_LINE });
    const words = await device.line();
    // A card is sent before the words.
    const card = device.arrived("a2ui.card");
    if (JSON.stringify(card?.body ?? {}).includes("MediaPlayer"))
      return `card ${String(card?.body.card_id)}`;
    throw new Error(`no player card came: ${words}`);
  } finally {
    device.close();
  }
}

// ---- The cards in the app

type DrawnCard = {
  text: string;
  switchedOff: boolean;
  status: string;
};

/** The cards Chat draws, in order. */
const drawnCards = () =>
  run<DrawnCard[]>(
    `return [...document.querySelectorAll('[role=group][aria-label=Card]')].map((card) => ({
       text: card.innerText,
       switchedOff: card.querySelector('[inert]') !== null,
       status: card.querySelector('[role=status]')?.textContent ?? "",
     }));`,
  );

/** The bubbles of one side of the thread. */
const bubbles = (side: "me" | "assistant") =>
  run<string[]>(
    `return [...document.querySelectorAll('[data-side=' + arguments[0] + ']')]
       .map((bubble) => bubble.innerText.trim());`,
    side,
  );

/** The assistant's bubble that holds these words, once it is there. */
const reply = (words: string) =>
  waitFor(
    `the reply "${words}"`,
    async () =>
      (await bubbles("assistant")).find((text) => text.includes(words)),
    60,
  );

const say = (text: string) =>
  typeInto(`Message ${ASSISTANT}`, `${text}${ENTER}`);

type ModelRequest = {
  messages: { role: string; content: string | { text?: string }[] | null }[];
};

/** What the stand-in was asked so far. */
const requests = (): ModelRequest[] =>
  readFileSync(REQUESTS_FILE, "utf8")
    .split("\n")
    .filter(Boolean)
    .map((line) => JSON.parse(line) as ModelRequest);

const textOf = (content: ModelRequest["messages"][number]["content"]) =>
  typeof content === "string"
    ? content
    : (content ?? []).map((part) => part.text ?? "").join("");

/** A thing inside the card at this place (from 1). */
const inCard = (card: number, xpath: string) =>
  waitFor(`${xpath} in card ${card}`, () =>
    first(`(//*[@role='group' and @aria-label='Card'])[${card}]${xpath}`),
  );

const opened = () =>
  existsSync(OPENED_FILE) ? readFileSync(OPENED_FILE, "utf8") : "";

/** Where the thread is scrolled to, and how much of it lies below. */
const threadScroll = () =>
  run<{ top: number; below: number }>(
    `let at = [...document.querySelectorAll('[data-side]')].at(-1);
     while (at && getComputedStyle(at).overflowY !== 'auto') at = at.parentElement;
     return { top: Math.round(at.scrollTop),
       below: Math.round(at.scrollHeight - at.scrollTop - at.clientHeight) };`,
  );

/** The thread's scroller at its foot, as a person who scrolls all the way down. */
const scrollToFoot = () =>
  run(
    `let at = document.querySelector('[data-side]');
     while (at && getComputedStyle(at).overflowY !== 'auto') at = at.parentElement;
     at.scrollTop = at.scrollHeight;`,
  );

/** Notes each scroll of the thread and each change of its height, from now on. */
const traceThread = () =>
  run(
    `let at = document.querySelector('[data-side]');
     while (at && getComputedStyle(at).overflowY !== 'auto') at = at.parentElement;
     window.__threadTrace = [];
     const started = performance.now();
     const note = (what) => window.__threadTrace.push([Math.round(performance.now() - started),
       what, Math.round(at.scrollTop), at.scrollHeight, at.clientHeight]);
     at.addEventListener("scroll", () => note("scroll"));
     const resized = new ResizeObserver(() => note("resize"));
     resized.observe(at);
     resized.observe(at.firstElementChild);
     new MutationObserver(() => note("change")).observe(at, { childList: true, subtree: true, characterData: true });
     note("start");`,
  );

async function endInView(): Promise<string> {
  // Time for the thread to scroll and the bubble to arrive.
  await sleep(2000);
  const { below } = await threadScroll();
  if (below > 4) throw new Error(`${below}px of the thread lie below`);
  return `${below}px below`;
}

/** Enters the name and ticks the box of the inputs card at this place. */
async function fillCard(card: number) {
  const field = await inCard(
    card,
    "//label[normalize-space(.)='Your name']/following::input[1]",
  );
  await clickHandle(field);
  // WebKit's driver drops a character outside the basic plane when it sends
  // keys, so the emoji goes in as a paste or an emoji picker would: as
  // inserted text.
  await wd("POST", session(`/element/${field}/value`), {
    text: TYPED_NAME.replace(EMOJI, ""),
  });
  await run("document.execCommand('insertText', false, arguments[0])", EMOJI);
  const typed = await run<string>("return arguments[0].value", {
    [ELEMENT]: field,
  });
  if (typed !== TYPED_NAME)
    throw new Error(`the field holds ${JSON.stringify(typed)}`);
  await clickHandle(
    await inCard(card, "//label[normalize-space(.)='Keep me posted']"),
  );
}

const pressSave = async (card: number) =>
  clickHandle(await inCard(card, "//button[normalize-space(.)='Save']"));

/** What the model was told of an answer: the values, or nothing. */
function enteredIn(request: ModelRequest): string | undefined {
  const said = textOf(
    request.messages.findLast((message) => message.role === "user")?.content ??
      null,
  );
  return said.split("exactly as typed: ")[1];
}

/** Throws unless these are the values that were entered. */
function checkEntered(entered: string) {
  const values = JSON.parse(entered) as {
    action_values: { name?: string };
    entered_values: { form?: { name?: string; updates?: boolean } };
  };
  const { form } = values.entered_values;
  if (
    values.action_values.name !== TYPED_NAME ||
    form?.name !== TYPED_NAME ||
    form.updates !== true
  )
    throw new Error(`the values are ${entered}`);
}

async function cardsInTheApp() {
  // How many requests the stand-in had before Save was pressed.
  let askedBeforeSave = 0;
  let linkCardBelow: number | undefined;

  await clause(
    "cards are offered right after signing in",
    async () => {
      await click("Chat");
      await say(CARD_LINE);
      const words = await waitFor(
        "the reply",
        async () =>
          (await bubbles("assistant")).find((text) =>
            /Here is the card|not offered cards/.test(text),
          ),
        60,
      );
      if (!words.includes("Here is the card."))
        throw new Error(`the reply: ${words}`);
      return words;
    },
    "app-0-first-run",
  );

  await clause(
    "one card is drawn in Chat, after a mistake",
    async () => {
      await reply("Here is the card.");
      const results = requests()
        .flatMap((request) => request.messages)
        .filter((message) => message.role === "tool")
        .map((message) => textOf(message.content));
      if (!results.some((result) => result.includes('"error"')))
        throw new Error("the model was told of no mistake");
      const cards = await drawnCards();
      if (cards.length !== 1)
        throw new Error(`${cards.length} cards are drawn`);
      const missing = [
        "A few details",
        "Your name",
        "Keep me posted",
        "How many",
        "Size",
        "Save",
      ].filter((words) => !cards[0].text.includes(words));
      if (missing.length || cards[0].switchedOff)
        throw new Error(
          `missing: ${missing.join(", ")}; off: ${cards[0].switchedOff}`,
        );
      const refusal = results.find((result) => result.includes('"error"'));
      return `1 card, open; the model was first told ${refusal?.slice(0, 120)}`;
    },
    "app-1-card",
  );

  await clause("the thread ends in view after a card", endInView);

  await clause(
    "Save switches the card off, shows no line, and the reply follows",
    async () => {
      await traceThread();
      await fillCard(1);
      await screenshot("app-2-filled");
      const mine = await bubbles("me");
      askedBeforeSave = requests().length;
      await pressSave(1);
      await reply("You entered:");
      const card = await waitFor("the card to be answered", async () => {
        const [drawn] = await drawnCards();
        return drawn?.status === "Answered" ? drawn : null;
      });
      if (!card.switchedOff) throw new Error("the card still takes input");
      const after = await bubbles("me");
      if (JSON.stringify(after) !== JSON.stringify(mine))
        throw new Error(`the person's lines are ${JSON.stringify(after)}`);
      return `switched off ("Answered"), the person's lines stay ${mine.length}`;
    },
    "app-3-answered",
  );

  await clause("the model got the entered values", async () => {
    const request = await waitFor(
      "the request after Save",
      async () => requests()[askedBeforeSave],
    );
    const entered = enteredIn(request);
    if (!entered) throw new Error("the model was told of no answer");
    checkEntered(entered);
    return entered;
  });

  await clause("a normal line is answered", async () => {
    await say("good evening");
    return reply("You said: good evening");
  });

  await clause(
    "the thread follows to the newest words",
    endInView,
    "app-4-line",
  );
  writeFileSync(
    join(EVIDENCE, "thread-scroll-trace.json"),
    `${JSON.stringify(await run("return window.__threadTrace"))}\n`,
  );

  await clause(
    "a link button opens its address, and only on the press",
    async () => {
      await say("show me a card with a link");
      await reply("Here is the link.");
      const button = await inCard(
        2,
        "//button[normalize-space(.)='Open the page']",
      );
      await sleep(2000);
      // Judged by the step after this one, before the press scrolls.
      linkCardBelow = (await threadScroll()).below;
      if (opened()) throw new Error(`opened before the press: ${opened()}`);
      await screenshot("app-5-link");
      await clickHandle(button);
      await waitFor("the opener", async () => opened(), 15);
      await sleep(1000);
      if (opened() !== `${LINK_ADDRESS}\n`)
        throw new Error(`the opener got ${JSON.stringify(opened())}`);
      return `nothing opened before the press, then ${LINK_ADDRESS}`;
    },
    "app-6-link-pressed",
  );

  await clause("the thread ends in view after a later card", async () => {
    if (linkCardBelow === undefined) throw new Error("no link card came");
    if (linkCardBelow > 4)
      throw new Error(`${linkCardBelow}px of the thread lay below`);
    return `${linkCardBelow}px below`;
  });

  await clause(
    "a person who scrolled up is not pulled down by a reply",
    async () => {
      await scrollToFoot();
      await sleep(1000);
      const foot = await threadScroll();
      // The wheel, over the thread.
      await wd("POST", session("/actions"), {
        actions: [
          {
            type: "wheel",
            id: "wheel",
            actions: [
              { type: "scroll", x: 800, y: 400, deltaX: 0, deltaY: -300 },
            ],
          },
        ],
      });
      await sleep(1000);
      const up = await threadScroll();
      if (up.top >= foot.top)
        throw new Error(`the wheel did not scroll up: ${up.top}`);
      await say("good night");
      await reply("You said: good night");
      await sleep(2000);
      const after = await threadScroll();
      await screenshot("app-7-scrolled-up");
      // Back to the foot, as the person would, for the steps after this one.
      await scrollToFoot();
      if (Math.abs(after.top - up.top) > 1)
        throw new Error(`the thread moved from ${up.top} to ${after.top}`);
      return `scrolled up to ${up.top} by the wheel; after the reply still ${after.top}, ${after.below}px below`;
    },
  );

  await clause(
    "an answer with the server stopped says so, and is taken once after",
    async () => {
      await say("show me another card with inputs");
      await waitFor("the third card", async () => (await drawnCards()).at(2));
      await fillCard(3);
      const seen = await watchBridge();
      await stopServer();
      await waitFor("the app to see it", () => seen("session.connect_failed"));
      const before = requests().length;
      const answersBefore = (await bubbles("assistant")).filter((words) =>
        words.startsWith("You entered:"),
      ).length;
      await pressSave(3);
      const refused = await waitFor("the card's line", async () => {
        const card = (await drawnCards())[2];
        return card.text.includes("Not sent. Try again.") ? card : null;
      });
      if (refused.switchedOff) throw new Error("the card is switched off");
      await screenshot("app-8-not-sent");
      await startServer();
      await waitFor("the app to be back", () => seen("session.welcome"), 90);
      await sleep(1000);
      await pressSave(3);
      await waitFor("the card to be answered", async () => {
        const card = (await drawnCards())[2];
        return card.status === "Answered" && card.switchedOff ? card : null;
      });
      await waitFor(
        "the reply",
        async () =>
          (await bubbles("assistant")).filter((words) =>
            words.startsWith("You entered:"),
          ).length > answersBefore,
        60,
      );
      // Time for a second answer to show, if one was sent.
      await sleep(3000);
      const answers = requests()
        .slice(before)
        .map(enteredIn)
        .filter((entered) => entered !== undefined);
      if (answers.length !== 1)
        throw new Error(`the model got ${answers.length} answers`);
      checkEntered(answers[0]);
      return `"Not sent. Try again." with the card open; after the restart 1 answer: ${answers[0]}`;
    },
    "app-9-sent-again",
  );

  await clause("the app's window cannot be scrolled", async () => {
    // What reaches below the window although nothing is meant to.
    const found = await run<{
      beyond: number;
      scrolled: number;
      reaching: string[];
    }>(
      `const page = document.scrollingElement;
       const reaching = [...document.querySelectorAll('body *')]
         .filter((node) => getComputedStyle(node).position === 'absolute'
           && node.getBoundingClientRect().bottom + page.scrollTop > innerHeight + 1)
         .map((node) => node.tagName.toLowerCase() + '.' + String(node.className).split(' ').slice(0, 3).join('.'));
       return { beyond: page.scrollHeight - innerHeight, scrolled: Math.round(page.scrollTop),
         reaching: [...new Set(reaching)].slice(0, 4) };`,
    );
    // Put back, so that the pictures after this one show the whole window.
    await run("document.scrollingElement.scrollTop = 0");
    if (found.beyond > 0)
      throw new Error(
        `${found.beyond}px below the window, scrolled ${found.scrolled}px; absolute and below: ${found.reaching.join(", ")}`,
      );
    return "nothing below the window";
  });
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

async function stopServer() {
  process.kill(serverPid, "SIGINT");
  await waitFor("the server to stop", async () => !(await serverListens()));
}

/** On the same data, with the same settings as the script gave the first. */
async function startServer() {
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
      },
    },
  );
  serverPid = ownServer.pid as number;
  await waitFor("the server to start", serverListens, 60);
}

/** Notes what the core hands the page from now on; asks whether a type came. */
async function watchBridge() {
  await run(
    `window.__bridgeSeen = [];
     const tauri = window.__TAURI_INTERNALS__;
     const handler = tauri.transformCallback((event) => {
       try { window.__bridgeSeen.push(JSON.parse(String(event.payload)).type); } catch {}
     });
     tauri.invoke("plugin:event|listen", { event: "heem-bridge:message", target: { kind: "Any" }, handler });`,
  );
  return (type: string) =>
    run<boolean>("return window.__bridgeSeen.includes(arguments[0])", type);
}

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

  await clause(
    "a person signs in in the desktop app",
    async () => {
      await signIn();
      return DEVICE_NAME;
    },
    "01-signed-in",
  );
  await clause("the music source is connected", connectMusic);
  await cardsInTheApp();

  await mediaInTheApp({
    run,
    first,
    clickHandle,
    clickAt: (x, y) =>
      wd("POST", session("/actions"), {
        actions: [
          {
            type: "pointer",
            id: "mouse",
            actions: [
              { type: "pointerMove", duration: 0, x, y },
              { type: "pointerDown", button: 0 },
              { type: "pointerUp", button: 0 },
            ],
          },
        ],
      }),
    click,
    say,
    waitFor,
    sleep,
    clause,
    screenshot,
    element: (handle) => ({ [ELEMENT]: handle }),
    connectVideos,
  });

  await clause(
    "a composed card is answered, and the values come back",
    cardAndAnswer,
  );
  await clause("a player card is made from what was found", playerCard);
}

try {
  await main();
} catch (error) {
  failed += 1;
  clauses.push(`stopped: ${String(error)}`);
  console.error(`[drive] stopped: ${String(error)}`);
  await screenshot("99-stopped").catch(() => {});
} finally {
  if (sessionId) await wd("DELETE", session("")).catch(() => {});
  ownServer?.kill("SIGINT");
  writeFileSync(join(EVIDENCE, "drive-clauses.txt"), `${clauses.join("\n")}\n`);
  process.exitCode = failed > 0 ? 1 : 0;
}
