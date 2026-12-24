/// <reference types="node" />
// Drives the composed cards proof with no person, in the real desktop app. Run
// by scripts/composed-cards-proof.sh, which starts the server, the stand-in for
// OpenRouter, the music server and tauri-driver, and sets the environment.
//
// The walk, in order:
//   1. a person signs in,
//   2. the admin connects the music source, and its track streams,
//   3. the cards in Chat (scripts/composed-cards-chat-steps.ts),
//   4. the media player (scripts/composed-cards-media-steps.ts),
//   5. the other cards (scripts/composed-cards-other-steps.ts),
//   6. the email card (scripts/composed-cards-email-steps.ts),
//   7. the app's window has stayed where it was.
//
// Each clause passes or fails on its own, and a failed one does not stop the
// run. It passes only when the thing it names was seen. The result is written
// to EVIDENCE/drive-clauses.txt, with a picture for the steps that show one.
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { ASSISTANT, cardsInChat } from "./composed-cards-chat-steps";
import {
  bodyText,
  clause,
  click,
  clickableXpath,
  clickHandle,
  closeApp,
  element,
  endOwnServer,
  env,
  findAll,
  first,
  HTTPS_PORT,
  openApp,
  pressKeys,
  run,
  screenshot,
  sleep,
  typeInto,
  waitFor,
  waitText,
  withDevice,
  writeClauses,
} from "./composed-cards-drive-tools";
import { emailCards } from "./composed-cards-email-steps";
import { mediaInTheApp } from "./composed-cards-media-steps";
import { otherCards } from "./composed-cards-other-steps";

const MAIL_DIR = env("MAIL_DIR");
const EMAIL = env("EMAIL");
const DEVICE_NAME = env("DEVICE_NAME");
const TRACK_TITLE = "Heem Proof Tone";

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
  await run("arguments[0].focus()", element(input));
  for (const digit of code) await pressKeys(digit);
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

async function connectMusic(): Promise<string> {
  const read = (name: string) =>
    readFileSync(join(env("MUSIC_FOLDER"), name), "utf8").trim();
  return withDevice(async (ask) => {
    const answer = await ask(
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
    const found = (await ask(
      "media.find",
      { query: TRACK_TITLE, find_kind: "track" },
      "media.found",
    )) as { items: { source_id: string; item_id: string; title: string }[] };
    const track = found.items.find((item) => item.title === TRACK_TITLE);
    if (!track) throw new Error(`${TRACK_TITLE} was not found`);
    const ready = (await ask(
      "media.play",
      { source_id: track.source_id, item_id: track.item_id },
      "media.play_ready",
    )) as { playback: { stream_url: string } };
    const url = new URL(
      ready.playback.stream_url,
      `https://localhost:${HTTPS_PORT}`,
    );
    const stream = await fetch(url, {
      headers: { range: "bytes=0-999" },
      tls: { rejectUnauthorized: false },
    } as RequestInit);
    const bytes = (await stream.arrayBuffer()).byteLength;
    if (stream.status !== 206 || bytes !== 1000)
      throw new Error(`the stream answered ${stream.status}, ${bytes} bytes`);
    const { source_id } = answer.source as { source_id: string };
    return `source ${source_id}, ${TRACK_TITLE} streams`;
  });
}

async function walk() {
  await openApp();
  await clause(
    "a person signs in in the desktop app",
    async () => {
      await signIn();
      return DEVICE_NAME;
    },
    "signed-in",
  );
  await clause("the music source is connected", connectMusic);
  // The furthest the app's own window was ever scrolled.
  await run(
    `window.__windowScrolled = 0;
     window.addEventListener("scroll", () => {
       window.__windowScrolled = Math.max(window.__windowScrolled, document.scrollingElement.scrollTop);
     });`,
  );
  // STEPS=player walks only the player's own checks, for a quick answer.
  const only = process.env.STEPS;
  // STEPS=cards walks only the other cards, STEPS=email only the email card.
  if (only === "cards") {
    await otherCards();
  } else if (only === "email") {
    await emailCards();
  } else if (only) {
    await click("Chat");
    await mediaInTheApp(only);
  } else {
    await cardsInChat(click);
    await mediaInTheApp();
    await otherCards();
    await emailCards();
  }
  await clause(
    "after the whole run the app's window is not scrolled",
    async () => {
      const [top, ever, beyond] = await run<number[]>(
        `const page = document.scrollingElement;
         return [page.scrollTop, window.__windowScrolled, page.scrollHeight - innerHeight];`,
      );
      if (top !== 0) throw new Error(`scrolled ${top}px`);
      return `scroll position 0; the furthest it ever was ${ever}px; ${beyond}px below the window`;
    },
    "end",
  );
}

let passed = false;
try {
  await walk();
  passed = writeClauses();
} catch (error) {
  console.error(`[drive] stopped: ${String(error)}`);
  await screenshot("stopped").catch(() => {});
  writeClauses(error);
} finally {
  await closeApp();
  endOwnServer();
  process.exitCode = passed ? 0 : 1;
}
