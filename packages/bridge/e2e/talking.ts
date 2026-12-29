// What the tests that talk share: a real server with its local speech models, a
// stand-in for the language model, and the question that the fake microphone
// of Chromium plays.
import { writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { type BrowserType, type Page, test } from "@playwright/test";
import { startTestServer } from "../../../apps/web-admin/src/pages/member/e2e/testServer";
import type { Messages } from "../src/types/protocol";
import { inBrowser, openTab } from "./browser";
import { setUpHome } from "./home";
import { SERVER_PORT } from "./page-address";

const QUESTION = "What time is it in the kitchen?";
export const ANSWER = "It is five minutes past noon in the kitchen.";
const VOICE = "en_US-ljspeech-medium";

const SPEECH_RATE = 24_000;
/** The server listens before the question comes, and hears its end after it. */
const SILENCE_BEFORE_S = 2;
const SILENCE_AFTER_S = 60;

export const TURN_WAIT_MS = 60_000;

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

/** The arguments of a Chromium whose microphone plays this file. */
export const microphoneFrom = (questionFile: string) => [
  "--use-fake-device-for-media-stream",
  // Every microphone is allowed, without a question.
  "--use-fake-ui-for-media-stream",
  `--use-file-for-fake-audio-capture=${questionFile}%noloop`,
];

// The small Chromium of Playwright knows no permission for a microphone: it has
// none or always gives it. So the page gets here what a browser says when the
// person refuses.
export const refuseMicrophone = (tab: Page) =>
  tab.evaluate(() => {
    navigator.mediaDevices.getUserMedia = () =>
      Promise.reject(new DOMException("refused", "NotAllowedError"));
  });

/** Back to the browser's own. */
export const allowMicrophone = (tab: Page) =>
  tab.evaluate(() => {
    Reflect.deleteProperty(navigator.mediaDevices, "getUserMedia");
  });

/**
 * A home that can talk: set up, with its speech models and the question in a
 * file. `stop` it at the end of the test.
 */
export async function startTalkingHome(browserType: BrowserType) {
  const model = await startLanguageModel();
  process.env.HEEM_TEST_OPENROUTER_URL = model.url;
  const stopModel = () => {
    model.stop();
    delete process.env.HEEM_TEST_OPENROUTER_URL;
  };
  let server: Awaited<ReturnType<typeof startTestServer>>;
  try {
    server = await startTestServer({
      httpsPort: SERVER_PORT,
      allowNetwork: true,
    });
  } catch (error) {
    stopModel();
    throw error;
  }
  const stop = async () => {
    await server.stop();
    stopModel();
  };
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
        // The assistant shows a figure, so a device is sent its package.
        { type: "assistants.list", body: {} },
        {
          type: "assistants.change",
          body: { figure: { figure_id: "axolotl", choices: {} } },
          until: "assistants.changed",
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
  } catch (error) {
    await stop();
    throw error;
  }
  return { server, questionFile, answerSamples, stop };
}
