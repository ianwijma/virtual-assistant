// A spoken call in the built web app on the real server, with the fake
// microphone of Chromium. Only the language model is a stand-in.
import { type BrowserContext, expect, type Page } from "@playwright/test";
import {
  setUpAsPersonal,
  webAppAddress,
} from "../../../apps/web-admin/src/pages/member/e2e/webAppSteps";
import { inBrowser, test } from "./browser";
import { SET_UP_WAIT_MS } from "./home";
import {
  ANSWER,
  allowMicrophone,
  HOUSEHOLD_HOST,
  microphoneFrom,
  refuseMicrophone,
  startTalkingHome,
  TURN_WAIT_MS,
} from "./talking";
import { inWebApp, openMicrophones } from "./waking";

const PHONE = { width: 390, height: 844 };
const COMPUTER = { width: 1280, height: 800 };

/** The assistant that `setUpHome` makes. */
const TALK = "Talk to Heem";

async function openWebApp(context: BrowserContext, origin: string) {
  const page = await context.newPage();
  await page.setViewportSize(COMPUTER);
  const { port } = new URL(origin);
  await page.goto(`https://${HOUSEHOLD_HOST}:${port}/app/`);
  return page;
}

const button = (page: Page, name: string) =>
  page.getByRole("button", { name, exact: true });

/** The figure is drawn. Without a graphics card that takes Chromium long. */
const expectFigure = (page: Page) =>
  expect(page.locator('canvas[data-figure-drawn="true"]')).toBeVisible({
    timeout: TURN_WAIT_MS,
  });

/** Kept in the folder of the test, under target/e2e-saved-copy. */
async function keepShot(page: Page, name: string) {
  const path = test.info().outputPath(`${name}.png`);
  await page.screenshot({ path });
  await test.info().attach(name, { path, contentType: "image/png" });
}

test("a person holds a call in the web app, also after the microphone was refused", async ({
  browserType,
}) => {
  test.skip(
    browserType.name() !== "chromium",
    "only Chromium plays a file as its microphone",
  );
  test.setTimeout(SET_UP_WAIT_MS + 10 * TURN_WAIT_MS);
  const home = await startTalkingHome(browserType);
  const { server } = home;
  const browserArguments = [
    ...microphoneFrom(home.questionFile),
    `--host-resolver-rules=MAP ${HOUSEHOLD_HOST} 127.0.0.1`,
  ];
  // The set-up steps make the same address under another name.
  const address = webAppAddress(server).replace("heem.invalid", HOUSEHOLD_HOST);
  try {
    await inBrowser(
      browserType,
      async (context) => {
        const page = await openWebApp(context, server.origin);
        expect(page.url()).toBe(address);
        await setUpAsPersonal(page, server, "Laptop");
        await page.setViewportSize(PHONE);
        await button(page, "Assistant").click();

        await test.step("the call button starts a call", async () => {
          // The server denies a call until its last speech model is loaded.
          await expect(async () => {
            const talk = button(page, TALK);
            if (await talk.isVisible()) await talk.click();
            await expect(page.getByText("Listening")).toBeVisible({
              timeout: 3000,
            });
          }).toPass({ timeout: TURN_WAIT_MS });
        });

        await test.step("the answer is on the page as captions", async () => {
          await button(page, "Captions").click();
          await expect(page.getByText(ANSWER)).toBeVisible({
            timeout: TURN_WAIT_MS,
          });
          await keepShot(page, "call-390x844");
          await page.setViewportSize(COMPUTER);
          await expect(button(page, "End")).toBeVisible();
          await keepShot(page, "call-1280x800");
          await page.setViewportSize(PHONE);
        });

        await test.step("the moving figure is in the call", async () => {
          await expectFigure(page);
          await keepShot(page, "call-figure-390x844");
        });

        await test.step("the question was heard", async () => {
          // The call's own button comes before that of the tab bar.
          await button(page, "Chat").first().click();
          await expect(page.getByText(/\btime is\b/i).first()).toBeVisible({
            timeout: TURN_WAIT_MS,
          });
        });

        await test.step("Mute and End work", async () => {
          await button(page, "Mute").click();
          await button(page, "Muted").click();
          await expect(button(page, "Mute")).toBeVisible();
          await button(page, "End").click();
          await expect(button(page, "End")).toHaveCount(0);
          await expect(button(page, "Mute")).toHaveCount(0);
          await button(page, "Assistant").click();
          await expect(button(page, TALK)).toBeVisible();
        });

        await test.step("the figure moves again after loading the page anew", async () => {
          await page.reload();
          await button(page, TALK).click();
          await expectFigure(page);
          await button(page, "End").click();
        });
      },
      "talking",
      undefined,
      browserArguments,
    );

    // Said again and again: the model misses a question now and then, and a person
    // says it again too. When it fails it tells what was heard (issue 1025).
    await inWebApp(
      browserType,
      home,
      {
        browserName: "refused",
        microphoneFile: await home.questionsWithSilence("again.wav", 8),
        prepare: (page) => setUpAsPersonal(page, server, "Phone"),
      },
      async (page) => {
        await page.setViewportSize(PHONE);
        await button(page, "Assistant").click();
        await refuseMicrophone(page);
        const notice = page.getByText("Heem may not use the microphone.");

        await test.step("a refused microphone is told, and typing is answered", async () => {
          await button(page, TALK).click();
          await expect(notice).toBeVisible();
          await button(page, "Chat").first().click();
          await page
            .getByRole("textbox", { name: "Message Heem" })
            .fill("Hello");
          // Counted, since the chat may hold words of the call before.
          const answers = page.getByText(ANSWER);
          const answersBefore = await answers.count();
          await button(page, "Send").click();
          await expect
            .poll(() => answers.count(), { timeout: TURN_WAIT_MS })
            .toBeGreaterThan(answersBefore);
          await expect(notice).toBeVisible();
        });

        await test.step("once it is allowed, Try again makes talking work", async () => {
          const questions = page.getByText(/\btime is\b/i);
          const questionsBefore = await questions.count();
          const answers = page.getByText(ANSWER);
          const answersBefore = await answers.count();
          await allowMicrophone(page);
          await button(page, "Try again").click();
          // The notice goes away before the browser is asked, and comes back when
          // that fails. So the microphone comes first.
          await expect.poll(() => openMicrophones(page)).toContain(true);
          await expect(notice).toBeHidden();
          await expect
            .poll(() => questions.count(), { timeout: TURN_WAIT_MS })
            .toBeGreaterThan(questionsBefore);
          await expect
            .poll(() => answers.count(), { timeout: TURN_WAIT_MS })
            .toBeGreaterThan(answersBefore);
          await button(page, "End").click();
        });
      },
    );
  } finally {
    await home.stop();
  }
});
