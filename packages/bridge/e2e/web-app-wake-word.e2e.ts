// A person records their voice in the built web app on the real server, and then
// calls the assistant by its wake word, without a touch on a call button. The fake
// microphone of Chromium says both. Only the language model is a stand-in. One
// test, since a home that talks takes long to set up.
import { type BrowserContext, expect, type Page } from "@playwright/test";
import {
  isSetUpAsPersonal,
  setUpAsPersonal,
  webAppAddress,
} from "../../../apps/web-admin/src/pages/member/e2e/webAppSteps";
import type { Envelope, Messages } from "../src/types/protocol";
import { inBrowser, test } from "./browser";
import { SET_UP_WAIT_MS } from "./home";
import {
  ANSWER,
  HOUSEHOLD_HOST,
  microphoneFrom,
  startTalkingHome,
  TURN_WAIT_MS,
} from "./talking";

/** A name that the small speech model knows as a word. */
const ASSISTANT = "Jeff";

/**
 * The model misses one now and then, always the same for the same sound. So there
 * are several, and one of them has to be heard.
 */
const QUESTIONS = [
  `Hey ${ASSISTANT}, what time is it?`,
  `Hey ${ASSISTANT}, what is the time in the kitchen?`,
  `Hey ${ASSISTANT}, tell me the time.`,
];

/** Enough for an answer, so that the next one starts a sentence of its own. */
const SILENCE_AFTER_S = 8;

/** Several rounds of the three, also while the server still loads its models. */
const WAKE_WAIT_MS = 3 * TURN_WAIT_MS;

/** A take ends after 0.65 seconds of silence. The next one then has to begin. */
const SILENCE_AFTER_TAKE_S = 2;
/** Five sentences, and the one wake word five times. Any speech is a take. */
const TAKES = 10;
/** About a minute, and longer while the server still loads its models. */
const RECORDING_WAIT_MS = 3 * TURN_WAIT_MS;

/** An id that the page itself does not come to. */
const OWN_ID = 900_000;

interface WebAppTrace {
  sent: Envelope[];
  received: Envelope[];
  microphones: MediaStreamTrack[];
  worker?: Worker;
}

declare global {
  interface Window {
    webAppTrace: WebAppTrace;
  }
}

/** Before the page loads: keeps what goes to its core and back, and its microphones. */
const trace = (page: Page) =>
  page.addInitScript(() => {
    const kept: WebAppTrace = { sent: [], received: [], microphones: [] };
    window.webAppTrace = kept;
    window.Worker = class extends Worker {
      constructor(...asked: ConstructorParameters<typeof Worker>) {
        super(...asked);
        kept.worker = this;
        this.addEventListener("message", ({ data }) => {
          if (typeof data === "string") kept.received.push(JSON.parse(data));
        });
      }
      override postMessage(message: unknown, options?: unknown) {
        if (typeof message === "string") kept.sent.push(JSON.parse(message));
        super.postMessage(message, options as Transferable[]);
      }
    };
    // Not there on a page without a trusted certificate.
    const devices = navigator.mediaDevices;
    const open = devices?.getUserMedia.bind(devices);
    if (!open) return;
    devices.getUserMedia = async (asked) => {
      const stream = await open(asked);
      kept.microphones.push(...stream.getTracks());
      return stream;
    };
  });

/** What the assistant said, in all lines together. */
const answered = (page: Page) =>
  page.evaluate(() =>
    window.webAppTrace.received
      .filter(({ type }) => type === "voice.text")
      .map(({ body }) => body as Messages["voice.text"])
      .filter(({ from }) => from === "assistant")
      .map(({ append }) => append)
      .join(""),
  );

/** Whether each microphone is open, in the order they were opened. */
const openMicrophones = (page: Page) =>
  page.evaluate(() =>
    window.webAppTrace.microphones.map((one) => one.readyState === "live"),
  );

/**
 * What tells a wake word that was missed from a fault. In the summoning log are
 * the words that nearly sounded like it, with their score. Without any voice
 * message and any row, no sound arrived.
 */
async function describe(page: Page) {
  await page.evaluate((id) => {
    const body = { filter: {} };
    window.webAppTrace.worker?.postMessage(
      JSON.stringify({ type: "logs.list_summoning", id, body }),
    );
  }, OWN_ID);
  const summoning = () =>
    page.evaluate(
      (id) =>
        window.webAppTrace.received
          .filter(({ re }) => re === id)
          .map(({ type, body }) => `${type} ${JSON.stringify(body)}`),
      OWN_ID,
    );
  // A server that does not answer must not hide why the test failed.
  await expect
    .poll(summoning, { timeout: 5000 })
    .not.toEqual([])
    .catch(() => {});
  const messages = await page.evaluate(() => {
    const isOfVoice = ({ type }: Envelope) =>
      /^(voice\.(state|text|closed)|enrolment\.(done|refused)|call\.|permission\.|session\.(capabilities|welcome|connect_failed))/.test(
        type,
      );
    const lines = (all: Envelope[]) =>
      all
        .filter(isOfVoice)
        .slice(-40)
        .map(({ type, body }) => `${type} ${JSON.stringify(body)}`);
    const { sent, received } = window.webAppTrace;
    return { sent: lines(sent), received: lines(received) };
  });
  return {
    shown: await page.locator("body").ariaSnapshot(),
    summoning: await summoning(),
    openMicrophones: await openMicrophones(page),
    ...messages,
  };
}

const button = (page: Page, name: string) =>
  page.getByRole("button", { name, exact: true });

/** A page of the Voice group in the settings, from any area of the app. */
async function openVoicePage(page: Page, name: "Listening" | "Your voice") {
  await button(page, "Settings").click();
  await button(page, "Voice").click();
  await button(page, name).click();
}

/** The switch on the page Listening. */
async function openListening(page: Page) {
  await openVoicePage(page, "Listening");
  await expect(page).toHaveURL(/\/settings\/voice\/listening$/);
  return page.getByRole("switch", { name: "While Heem is open and in view" });
}

/** From the set-up of a person until the server says that it has their voice. */
async function recordVoice(page: Page) {
  await test.step("the takes follow each other, and the server has the voice", async () => {
    await openVoicePage(page, "Your voice");
    await button(page, "Start").click();
    await expect.poll(() => openMicrophones(page)).toEqual([true]);
    const known = page.getByRole("heading", {
      name: `${ASSISTANT} knows your voice now`,
    });
    const notSaved = page.getByRole("heading", {
      name: "Your voice was not saved",
    });
    // The server refuses it until its last speech model is loaded. The page then
    // sends the same recordings again.
    await expect(async () => {
      if (await notSaved.isVisible()) await button(page, "Try again").click();
      await expect(known).toBeVisible({ timeout: 5000 });
    }).toPass({ timeout: RECORDING_WAIT_MS });
    const sent = await page.evaluate(() =>
      window.webAppTrace.sent
        .filter(({ type }) => type === "enrolment.submit")
        .map(
          ({ body }) =>
            (body as Messages["enrolment.submit"]).recordings.length,
        ),
    );
    expect(sent.at(-1)).toBe(TAKES);
    await expect.poll(() => openMicrophones(page)).not.toContain(true);
    await button(page, "Done").click();
  });

  await test.step("a page that is loaded anew hears from the server that it is recorded", async () => {
    await page.reload();
    await button(page, "Your voice").click();
    await expect(page.getByText(/^Since \d+ \w+$/)).toBeVisible();
  });
}

async function callByWakeWord(page: Page) {
  await test.step("the switch opens the microphone", async () => {
    const hearsWakeWord = await openListening(page);
    await expect(hearsWakeWord).toHaveAttribute("aria-checked", "false");
    expect(await openMicrophones(page)).toEqual([]);
    await hearsWakeWord.click();
    await expect(hearsWakeWord).toHaveAttribute("aria-checked", "true");
    await expect.poll(() => openMicrophones(page)).toEqual([true]);
  });

  await test.step("one of the questions is heard and answered", async () => {
    await expect
      .poll(() => answered(page), { timeout: WAKE_WAIT_MS })
      .toContain(ANSWER);
    const calls = await page.evaluate(() =>
      window.webAppTrace.sent.filter(({ type }) => type === "call.start"),
    );
    expect(calls).toEqual([]);
  });

  await test.step("the answer is in Chat", async () => {
    await button(page, "Back").click();
    await button(page, "Chat").click();
    await expect(page.getByText(ANSWER).first()).toBeVisible();
  });

  await test.step("switched off, it lets go of the microphone", async () => {
    const hearsWakeWord = await openListening(page);
    await hearsWakeWord.click();
    await expect(hearsWakeWord).toHaveAttribute("aria-checked", "false");
    await expect.poll(() => openMicrophones(page)).not.toContain(true);
  });
}

test("a person records their voice in the web app, and calls the assistant by its wake word", async ({
  browserType,
}) => {
  test.skip(
    browserType.name() !== "chromium",
    "only Chromium plays a file as its microphone",
  );
  test.setTimeout(
    SET_UP_WAIT_MS + RECORDING_WAIT_MS + WAKE_WAIT_MS + 3 * TURN_WAIT_MS,
  );
  const home = await startTalkingHome(browserType, {
    assistantName: ASSISTANT,
    questions: QUESTIONS,
    silenceAfterS: SILENCE_AFTER_S,
  });
  const { server } = home;
  const openWebApp = async (context: BrowserContext) => {
    const page = await context.newPage();
    await page.setViewportSize({ width: 1280, height: 800 });
    await trace(page);
    // The set-up steps make the same address under another name.
    await page.goto(
      webAppAddress(server).replace("heem.invalid", HOUSEHOLD_HOST),
    );
    return page;
  };
  /** The same browser each time, with this file as its microphone. */
  const inLaptop = (
    microphoneFile: string,
    work: (page: Page) => Promise<void>,
    prepare: (page: Page) => Promise<void>,
  ) =>
    inBrowser(
      browserType,
      async (context) => {
        const page = await openWebApp(context);
        await prepare(page);
        try {
          await work(page);
        } catch (error) {
          console.log(
            "The web app, when it failed:",
            JSON.stringify(await describe(page), undefined, 2),
          );
          throw error;
        }
      },
      "laptop",
      undefined,
      [
        ...microphoneFrom(microphoneFile, true),
        `--host-resolver-rules=MAP ${HOUSEHOLD_HOST} 127.0.0.1`,
      ],
    );
  try {
    await inLaptop(
      await home.questionsWithSilence("takes.wav", SILENCE_AFTER_TAKE_S),
      recordVoice,
      (page) => setUpAsPersonal(page, server, "Laptop"),
    );
    await inLaptop(home.questionFile, callByWakeWord, isSetUpAsPersonal);
  } finally {
    await home.stop();
  }
});
