// A person records their voice in the built web app on the real server, and then
// calls the assistant by its wake word, without a touch on a call button. The fake
// microphone of Chromium says both. Only the language model is a stand-in. One
// test, since a home that talks takes long to set up.
import { expect, type Page } from "@playwright/test";
import {
  isSetUpAsPersonal,
  setUpAsPersonal,
} from "../../../apps/web-admin/src/pages/member/e2e/webAppSteps";
import { test } from "./browser";
import { SET_UP_WAIT_MS } from "./home";
import { ANSWER, startTalkingHome, TURN_WAIT_MS } from "./talking";
import {
  ASSISTANT,
  answered,
  inWebApp,
  openMicrophones,
  sentOf,
  WAKE_WAIT_MS,
  WAKING,
} from "./waking";

/** A take ends after 0.65 seconds of silence. The next one then has to begin. */
const SILENCE_AFTER_TAKE_S = 2;
/** Five sentences, and the one wake word five times. Any speech is a take. */
const TAKES = 10;
/** About a minute, and longer while the server still loads its models. */
const RECORDING_WAIT_MS = 3 * TURN_WAIT_MS;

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
    const sent = await sentOf(page, "enrolment.submit");
    expect(sent.at(-1)?.recordings).toHaveLength(TAKES);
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
    expect(await sentOf(page, "call.start")).toEqual([]);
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
  const home = await startTalkingHome(browserType, WAKING);
  const browserName = "laptop";
  try {
    await inWebApp(
      browserType,
      home,
      {
        browserName,
        microphoneFile: await home.questionsWithSilence(
          "takes.wav",
          SILENCE_AFTER_TAKE_S,
        ),
        prepare: (page) => setUpAsPersonal(page, home.server, "Laptop"),
      },
      recordVoice,
    );
    await inWebApp(
      browserType,
      home,
      {
        browserName,
        microphoneFile: home.questionFile,
        prepare: isSetUpAsPersonal,
      },
      callByWakeWord,
    );
  } finally {
    await home.stop();
  }
});
