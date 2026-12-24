/// <reference types="node" />
// The steps of the composed cards drive for the cards in the app's Chat, and
// what the media steps share with them.
import { Database } from "bun:sqlite";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import {
  clause,
  clickHandle,
  element,
  env,
  first,
  KEYS,
  run,
  screenshot,
  sendKeys,
  sleep,
  startServer,
  stopServer,
  typeInto,
  waitFor,
  wheel,
} from "./composed-cards-drive-tools";

export const ASSISTANT = "Heem";

/** What a person types; scripts/stub-openrouter.ts chooses its reply by it. */
const CARD_LINE = "show me a card with inputs";
/** A name that a careless text would garble. */
const EMOJI = "🎉";
const TYPED_NAME = `Ada "A" <b>O'Neil</b> café ${EMOJI}`;
/** The address of the link card of scripts/stub-openrouter.ts. */
const LINK_ADDRESS = "https://example.org/heem-proof?from=card";

export const say = (text: string) =>
  typeInto(`Message ${ASSISTANT}`, `${text}${KEYS.enter}`);

/** The bubbles of one side of the thread. */
const bubbles = (side: "me" | "assistant") =>
  run<string[]>(
    `return [...document.querySelectorAll('[data-side=' + arguments[0] + ']')]
       .map((bubble) => bubble.innerText.trim());`,
    side,
  );

/** The assistant's bubble that holds these words, once it is there. */
export const reply = (words: string) =>
  waitFor(
    `the reply "${words}"`,
    async () =>
      (await bubbles("assistant")).find((text) => text.includes(words)),
    60,
  );

type DrawnCard = { text: string; switchedOff: boolean; status: string };

/** The cards Chat draws, in order. */
export const drawnCards = () =>
  run<DrawnCard[]>(
    `return [...document.querySelectorAll('[role=group][aria-label=Card]')].map((card) => ({
       text: card.innerText,
       switchedOff: card.querySelector('[inert]') !== null,
       status: card.querySelector('[role=status]')?.textContent ?? "",
     }));`,
  );

/** Finds the thread's scroller, as `at`. */
export const THREAD = `let at = document.querySelector('[data-side]');
  while (at && getComputedStyle(at).overflowY !== 'auto') at = at.parentElement;`;

/** Where the thread is scrolled to, and how much of it lies below. */
export const threadScroll = () =>
  run<{ top: number; below: number }>(
    `${THREAD}
     return { top: Math.round(at.scrollTop),
       below: Math.round(at.scrollHeight - at.scrollTop - at.clientHeight) };`,
  );

async function endInView(): Promise<string> {
  // Time for the thread to scroll and the bubble to arrive.
  await sleep(2000);
  const { below } = await threadScroll();
  // A pixel may be the rounding of a fractional scroll.
  if (below > 1) throw new Error(`${below}px of the thread lie below`);
  return `${below}px below`;
}

type ModelRequest = {
  messages: { role: string; content: string | { text?: string }[] | null }[];
};

/** What the stand-in was asked so far. */
const requests = (): ModelRequest[] =>
  readFileSync(env("REQUESTS_FILE"), "utf8")
    .split("\n")
    .filter(Boolean)
    .map((line) => JSON.parse(line) as ModelRequest);

const textOf = (content: ModelRequest["messages"][number]["content"]) =>
  typeof content === "string"
    ? content
    : (content ?? []).map((part) => part.text ?? "").join("");

/** What the person's last message of a request says. */
const saidIn = (request: ModelRequest) =>
  textOf(
    request.messages.findLast((message) => message.role === "user")?.content ??
      null,
  );

const enteredIn = (request: ModelRequest): string | undefined =>
  saidIn(request).split("exactly as typed: ")[1];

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

/** A thing inside the card at this place (from 1). */
const inCard = (card: number, xpath: string) =>
  waitFor(`${xpath} in card ${card}`, () =>
    first(`(//*[@role='group' and @aria-label='Card'])[${card}]${xpath}`),
  );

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
  await sendKeys(field, TYPED_NAME.replace(EMOJI, ""));
  await run("document.execCommand('insertText', false, arguments[0])", EMOJI);
  const typed = await run<string>("return arguments[0].value", element(field));
  if (typed !== TYPED_NAME)
    throw new Error(`the field holds ${JSON.stringify(typed)}`);
  await clickHandle(
    await inCard(card, "//label[normalize-space(.)='Keep me posted']"),
  );
}

const pressSave = async (card: number) =>
  clickHandle(await inCard(card, "//button[normalize-space(.)='Save']"));

const opened = () =>
  existsSync(env("OPENED_FILE"))
    ? readFileSync(env("OPENED_FILE"), "utf8")
    : "";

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

/** The card's row in the server's database, and the entries with its answer. */
function storedCard(cardId: string) {
  const database = new Database(join(env("SERVER_DATA"), "heem.db"), {
    readonly: true,
  });
  try {
    const rows = database
      .query(
        "SELECT conversation_id, answer_entry_number FROM composed_cards WHERE card_id = ?1",
      )
      .all(cardId) as {
      conversation_id: string;
      answer_entry_number: number | null;
    }[];
    const answers = database
      .query(
        `SELECT conversation_id, entry_number FROM conversation_entries
         WHERE role = 'user' AND instr(entry_text, ?1) > 0`,
      )
      .all(`On the card ${cardId} `) as {
      conversation_id: string;
      entry_number: number;
    }[];
    return { rows, answers };
  } finally {
    database.close();
  }
}

export async function cardsInChat(click: (text: string) => Promise<void>) {
  // How many requests the stand-in had before Save was pressed.
  let askedBeforeSave = 0;

  await clause(
    "cards are offered right after signing in",
    async () => {
      await click("Chat");
      await say(CARD_LINE);
      return reply("Here is the card.");
    },
    "card-first-run",
  );

  await clause(
    "one card is drawn in Chat, after a mistake",
    async () => {
      const results = requests()
        .flatMap((request) => request.messages)
        .filter((message) => message.role === "tool")
        .map((message) => textOf(message.content));
      const refusal = results.find((result) => result.includes('"error"'));
      if (!refusal) throw new Error("the model was told of no mistake");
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
      return `1 card, open; the model was first told ${refusal.slice(0, 120)}`;
    },
    "card-drawn",
  );

  await clause(
    "Save switches the card off, shows no line, and the reply follows",
    async () => {
      await fillCard(1);
      await screenshot("card-filled");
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
    "card-answered",
  );

  await clause("the thread ends in view after Save", endInView);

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
    "the thread ends in view after new words",
    endInView,
    "card-new-words",
  );

  await clause(
    "a later card: the thread ends in view",
    async () => {
      await say("show me a card with a link");
      await reply("Here is the link.");
      return endInView();
    },
    "card-link",
  );

  await clause(
    "a link button opens its address, and only on the press",
    async () => {
      const button = await inCard(
        2,
        "//button[normalize-space(.)='Open the page']",
      );
      if (opened()) throw new Error(`opened before the press: ${opened()}`);
      await clickHandle(button);
      await waitFor("the opener", async () => opened(), 15);
      await sleep(1000);
      if (opened() !== `${LINK_ADDRESS}\n`)
        throw new Error(`the opener got ${JSON.stringify(opened())}`);
      return `nothing before the press, then ${LINK_ADDRESS}`;
    },
  );

  await clause(
    "a person who scrolled up with the wheel is not pulled down",
    async () => {
      await run(`${THREAD} at.scrollTop = at.scrollHeight;`);
      await sleep(1000);
      const foot = await threadScroll();
      await wheel(800, 400, -300);
      await sleep(1000);
      const up = await threadScroll();
      if (up.top >= foot.top)
        throw new Error(`the wheel did not scroll up: ${up.top}`);
      await say("good night");
      await reply("You said: good night");
      await sleep(2000);
      const after = await threadScroll();
      await screenshot("card-scrolled-up");
      // Back to the foot, as the person would, for the steps after this one.
      await run(`${THREAD} at.scrollTop = at.scrollHeight;`);
      if (Math.abs(after.top - up.top) > 1)
        throw new Error(`the thread moved from ${up.top} to ${after.top}`);
      return `scrolled up from ${foot.top} to ${up.top}; after the reply ${after.top}, ${after.below}px below`;
    },
  );

  await clause(
    "the server restarts between a card and its answer: accepted once, and stored",
    async () => {
      await say("show me another card with inputs");
      await waitFor("the third card", async () => (await drawnCards()).at(2));
      await fillCard(3);
      const seen = await watchBridge();
      await stopServer();
      await waitFor("the app to see it", () => seen("session.connect_failed"));
      const before = requests().length;
      await pressSave(3);
      const refused = await waitFor("the card's line", async () => {
        const card = (await drawnCards())[2];
        return card.text.includes("Not sent. Try again.") ? card : null;
      });
      if (refused.switchedOff) throw new Error("the card is switched off");
      await screenshot("card-not-sent");
      await startServer();
      await waitFor("the app to be back", () => seen("session.welcome"), 90);
      await sleep(1000);
      await pressSave(3);
      await waitFor("the card to be answered", async () => {
        const card = (await drawnCards())[2];
        return card.status === "Answered" && card.switchedOff ? card : null;
      });
      await waitFor(
        "the answer to reach the model",
        async () => requests().slice(before).some(enteredIn),
        60,
      );
      // Time for a second answer to show, if one was sent.
      await sleep(3000);
      const answers = requests()
        .slice(before)
        .filter((request) => enteredIn(request) !== undefined);
      if (answers.length !== 1)
        throw new Error(`the model got ${answers.length} answers`);
      checkEntered(enteredIn(answers[0]) as string);
      const cardId = saidIn(answers[0]).split(" ")[3];
      const { rows, answers: entries } = storedCard(cardId);
      if (rows.length !== 1 || entries.length !== 1)
        throw new Error(
          `${rows.length} rows in composed_cards, ${entries.length} entries with the answer`,
        );
      const [row] = rows;
      const [entry] = entries;
      if (
        row.answer_entry_number !== entry.entry_number ||
        row.conversation_id !== entry.conversation_id
      )
        throw new Error(
          `the row points at entry ${row.answer_entry_number}, the answer is ${entry.entry_number}`,
        );
      return `"Not sent" first; after the restart 1 answer with the values; composed_cards: 1 row, answer_entry_number ${row.answer_entry_number} = the entry with the answer`;
    },
    "card-sent-again",
  );
}
