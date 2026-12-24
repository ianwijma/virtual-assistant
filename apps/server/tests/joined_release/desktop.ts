/// <reference types="node" />
// The first desktop app of the joined release run: it signs in, then walks its
// points in the real app. Run by run.sh, which starts the server, the stand-in
// for OpenRouter and tauri-driver, and sets the environment.
//
// Point 6, the composed card: the assistant shows a card with inputs in Chat,
// Save answers it, and the model gets what was entered.
import { readFileSync } from "node:fs";
import {
  drawnCards,
  reply,
  say,
} from "../../../../scripts/composed-cards-chat-steps";
import {
  click,
  clickHandle,
  closeApp,
  env,
  first,
  openApp,
  screenshot,
  sendKeys,
  waitFor,
} from "../../../../scripts/composed-cards-drive-tools";
import { point, pointResult, signIn } from "./app";
import { leaveSettingsIfShown, settingsByVoice } from "./voice";

const TYPED_NAME = "Ada Joined";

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

async function walk() {
  await openApp();
  await signIn(env("DEVICE_NAME"));
  await screenshot("signed-in");
  // Part C: set the mailbox and the routing rule here (point 2), then run
  // point 1 before point 6, and deliver the mail after point 5.
  await point(6, composedCard);
  await point(5, settingsByVoice);
  await leaveSettingsIfShown();
}

// Until its point has run, a built one stands as failed, so a drive that stops
// early never leaves it out.
for (const built of [5, 6])
  pointResult(built, "FAIL", "the drive did not reach it");
for (const unbuilt of [1, 2]) pointResult(unbuilt, "NOT RUN", "not built yet");

try {
  await walk();
} catch (error) {
  console.error(`[drive] stopped: ${String(error)}`);
  await screenshot("stopped").catch(() => {});
  process.exitCode = 1;
} finally {
  await closeApp();
}
