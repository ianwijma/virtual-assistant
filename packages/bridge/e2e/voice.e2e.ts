// A spoken conversation in a real browser with the real server and its local
// speech models. The browser's fake microphone plays a question, which the
// server's own voice said before. Only the language model is a stand-in.
import { writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { expect, type Page } from "@playwright/test";
import { startTestServer } from "../../../apps/web-admin/src/pages/member/e2e/testServer";
import type { Messages } from "../src/types/protocol";
import { inBrowser, openTab, received, test } from "./browser";
import { expectConnected, SET_UP_WAIT_MS, setUpHome, signIn } from "./home";
import { SERVER_PORT } from "./page-address";

const QUESTION = "What time is it in the kitchen?";
const ANSWER = "It is five minutes past noon in the kitchen.";
const VOICE = "en_US-ljspeech-medium";

const SPEECH_RATE = 24_000;
/** The server listens before the question comes, and hears its end after it. */
const SILENCE_BEFORE_S = 2;
const SILENCE_AFTER_S = 60;

const TURN_WAIT_MS = 60_000;

/** Stands in for OpenRouter, and gives the same answer to everything. */
async function startLanguageModel() {
  const model = createServer((request, response) => {
    request.resume();
    response.writeHead(200, { "content-type": "text/event-stream" });
    const say = (choice: object) =>
      response.write(`data: ${JSON.stringify({ choices: [choice] })}\n\n`);
    say({ delta: { content: ANSWER } });
    say({ delta: {}, finish_reason: "stop" });
    response.end("data: [DONE]\n\n");
  });
  await new Promise<void>((resolve) => model.listen(0, "127.0.0.1", resolve));
  const { port } = model.address() as AddressInfo;
  return {
    url: `http://127.0.0.1:${port}/api/v1/`,
    stop: () => model.close(),
  };
}

/** A WAV file: mono 16-bit, with silence around the words. */
function wavOf(samples: number[]) {
  const before = SILENCE_BEFORE_S * SPEECH_RATE;
  const count = before + samples.length + SILENCE_AFTER_S * SPEECH_RATE;
  const file = Buffer.alloc(44 + count * 2);
  file.write("RIFF", 0);
  file.writeUInt32LE(36 + count * 2, 4);
  file.write("WAVEfmt ", 8);
  file.writeUInt32LE(16, 16);
  file.writeUInt16LE(1, 20);
  file.writeUInt16LE(1, 22);
  file.writeUInt32LE(SPEECH_RATE, 24);
  file.writeUInt32LE(SPEECH_RATE * 2, 28);
  file.writeUInt16LE(2, 32);
  file.writeUInt16LE(16, 34);
  file.write("data", 36);
  file.writeUInt32LE(count * 2, 40);
  samples.forEach((sample, index) => {
    file.writeInt16LE(sample, 44 + (before + index) * 2);
  });
  return file;
}

/** What was said from one side, in all lines together. */
async function wordsFrom(tab: Page, from: "heard" | "assistant") {
  const texts = (await received(tab, "voice.text")) as Messages["voice.text"][];
  return texts
    .filter((text) => text.from === from)
    .map((text) => text.append)
    .join("");
}

/** What the page shows and what it was told of the call, to explain a failure. */
async function describe(tab: Page) {
  const messages = await tab.evaluate(() =>
    window.savedCopy.received
      .filter(({ type }) => /^(voice\.|permission\.)/.test(type))
      .slice(-40)
      .map(({ type, body }) => `${type} ${JSON.stringify(body)}`),
  );
  const words = await tab.locator("main").textContent();
  return { words, messages };
}

test("a person talks with the assistant, also after the microphone was refused", async ({
  browserType,
}) => {
  test.skip(
    browserType.name() !== "chromium",
    "only Chromium plays a file as its microphone",
  );
  test.setTimeout(SET_UP_WAIT_MS + 5 * TURN_WAIT_MS);
  const model = await startLanguageModel();
  process.env.HEEM_TEST_OPENROUTER_URL = model.url;
  const server = await startTestServer({
    httpsPort: SERVER_PORT,
    allowNetwork: true,
  });
  const questionFile = test.info().outputPath("question.wav");
  /** How long the answer is when it is spoken. */
  let answerSamples = 0;
  try {
    await inBrowser(browserType, async (context) => {
      const tab = await openTab(context);
      const answers = await setUpHome(tab, server, [
        // The server takes the rest only from a device it knows.
        {
          type: "signin.register",
          body: {
            kind: "personal",
            form: "admin_panel",
            name: "Set-up",
            capabilities: { screen: true },
          },
        },
        {
          type: "setup.speech",
          body: {
            speech_to_text_provider: "local",
            text_to_speech_provider: "local",
            language: "en",
            voice: VOICE,
          },
        },
        ...(server.hasSpeechModels
          ? []
          : [{ type: "models.download", body: {} }]),
        {
          type: "speech.test_voice",
          body: { voice_id: VOICE, language: "en", sentence: QUESTION },
          until: "speech.voice_tested",
        },
        {
          type: "speech.test_voice",
          body: { voice_id: VOICE, language: "en", sentence: ANSWER },
          until: "speech.voice_tested",
        },
      ]);
      const [question = [], answer = []] = answers
        .slice(-2)
        .map(({ body }) =>
          (body as Messages["speech.voice_tested"]).frames.flatMap(
            ({ samples }) => samples,
          ),
        );
      answerSamples = answer.length;
      await writeFile(questionFile, wavOf(question));
    });

    await inBrowser(
      browserType,
      async (context) => {
        const tab = await openTab(context, "/voice.html");
        await expectConnected(tab);
        await signIn(tab, server);
        // The small Chromium of Playwright knows no permission for a microphone: it
        // has none or always gives it. So the page gets here what a browser says
        // when the person refuses.
        await tab.evaluate(() => {
          navigator.mediaDevices.getUserMedia = () =>
            Promise.reject(new DOMException("refused", "NotAllowedError"));
        });
        const start = tab.getByRole("button", { name: "Start a call" });
        const notice = tab.getByText("Heem may not use the microphone.");
        try {
          await test.step("a refused microphone is told, and the call stays", async () => {
            // The server denies a call until its last speech model is loaded. One
            // that it takes gets a state.
            const states = async () =>
              (await received(tab, "voice.state")) as Messages["voice.state"][];
            let statesBefore = 0;
            await expect(async () => {
              if (await start.isVisible()) {
                statesBefore = (await states()).length;
                await start.click();
              }
              await expect
                .poll(
                  async () =>
                    (await states())
                      .slice(statesBefore)
                      .some(({ state }) => state === "listening"),
                  { timeout: 3000 },
                )
                .toBe(true);
            }).toPass({ timeout: TURN_WAIT_MS });
            await expect(notice).toBeVisible();
            await expect(
              tab.getByRole("button", { name: "End" }),
            ).toBeVisible();
          });

          await test.step("once it is allowed, the question is heard and answered", async () => {
            await tab.evaluate(() => {
              // Back to the browser's own.
              Reflect.deleteProperty(navigator.mediaDevices, "getUserMedia");
            });
            await tab.getByRole("button", { name: "Try again" }).click();
            await expect(notice).toBeHidden();
            await expect
              .poll(() => wordsFrom(tab, "heard"), { timeout: TURN_WAIT_MS })
              .toMatch(/time/i);
            await expect
              .poll(() => wordsFrom(tab, "assistant"), {
                timeout: TURN_WAIT_MS,
              })
              .toContain(ANSWER);
          });

          await test.step("the answer is played to its end", async () => {
            const reports = async () =>
              (await received(
                tab,
                "voice.played",
              )) as Messages["voice.played"][];
            // The server ends an answer only once it was heard to its end.
            await expect
              .poll(
                async () => (await reports()).some((r) => r.playback_stopped),
                { timeout: TURN_WAIT_MS },
              )
              .toBe(true);
            const stop = (await reports()).find((r) => r.playback_stopped);
            // The audio thread says itself what it played: the core would also
            // count speech as heard without a speaker.
            const rendered = await tab.evaluate(() => window.renderedSamples);
            expect(stop?.samples_played).toBe(rendered);
            // Speaking it twice gives not quite the same length.
            expect(rendered).toBeGreaterThan(answerSamples * 0.8);
            await expect(
              tab.getByText("The browser plays no sound yet."),
            ).toBeHidden();
          });

          await test.step("the call ends", async () => {
            await tab.getByRole("button", { name: "End" }).click();
            await expect(start).toBeVisible();
          });
        } catch (error) {
          console.log("The call, when it failed:", await describe(tab));
          throw error;
        }
      },
      "talking",
      undefined,
      [
        "--use-fake-device-for-media-stream",
        // Every microphone is allowed, without a question.
        "--use-fake-ui-for-media-stream",
        `--use-file-for-fake-audio-capture=${questionFile}%noloop`,
      ],
    );
  } finally {
    await server.stop();
    model.stop();
    delete process.env.HEEM_TEST_OPENROUTER_URL;
  }
});
