// A spoken conversation in a real browser with the real server and its local
// speech models. The browser's fake microphone plays a question, which the
// server's own voice said before. Only the language model is a stand-in.
import { expect, type Page } from "@playwright/test";
import type { Messages } from "../src/types/protocol";
import { inBrowser, openTab, received, test } from "./browser";
import { expectConnected, SET_UP_WAIT_MS, signIn } from "./home";
import {
  ANSWER,
  allowMicrophone,
  microphoneFrom,
  refuseMicrophone,
  startTalkingHome,
  TURN_WAIT_MS,
} from "./talking";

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
  const home = await startTalkingHome(browserType);
  const { server, answerSamples } = home;
  try {
    await inBrowser(
      browserType,
      async (context) => {
        const tab = await openTab(context, "/voice.html");
        await expectConnected(tab);
        await signIn(tab, server);
        await refuseMicrophone(tab);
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
            await allowMicrophone(tab);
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
      microphoneFrom(home.questionFile),
    );
  } finally {
    await home.stop();
  }
});
