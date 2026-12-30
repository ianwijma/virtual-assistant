// Timers ring in the built web app on the real server: on a household page that
// may play, and on one whose browser wants a touch first. One test, since each
// browser has to join the household.
import { type BrowserType, expect, type Page } from "@playwright/test";
import {
  startTestServer,
  type TestServer,
} from "../../../apps/web-admin/src/pages/member/e2e/testServer";
import {
  askToJoin,
  webAppAddress,
} from "../../../apps/web-admin/src/pages/member/e2e/webAppSteps";
import { inBrowser, openTab, test } from "./browser";
import { approveWaitingDevice, setUpHome } from "./home";
import { SERVER_PORT } from "./page-address";
import { HOUSEHOLD_HOST } from "./talking";
import { receivedOf, sentOf, tellCore, trace } from "./waking";

const TEST_WAIT_MS = 240_000;
/** How long the server waits for the report of a page before another rings. */
const REPORT_WAIT_MS = 10_000;
/** A page says after this that a ring was missed. It looks once a second. */
const MISSED_AFTER_MS = 15_000;
const SOME_TIME_MS = 2_000;
const TIMER_MS = 5_000;

/**
 * Each page that is loaded from now on is silent until somebody clicks on it, by the
 * rule of a browser that wants a touch before it plays. The browser's own rule is of
 * no use here: Playwright runs each of its scripts as if a person had touched the page.
 */
const playOnlyAfterClick = (page: Page) =>
  page.addInitScript(() => {
    let isTouched = false;
    window.addEventListener(
      "pointerdown",
      ({ isTrusted }) => {
        isTouched ||= isTrusted;
      },
      true,
    );
    window.AudioContext = class extends AudioContext {
      constructor(options?: AudioContextOptions) {
        super(options);
        if (!isTouched) void super.suspend();
      }
      override resume() {
        // A browser answers only once it plays.
        return isTouched ? super.resume() : new Promise<void>(() => {});
      }
    };
  });

const openApp = async (page: Page, server: TestServer) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await trace(page);
  await page.goto(
    webAppAddress(server).replace("heem.invalid", HOUSEHOLD_HOST),
  );
};

/** Home knows this page, and its idle screen shows. */
const isReady = async (page: Page) => {
  await expect(
    page.getByRole("button", { name: "Show the areas" }),
  ).toBeVisible();
  // No other welcome comes on the connection it was approved on.
  await expect
    .poll(async () => [
      ...(await receivedOf(page, "session.welcome")),
      ...(await receivedOf(page, "signin.granted")),
    ])
    .toContainEqual(expect.objectContaining({ device: expect.any(String) }));
};

/** Loaded anew, so nobody has touched it yet. */
async function loadAnew(page: Page) {
  await page.reload();
  await isReady(page);
}

/** Work in a browser of its own that joined as this household device. */
const inHousehold = (
  browserType: BrowserType,
  server: TestServer,
  { name, mayPlay }: { name: string; mayPlay: boolean },
  work: (page: Page) => Promise<void>,
) =>
  inBrowser(
    browserType,
    async (context) => {
      const page = await context.newPage();
      if (!mayPlay) await playOnlyAfterClick(page);
      await openApp(page, server);
      await askToJoin(page, name);
      // At night the idle screen is dark, without a light sensor by the hours.
      await approveWaitingDevice(page, server, [
        { setting_key: "light_and_dark", value: "light" },
      ]);
      await isReady(page);
      await loadAnew(page);
      await work(page);
    },
    name,
    undefined,
    [
      `--host-resolver-rules=MAP ${HOUSEHOLD_HOST} 127.0.0.1`,
      "--autoplay-policy=no-user-gesture-required",
    ],
  );

const setTimer = (page: Page, label: string) =>
  tellCore(page, "device_copy.timer_set", {
    timer_kind: "timer",
    label,
    duration_ms: TIMER_MS,
    repeat_days: [],
  });

/** What the core said of this timer each time, since the page was loaded. */
const ringsOf = async (page: Page, label: string) =>
  (await receivedOf(page, "device_copy.timer_rings"))
    .flatMap(({ rings }) => rings)
    .filter((ring) => ring.label === label);

/** When it was due, once the core says that it is. */
async function dueAt(page: Page, label: string) {
  await expect.poll(() => ringsOf(page, label)).not.toEqual([]);
  return (await ringsOf(page, label))[0]?.due_at ?? 0;
}

/** Each time that the page said that something is heard. */
const heard = async (page: Page) =>
  (await sentOf(page, "device_copy.timers_sounding"))
    .map(({ sounding_rings }) => sounding_rings)
    .filter((rings) => rings.length > 0);

const card = (page: Page, label: string) =>
  page.getByRole("alert").filter({ hasText: label });

async function stopRing(page: Page, label: string) {
  await card(page, label).getByRole("button", { name: "Stop" }).click();
  await expect(card(page, label)).toHaveCount(0);
}

/** Home took everything that this page had to tell, and refused nothing. */
const homeTookAll = (page: Page) =>
  expect
    .poll(async () => {
      await tellCore(page, "device_copy.sync_state_read", {});
      const state = (await receivedOf(page, "device_copy.sync_state")).at(-1);
      return state && [state.waiting_changes, state.refused_changes];
    })
    .toEqual([[], []]);

test("a timer rings where the browser plays, and one that nobody heard rings after a touch", async ({
  browserType,
}) => {
  test.skip(
    browserType.name() !== "chromium",
    "only Chromium has a switch for sound without a touch",
  );
  test.setTimeout(TEST_WAIT_MS);
  const server = await startTestServer({ httpsPort: SERVER_PORT });
  try {
    await inBrowser(
      browserType,
      async (context) => {
        await setUpHome(await openTab(context), server);
      },
      "set-up",
    );
    const kitchen = { name: "Kitchen tablet", mayPlay: false };
    const hall = { name: "Hall tablet", mayPlay: true };
    await inHousehold(browserType, server, kitchen, async (silent) => {
      await test.step("alone and without sound it is missed, and a touch lets it ring once", async () => {
        const label = "Boiled eggs";
        await setTimer(silent, label);
        await expect(card(silent, label)).toContainText("Missed at", {
          timeout: TIMER_MS + MISSED_AFTER_MS + 10_000,
        });
        expect(await heard(silent)).toEqual([]);

        await card(silent, label)
          .getByText(/^Missed at/)
          .click();
        await expect.poll(() => heard(silent)).toHaveLength(1);
        await expect(card(silent, label)).not.toContainText("Missed");
        await homeTookAll(silent);

        await loadAnew(silent);
        await dueAt(silent, label);
        const states = (await ringsOf(silent, label)).map(
          ({ ring_state }) => ring_state,
        );
        expect(new Set(states), "it is not due again").toEqual(
          new Set(["ringing"]),
        );
        await stopRing(silent, label);
        await homeTookAll(silent);
      });

      await loadAnew(silent);
      await inHousehold(browserType, server, hall, async (playing) => {
        await test.step("with sound it rings when it is due, and Stop ends it", async () => {
          const label = "Green tea";
          await setTimer(playing, label);
          const due = await dueAt(playing, label);
          await expect.poll(() => heard(playing)).toHaveLength(1);
          const [[ring] = []] = await heard(playing);
          expect(ring?.due_at).toBe(due);
          expect(ring?.sounding_since).toBeGreaterThanOrEqual(due);
          expect(ring?.sounding_since).toBeLessThan(due + REPORT_WAIT_MS / 2);
          await stopRing(playing, label);
          await homeTookAll(playing);
        });

        await test.step("a page without sound leaves it to the other one", async () => {
          const label = "Slow stew";
          await expect
            .poll(
              async () =>
                (await sentOf(playing, "session.capabilities")).at(-1)
                  ?.capabilities.can_ring_now,
            )
            .toBe(true);
          await setTimer(silent, label);
          const due = await dueAt(silent, label);
          await expect(card(playing, label)).toBeVisible({
            timeout: REPORT_WAIT_MS + 10_000,
          });
          expect(Date.now()).toBeGreaterThanOrEqual(due + REPORT_WAIT_MS);
          // Past the moment that it would say so.
          const rest = due + MISSED_AFTER_MS + SOME_TIME_MS - Date.now();
          await silent.waitForTimeout(Math.max(rest, 0));
          const states = (await ringsOf(silent, label)).map(
            ({ ring_state }) => ring_state,
          );
          expect(states).not.toContain("missed");
          await expect(card(silent, label)).toHaveCount(0);
          expect(await heard(silent)).toEqual([]);
          // It is really heard there.
          await expect(card(playing, label)).not.toContainText("Touch");
          await stopRing(playing, label);
        });
      });
    });
  } finally {
    await server.stop();
  }
});
