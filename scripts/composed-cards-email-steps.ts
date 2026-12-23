/// <reference types="node" />
// The steps of the composed cards drive for the email card: two emails in a
// throwaway mail server (scripts/throwaway-mail-server.sh), which the server
// reaches over TLS with this run's own certificate authority. Replies go to
// that same server; nothing leaves this machine.
import { Database } from "bun:sqlite";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { drawnCards, reply, say } from "./composed-cards-chat-steps";
import {
  clause,
  click,
  clickAt,
  clickHandle,
  element,
  env,
  first,
  KEYS,
  pressKeys,
  run,
  screenshot,
  sendKeys,
  sleep,
  waitFor,
  withDevice,
} from "./composed-cards-drive-tools";

const READER = "reader@example.org";
const LONG_ADDRESS =
  "service@northwind-bank.example.customer-support-security-team.nw-login.example";
const BANK = { from: "Northwind Bank", subject: "Your login code" };
const PLAIN = { from: "Bob", subject: "Lunch on Friday" };
const CODE = "492781";
const REPLY_WORDS = "Thanks, I will not click that";

const fromMailServer = (name: string) =>
  readFileSync(join(env("MAIL_SERVER_FOLDER"), name), "utf8").trim();

/** curl against the run's mail server, checking its certificate. */
const mailCurl = (args: string[], input: string) =>
  execFileSync(
    "curl",
    ["-sS", "--cacert", join(env("MAIL_SERVER_FOLDER"), "ca.pem"), ...args],
    { input, encoding: "utf8" },
  );

function deliver(from: string, address: string, subject: string, text: string) {
  mailCurl(
    [
      "--mail-from",
      address,
      "--mail-rcpt",
      READER,
      "--upload-file",
      "-",
      `smtps://localhost:${fromMailServer("smtp-port")}`,
    ],
    [
      `From: ${from} <${address}>`,
      `To: ${READER}`,
      `Subject: ${subject}`,
      `Date: ${new Date().toUTCString()}`,
      `Message-ID: <${crypto.randomUUID()}@example.org>`,
      "Content-Type: text/plain; charset=utf-8",
      "",
      text,
      "",
    ].join("\r\n"),
  );
}

/** How many emails the sender of the bank email has received. */
function repliesReceived(): number {
  const status = mailCurl(
    [
      "-K",
      "-",
      `imaps://localhost:${fromMailServer("imap-port")}/`,
      "-X",
      "STATUS INBOX (MESSAGES)",
    ],
    `user = "service:${fromMailServer("password")}"\n`,
  );
  const count = status.match(/MESSAGES (\d+)/)?.[1];
  if (count === undefined) throw new Error(`no count in: ${status}`);
  return Number(count);
}

/** The last words of the person in each request the model got. */
const toldToModel = (): string[] =>
  readFileSync(env("REQUESTS_FILE"), "utf8")
    .split("\n")
    .filter(Boolean)
    .map((line) => {
      const { messages } = JSON.parse(line) as {
        messages: { role: string; content: string | { text?: string }[] }[];
      };
      const last = messages.findLast((message) => message.role === "user");
      const content = last?.content ?? "";
      return typeof content === "string"
        ? content
        : content.map((part) => part.text ?? "").join("");
    });

/** A row the server keeps for each email, with its sender's address. */
const keptEmails = () => {
  const database = new Database(join(env("SERVER_DATA"), "heem.db"), {
    readonly: true,
  });
  try {
    return database
      .query("SELECT title FROM notifications WHERE source_name = 'email'")
      .all() as { title: string }[];
  } finally {
    database.close();
  }
};

const inLastCard = (xpath: string) =>
  waitFor(`${xpath} in the last card`, () =>
    first(`(//*[@role='group' and @aria-label='Card'])[last()]${xpath}`),
  );
const inSheet = (xpath: string) =>
  waitFor(`${xpath} in the sheet`, () => first(`//*[@role='dialog']${xpath}`));
const sheetGone = () =>
  waitFor(
    "the sheet to close",
    async () => !(await first("//*[@role='dialog']")),
  );

async function askForCard(line: string, from: string) {
  await click("Chat");
  const before = (await drawnCards()).length;
  await say(line);
  await reply("Here is the email.");
  return waitFor(`a card from ${from}`, async () => {
    const cards = await drawnCards();
    const card = cards.at(-1);
    return cards.length > before && card?.text.includes(from) ? card : null;
  });
}

/** Opens the sheet of the card whose row has these words. */
async function openEmail(subject: string) {
  // A pointer's touch on the words, wherever the row takes it.
  const [x, y] = await waitFor(`the card "${subject}"`, () =>
    run<number[] | null>(
      `const holds = (node) => node.textContent.includes(arguments[0]);
       const found = [...document.querySelectorAll('[role=group][aria-label=Card] *')]
         .filter((node) => holds(node) && ![...node.children].some(holds)).at(-1);
       if (!found) return null;
       found.scrollIntoView({ block: 'center' });
       const box = found.getBoundingClientRect();
       return [box.left + box.width / 2, box.top + box.height / 2];`,
      subject,
    ),
  );
  await clickAt(x, y);
  await inSheet("");
  await sleep(1000);
}

const chatBar = () =>
  waitFor("the chat bar", () =>
    first(
      `//input[@aria-label='Message Heem']|//textarea[@aria-label='Message Heem']|//input[@placeholder='Message Heem']|//textarea[@placeholder='Message Heem']`,
    ),
  );

async function setUp(): Promise<string> {
  const admin = JSON.parse(readFileSync(env("ADMIN_FILE"), "utf8")) as {
    person: string;
  };
  await withDevice((ask) =>
    ask(
      "email.mailbox.set",
      {
        mailbox_id: null,
        owner: { type: "person", person_id: admin.person },
        email_address: READER,
        imap_host: "localhost",
        imap_port: Number(fromMailServer("imap-port")),
        imap_security: "tls",
        smtp_host: "localhost",
        smtp_port: Number(fromMailServer("smtp-port")),
        smtp_security: "tls",
        login_name: "reader",
        notification_level: "title",
        kept_for_days: null,
        app_password: fromMailServer("password"),
      },
      "email.mailboxes",
    ),
  );
  // The first look only notes how far the inbox goes; it comes within a minute.
  await sleep(75_000);
  deliver(
    BANK.from,
    LONG_ADDRESS,
    BANK.subject,
    "Your login code is 492 781. It is valid for 10 minutes.",
  );
  deliver(
    PLAIN.from,
    "bob@example.org",
    PLAIN.subject,
    "Shall we have lunch on Friday at noon?",
  );
  await waitFor(
    "the server to keep both emails",
    async () => keptEmails().length >= 2,
    150,
  );
  return "the server read both over TLS and made 2 notifications";
}

export async function emailCards() {
  let emptied: number | undefined;

  // A step before may have left a sheet open over the app.
  const close = await first("//*[@role='dialog']//button[@aria-label='Close']");
  if (close) await clickHandle(close);

  await clause("a mailbox over TLS gets the two emails", setUp);

  await clause(
    "each email's card by its id in Chat",
    async () => {
      const plain = await askForCard("show my plain email", PLAIN.from);
      if (plain?.text.includes("Copy code"))
        throw new Error("the plain email has Copy code");
      const bank = await askForCard("show my bank email", BANK.from);
      if (!bank?.text.includes("Copy code") || !bank.text.includes("Reply"))
        throw new Error(`the card: ${bank?.text}`);
      return `"${PLAIN.subject}" without Copy code; "${BANK.subject}" with Copy code and Reply`;
    },
    "email-app-cards",
  );

  await clause(
    "the sheet shows the end of the long address",
    async () => {
      await openEmail(BANK.subject);
      const line = await run<{
        text: string;
        shown: number;
        whole: number;
        left: number;
      }>(
        `const line = document.querySelector('[role=dialog] [aria-label="Sender\\'s address"]');
         return { text: line.textContent, shown: line.clientWidth, whole: line.scrollWidth,
           left: Math.round(line.scrollLeft) };`,
      );
      if (line.text !== LONG_ADDRESS) throw new Error(`it says ${line.text}`);
      if (line.left + line.shown < line.whole - 1)
        throw new Error(
          `${line.whole - line.left - line.shown}px of the end are cut`,
        );
      return `the whole address is in the line; ${line.shown}px of ${line.whole}px shown, scrolled to its end`;
    },
    "email-app-sheet",
  );

  await clause("Copy code puts the code on the clipboard", async () => {
    await clickHandle(await inSheet("//button[@aria-label='Copy code']"));
    await inSheet("//button[@aria-label='Copied']");
    await screenshot("email-app-copied");
    await clickHandle(await inSheet("//button[@aria-label='Close']"));
    await sheetGone();
    // Pasted into the chat bar, which no code has been typed into.
    const bar = await chatBar();
    await clickHandle(bar);
    await pressKeys(KEYS.control, "v");
    await sleep(1000);
    const pasted = await run<string>("return arguments[0].value", element(bar));
    await pressKeys(KEYS.control, "a");
    await sendKeys(bar, "\uE003");
    if (pasted.replace(/\s/g, "") !== CODE)
      throw new Error(`pasted: ${JSON.stringify(pasted)}`);
    return `pasted into the chat bar: ${pasted}`;
  });

  await clause(
    "Summarise goes out once",
    async () => {
      const asked = () =>
        toldToModel().filter((words) => words.includes("asks for a summary"))
          .length;
      const before = asked();
      await openEmail(BANK.subject);
      await clickHandle(
        await inSheet("//button[contains(normalize-space(.),'Summarise')]"),
      );
      await reply("In short:");
      await sleep(5000);
      if (asked() - before !== 1)
        throw new Error(`${asked() - before} requests asked for a summary`);
      return "1 request to the model, and its reply in Chat";
    },
    "email-app-summary",
  );

  await clause(
    "Reply: the row above the bar, the words go with the email, approval first",
    async () => {
      await click("Chat");
      const press = await inLastCard("//button[normalize-space(.)='Reply']");
      await run(
        "arguments[0].scrollIntoView({ block: 'center' })",
        element(press),
      );
      await clickHandle(press);
      await waitFor("the row above the bar", () =>
        first("//button[@aria-label='Drop this email']"),
      );
      // The nearest thing around the cross that has words is the row.
      const row = await run<string>(
        `let at = document.querySelector('[aria-label="Drop this email"]');
         while (at && !at.innerText.trim()) at = at.parentElement;
         return at ? at.innerText : "";`,
      );
      if (!row.includes(BANK.from) || !row.includes(BANK.subject))
        throw new Error(`the row says: ${row}`);
      await sleep(3000);
      await screenshot("email-app-reply-row");
      // Whether the thread's cards still show their emails with the row there.
      emptied = (await drawnCards()).filter((card) => !card.text.trim()).length;
      await say(REPLY_WORDS);
      await waitFor("the approval", () =>
        first(
          "//*[@role='group' and @aria-label='Card']//button[normalize-space(.)='Approve']",
        ),
      );
      await sleep(3000);
      const words = new RegExp(`^About the email \\S+: ${REPLY_WORDS}$`);
      if (!toldToModel().some((told) => words.test(told)))
        throw new Error("the model was not told the words with the email");
      const prompt = (await drawnCards()).at(-1)?.text.replace(/\s+/g, " ");
      if (!prompt?.includes(REPLY_WORDS) || !prompt.includes(LONG_ADDRESS))
        throw new Error(`the prompt: ${prompt}`);
      await screenshot("email-app-approval");
      if (repliesReceived() !== 0) throw new Error("sent before the approval");
      await clickHandle(
        await inLastCard("//button[normalize-space(.)='Approve']"),
      );
      await waitFor(
        "the reply to arrive",
        async () => repliesReceived() > 0,
        60,
      );
      await sleep(5000);
      if (repliesReceived() !== 1)
        throw new Error(`${repliesReceived()} replies arrived`);
      return `row "${row.replace(/\s+/g, " ")}"; the prompt had the words and the whole address; 0 sent before Approve, 1 after`;
    },
    "email-app-sent",
  );

  await clause(
    "the email cards stay drawn with the row above the bar",
    async () => {
      if (emptied === undefined) throw new Error("the row never came");
      if (emptied) throw new Error(`${emptied} email card(s) were empty`);
      return "every card still showed its email";
    },
  );
}
