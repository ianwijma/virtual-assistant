// A browser is set up as a household device in the built web app on the real
// server, and hears the wake word without any switch. The fake microphone of
// Chromium says it. Only the language model is a stand-in. One test, since a home
// that talks takes long to set up.
import { expect, type Page } from "@playwright/test";
import { askToJoin } from "../../../apps/web-admin/src/pages/member/e2e/webAppSteps";
import { test } from "./browser";
import { approveWaitingDevice, SET_UP_WAIT_MS } from "./home";
import { ANSWER, startTalkingHome, TURN_WAIT_MS } from "./talking";
import {
  answered,
  inWebApp,
  openMicrophones,
  receivedOf,
  sentOf,
  tellCore,
  WAKE_WAIT_MS,
  WAKING,
} from "./waking";

/** Of a timer that runs longer than the test. */
const TIMER = "Slow stew";

/** It listens by itself, or at any touch where the browser asks for one. */
const listens = (page: Page) =>
  expect(async () => {
    const start = page.getByRole("button", { name: "Start listening" });
    // It goes by itself once the page listens.
    if (await start.isVisible()) await start.click({ timeout: 1000 });
    await expect
      .poll(() => openMicrophones(page), { timeout: 3000 })
      .toContain(true);
  }).toPass();

test("a household browser hears the wake word without a switch, and keeps its glance bars", async ({
  browserType,
}) => {
  test.skip(
    browserType.name() !== "chromium",
    "only Chromium plays a file as its microphone",
  );
  test.setTimeout(SET_UP_WAIT_MS + WAKE_WAIT_MS + 3 * TURN_WAIT_MS);
  const home = await startTalkingHome(browserType, WAKING);
  try {
    await inWebApp(
      browserType,
      home,
      {
        browserName: "kitchen",
        microphoneFile: home.questionFile,
        prepare: (page) => askToJoin(page, "Kitchen tablet"),
      },
      async (page) => {
        await test.step("an admin approves it, and it listens", async () => {
          await approveWaitingDevice(page, home.server);
          await expect(
            page.getByRole("button", { name: "Show the areas" }),
          ).toBeVisible();
          await listens(page);
        });

        await test.step("home sends the bar of a timer", async () => {
          await tellCore(page, "device_copy.timer_set", {
            timer_kind: "timer",
            label: TIMER,
            duration_ms: 3_600_000,
            repeat_days: [],
          });
          await expect
            .poll(async () =>
              JSON.stringify((await receivedOf(page, "glance.bars")).at(-1)),
            )
            .toContain(TIMER);
        });

        await test.step("one of the questions is heard and answered", async () => {
          await expect
            .poll(() => answered(page), { timeout: WAKE_WAIT_MS })
            .toContain(ANSWER);
          expect(await sentOf(page, "call.start")).toEqual([]);
          expect(
            await sentOf(page, "device_copy.web_app_listening_choose"),
          ).toEqual([]);
        });

        await test.step("loaded anew, the idle screen has the bar again", async () => {
          await page.reload();
          // At once: the next question opens a conversation over it.
          await expect(
            page.getByRole("button", { name: new RegExp(TIMER) }),
          ).toBeVisible();
          await listens(page);
        });
      },
    );
  } finally {
    await home.stop();
  }
});
