/// <reference types="node" />
// The first desktop app of the joined release run: it signs in, then walks its
// points in the real app. Run by run.sh, which starts the server, the stand-in
// for OpenRouter, tauri-driver and the second app (second.ts), and sets the
// environment.
//
// Point 1, clipboard: text copied here is found in the launcher and sent to the
// second app, which says that it arrived.
// Point 2, email: a mail to the throwaway mail server shows as a notification
// card here.
// Point 6, the composed card: the assistant shows a card with inputs in Chat,
// Save answers it, and the model gets what was entered.
// Point 5 is in voice.ts.
import { Database } from "bun:sqlite";
import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import {
  drawnCards,
  reply,
  say,
} from "../../../../scripts/composed-cards-chat-steps";
import {
  bodyText,
  click,
  clickHandle,
  closeApp,
  env,
  first,
  HTTPS_PORT,
  KEYS,
  openApp,
  pressKeys,
  screenshot,
  sendKeys,
  sleep,
  typeInto,
  waitFor,
  waitText,
  withDevice,
} from "../../../../scripts/composed-cards-drive-tools";
import {
  clipboardText,
  clipboardToken,
  closeLauncher,
  openLauncherClipboard,
  point,
  pointResult,
  signIn,
} from "./app";
import { leaveSettingsIfShown, settingsByVoice } from "./voice";

const TYPED_NAME = "Ada Joined";
const READER = "reader@example.org";
/** The server's first look at a mailbox only notes how far the inbox goes. */
const FIRST_LOOK_MS = 75_000;

// ---- Point 1: the clipboard

/** What the second app wrote into one of its files, once it has. */
const fromSecond = (file: string, seconds: number) =>
  waitFor(
    `the second app (${file})`,
    async () => existsSync(file) && readFileSync(file, "utf8"),
    seconds,
  );

async function clipboard(secondReady: string): Promise<string> {
  if (secondReady !== "ready")
    throw new Error(`the second app is not ready: ${secondReady}`);
  const text = clipboardText();
  // xclip stays behind to serve the selection, so it gets no pipe of ours.
  const copy = spawnSync("xclip", ["-selection", "clipboard"], {
    input: text,
    stdio: ["pipe", "ignore", "ignore"],
  });
  if (copy.status !== 0) throw new Error("xclip could not copy");
  // The app looks at the clipboard every 750 ms.
  await sleep(3000);
  await openLauncherClipboard();
  await typeInto("Search what you copied", clipboardToken());
  await waitFor("the row with the copied text", async () =>
    (await bodyText()).includes(text),
  );
  await pressKeys(KEYS.control, "t");
  const second = env("SECOND_DEVICE_NAME");
  await click(second);
  await waitText(`Sent to ${second}.`);
  await screenshot("point-1-first");
  const arrived = await fromSecond(
    join(env("RUN_FOLDER"), "second-arrived"),
    60,
  );
  if (arrived !== "arrived") throw new Error(`the second app: ${arrived}`);
  return `"${text}" copied, its row found by typing; "Sent to ${second}."; ${second} said "${env("DEVICE_NAME")} sent you an item." and shows the text`;
}

// ---- Point 2: email

const fromMailServer = (name: string) =>
  readFileSync(join(env("MAIL_SERVER_FOLDER"), name), "utf8").trim();

/** The id the server gave this app's device. */
function thisDevice(): string {
  const database = new Database(join(env("SERVER_DATA"), "heem.db"), {
    readonly: true,
  });
  try {
    const row = database
      .query("SELECT device_id FROM devices WHERE device_name = ?")
      .get(env("DEVICE_NAME")) as { device_id: string } | null;
    if (!row) throw new Error("the server does not know this device");
    return row.device_id;
  } finally {
    database.close();
  }
}

/** The person's mailbox, and a rule: without one only a phone is notified. */
async function setUpEmail() {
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
  execFileSync("bun", [
    join(import.meta.dirname, "../../../../scripts/proof-second-device.ts"),
    HTTPS_PORT,
    env("ADMIN_FILE"),
    "route",
    thisDevice(),
  ]);
}

/** One mail to the run's own mail server, over TLS. */
function deliver(sender: string, subject: string) {
  execFileSync(
    "curl",
    [
      "-sS",
      "--cacert",
      join(env("MAIL_SERVER_FOLDER"), "ca.pem"),
      "--mail-from",
      "sender@example.org",
      "--mail-rcpt",
      READER,
      "--upload-file",
      "-",
      `smtps://localhost:${fromMailServer("smtp-port")}`,
    ],
    {
      input: [
        `From: ${sender} <sender@example.org>`,
        `To: ${READER}`,
        `Subject: ${subject}`,
        `Date: ${new Date().toUTCString()}`,
        `Message-ID: <${crypto.randomUUID()}@example.org>`,
        "Content-Type: text/plain; charset=utf-8",
        "",
        "Shall we have lunch on Friday at noon?",
        "",
      ].join("\r\n"),
    },
  );
}

async function email(setUpAt: number): Promise<string> {
  await sleep(Math.max(0, setUpAt + FIRST_LOOK_MS - Date.now()));
  const sender = `Joined Sender ${clipboardToken()}`;
  const delivered = Date.now();
  deliver(sender, "Lunch on Friday");
  await waitFor(
    `a notification card from ${sender}`,
    async () =>
      first(`//*[@data-notification-cards]//*[contains(., '${sender}')]`),
    150,
  );
  const seconds = Math.round((Date.now() - delivered) / 1000);
  // Past the card's way in, for the picture.
  await sleep(1000);
  return `a mail from "${sender}" delivered over TLS; its notification card showed after ${seconds} s`;
}

// ---- Point 6: the composed card

/** What the stand-in was asked so far, one request's text each. */
const requests = () =>
  readFileSync(env("REQUESTS_FILE"), "utf8").split("\n").filter(Boolean);

/** What the person's last message of a request says. */
function saidIn(request: string): string {
  const { messages } = JSON.parse(request) as {
    messages: { role: string; content: string | { text?: string }[] }[];
  };
  const content =
    messages.findLast((message) => message.role === "user")?.content ?? "";
  return typeof content === "string"
    ? content
    : content.map((part) => part.text ?? "").join("");
}

const inCard = (xpath: string) =>
  waitFor(`${xpath} in the card`, () =>
    first(`//*[@role='group' and @aria-label='Card']${xpath}`),
  );

async function composedCard(): Promise<string> {
  await click("Chat");
  await say("show me a card with inputs");
  await reply("Here is the card.");
  const cards = await drawnCards();
  if (cards.length !== 1) throw new Error(`${cards.length} cards are drawn`);
  const [card] = cards;
  if (!card.text.includes("Your name") || !card.text.includes("Save"))
    throw new Error(`the card holds ${card.text}`);
  if (card.switchedOff) throw new Error("the card takes no input");

  const field = await inCard(
    "//label[normalize-space(.)='Your name']/following::input[1]",
  );
  await clickHandle(field);
  await sendKeys(field, TYPED_NAME);
  await screenshot("point-6-filled");
  const before = requests().length;
  await clickHandle(await inCard("//button[normalize-space(.)='Save']"));

  await waitFor("the card to be answered", async () => {
    const [drawn] = await drawnCards();
    return drawn?.status === "Answered";
  });
  const request = await waitFor(
    "the model's request after Save",
    async () => requests()[before],
    60,
  );
  const entered = saidIn(request).split("exactly as typed: ")[1];
  if (!entered?.includes(TYPED_NAME))
    throw new Error(`the model was sent ${saidIn(request)}`);
  await reply("You entered:");
  return `1 card with "Your name" and "Save"; after Save "Answered"; the model got ${entered}`;
}

// ---- The walk

async function walk() {
  await openApp();
  // Both apps read the newest sign-in mail: the second one signs in first.
  const secondReady = await fromSecond(env("SECOND_READY_FILE"), 180).catch(
    String,
  );
  await signIn(env("DEVICE_NAME"));
  await screenshot("signed-in");
  // Set now, so the server has had its first look when the mail is sent.
  let emailFault: unknown;
  await setUpEmail().catch((error) => {
    emailFault = error;
  });
  const setUpAt = Date.now();
  await point(1, () => clipboard(secondReady));
  await closeLauncher();
  await point(6, composedCard);
  await point(5, settingsByVoice);
  // The card shows over the settings too, so point 2 runs either way.
  await leaveSettingsIfShown().catch((error) =>
    console.error(`[drive] ${String(error)}`),
  );
  await point(2, async () => {
    if (emailFault) throw emailFault;
    return email(setUpAt);
  });
}

// Until its point has run, each one stands as failed, so a drive that stops
// early never leaves it out.
for (const built of [1, 2, 5, 6])
  pointResult(built, "FAIL", "the drive did not reach it");

try {
  await walk();
} catch (error) {
  console.error(`[drive] stopped: ${String(error)}`);
  await screenshot("stopped").catch(() => {});
  process.exitCode = 1;
} finally {
  await closeApp();
}
