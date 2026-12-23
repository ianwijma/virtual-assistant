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
//      the values, a normal line is answered, and a link button opens its
//      address only when pressed, with pictures,
//   4. from a second device that says it draws cards: the card is composed,
//      sent and answered, and the values come back to the model,
//   5. from that device: a player card is made from what `media.find` found.
// The player card is not built yet: its places are marked with NEXT.
//
// Each clause passes, fails or is pending on its own, and a failed one does not
// stop the run. It passes only when the thing it names was seen; step 5 is
// pending until the card is built. The result is written to
// EVIDENCE/drive-clauses.txt.
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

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
    // Until `MediaPlayer` is in the catalogue the server refuses it, and the
    // stand-in says so. NEXT (PR 9): take this branch out.
    if (words.includes("Component 'MediaPlayer' is not defined"))
      return { pending: "MediaPlayer is not in the catalogue yet" };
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

/** Closes the app and opens it again, on the same data. */
async function restartApp() {
  await wd("DELETE", session(""));
  sessionId = "";
  await openApp();
  await waitFor(
    "the app's areas",
    async () => {
      const later = await first(clickableXpath("Not now"));
      if (later) await clickHandle(later);
      return first(clickableXpath("Chat"));
    },
    60,
  );
}

async function cardsInTheApp() {
  // How many requests the stand-in had before Save was pressed.
  let askedBeforeSave = 0;
  let offered = false;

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
      offered = true;
      return words;
    },
    "app-0-first-run",
  );
  // The server takes a device's abilities from its hello on each connection,
  // so the steps below can still be walked when the first run has none.
  if (!offered) await restartApp();

  await clause(
    "one card is drawn in Chat, after a mistake",
    async () => {
      await click("Chat");
      if (!offered) await say(CARD_LINE);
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

  await clause(
    "Save switches the card off, shows no line, and the reply follows",
    async () => {
      const field = await inCard(
        1,
        "//label[normalize-space(.)='Your name']/following::input[1]",
      );
      await clickHandle(field);
      // WebKit's driver drops a character outside the basic plane when it
      // sends keys, so the emoji goes in as a paste or an emoji picker would:
      // as inserted text.
      await wd("POST", session(`/element/${field}/value`), {
        text: TYPED_NAME.replace(EMOJI, ""),
      });
      await run(
        "document.execCommand('insertText', false, arguments[0])",
        EMOJI,
      );
      const typed = await run<string>("return arguments[0].value", {
        [ELEMENT]: field,
      });
      if (typed !== TYPED_NAME)
        throw new Error(`the field holds ${JSON.stringify(typed)}`);
      await clickHandle(
        await inCard(1, "//label[normalize-space(.)='Keep me posted']"),
      );
      await screenshot("app-2-filled");
      const mine = await bubbles("me");
      askedBeforeSave = requests().length;
      await clickHandle(await inCard(1, "//button[normalize-space(.)='Save']"));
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
    const said = textOf(
      request.messages.findLast((message) => message.role === "user")
        ?.content ?? null,
    );
    const [, entered] = said.split("exactly as typed: ");
    if (!entered) throw new Error(`the model was told: ${said}`);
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
    return entered;
  });

  await clause("a normal line is answered", async () => {
    await say("good evening");
    return reply("You said: good evening");
  });

  await clause(
    "the thread follows to the newest words",
    async () => {
      // Time for the thread to scroll and the bubble to arrive.
      await sleep(2000);
      // How far the thread's scroller is from its foot.
      const below = await run<number>(
        `let at = [...document.querySelectorAll('[data-side]')].at(-1);
         while (at && getComputedStyle(at).overflowY !== 'auto') at = at.parentElement;
         return Math.round(at.scrollHeight - at.scrollTop - at.clientHeight);`,
      );
      if (below > 4) throw new Error(`${below}px of the thread lie below`);
      return "at the foot";
    },
    "app-4-line",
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
      if (opened()) throw new Error(`opened before the press: ${opened()}`);
      await screenshot("app-5-link");
      await clickHandle(button);
      await waitFor("the opener", async () => opened(), 15);
      await sleep(1000);
      if (opened() !== `${LINK_ADDRESS}\n`)
        throw new Error(`the opener got ${JSON.stringify(opened())}`);
      return `nothing before the press, then ${LINK_ADDRESS}`;
    },
    "app-6-link-pressed",
  );
}

// ---- The walk

async function openApp() {
  await startSession();
  await wd("POST", session("/window/rect"), {
    x: 0,
    y: 0,
    width: 1280,
    height: 800,
  });
  await sleep(2000);
}

async function main() {
  await openApp();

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

  // NEXT (PR 9): type MUSIC_LINE, wait for the player card, check that the
  // audio's `currentTime` moves on, leave Chat and check it still does
  // (pictures). Then a YouTube item behind a fake search.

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
  writeFileSync(join(EVIDENCE, "drive-clauses.txt"), `${clauses.join("\n")}\n`);
  process.exitCode = failed > 0 ? 1 : 0;
}
