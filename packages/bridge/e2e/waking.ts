// What the tests that call the assistant by its wake word in the built web app
// share: what the fake microphone says, the browser it is in, and a trace of what
// the page and its core tell each other.
import { type BrowserType, expect, type Page } from "@playwright/test";
import { webAppAddress } from "../../../apps/web-admin/src/pages/member/e2e/webAppSteps";
import type { Envelope, Messages } from "../src/types/protocol";
import { inBrowser } from "./browser";
import {
  HOUSEHOLD_HOST,
  microphoneFrom,
  type startTalkingHome,
  TURN_WAIT_MS,
} from "./talking";

/** A name that the small speech model knows as a word. */
export const ASSISTANT = "Jeff";

/**
 * For `startTalkingHome`. The model misses a question now and then, always the
 * same for the same sound. So there are several, and one of them has to be heard.
 */
export const WAKING = {
  assistantName: ASSISTANT,
  questions: [
    `Hey ${ASSISTANT}, what time is it?`,
    `Hey ${ASSISTANT}, what is the time in the kitchen?`,
    `Hey ${ASSISTANT}, tell me the time.`,
  ],
  /** Enough for an answer, so that the next one starts a sentence of its own. */
  silenceAfterS: 8,
};

/** Several rounds of the three, also while the server still loads its models. */
export const WAKE_WAIT_MS = 3 * TURN_WAIT_MS;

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
export const trace = (page: Page) =>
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

/** What the page said to its core of this type. */
export const sentOf = <T extends keyof Messages>(page: Page, type: T) =>
  page.evaluate(
    (type) =>
      window.webAppTrace.sent
        .filter((one) => one.type === type)
        .map(({ body }) => body),
    type as string,
  ) as Promise<Messages[T][]>;

/** What the core said to the page of this type. */
export const receivedOf = <T extends keyof Messages>(page: Page, type: T) =>
  page.evaluate(
    (type) =>
      window.webAppTrace.received
        .filter((one) => one.type === type)
        .map(({ body }) => body),
    type as string,
  ) as Promise<Messages[T][]>;

/** Say this to the core, in the place of the page. */
export const tellCore = <T extends keyof Messages>(
  page: Page,
  type: T,
  body: Messages[T],
) =>
  page.evaluate(
    (message) =>
      window.webAppTrace.worker?.postMessage(JSON.stringify(message)),
    { type: type as string, id: OWN_ID, body: body as unknown },
  );

/** What the assistant said, in all lines together. */
export const answered = async (page: Page) =>
  (await receivedOf(page, "voice.text"))
    .filter(({ from }) => from === "assistant")
    .map(({ append }) => append)
    .join("");

/** Whether each microphone is open, in the order they were opened. */
export const openMicrophones = (page: Page) =>
  page.evaluate(() =>
    window.webAppTrace.microphones.map((one) => one.readyState === "live"),
  );

/**
 * What tells a wake word that was missed from a fault. In the summoning log are
 * the words that nearly sounded like it, with their score. Without any voice
 * message and any row, no sound arrived.
 */
async function describe(page: Page) {
  await tellCore(page, "logs.list_summoning", { filter: {} });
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

/**
 * Work on the web app of this home, in a browser that has this file as its
 * microphone, again and again. The same `browserName` is the same browser each
 * time. A page that fails says what it heard.
 */
export const inWebApp = (
  browserType: BrowserType,
  { server }: Awaited<ReturnType<typeof startTalkingHome>>,
  {
    browserName,
    microphoneFile,
    prepare,
  }: {
    browserName: string;
    microphoneFile: string;
    prepare: (page: Page) => Promise<void>;
  },
  work: (page: Page) => Promise<void>,
) =>
  inBrowser(
    browserType,
    async (context) => {
      const page = await context.newPage();
      await page.setViewportSize({ width: 1280, height: 800 });
      await trace(page);
      // The set-up steps make the same address under another name.
      await page.goto(
        webAppAddress(server).replace("heem.invalid", HOUSEHOLD_HOST),
      );
      await prepare(page);
      try {
        await work(page);
      } catch (error) {
        // A page that is gone must not hide why the test failed.
        const found = await describe(page).catch((reason) => `${reason}`);
        console.log(
          "The web app, when it failed:",
          JSON.stringify(found, undefined, 2),
        );
        throw error;
      }
    },
    browserName,
    undefined,
    [
      ...microphoneFrom(microphoneFile, true),
      `--host-resolver-rules=MAP ${HOUSEHOLD_HOST} 127.0.0.1`,
    ],
  );
