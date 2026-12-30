// The built web app opens and works while its real server is off, in both forms,
// and says so. What is changed meanwhile reaches the server later: also after a
// newer page was loaded, and after the server was an older one for a while.
import {
  type BrowserContext,
  type BrowserType,
  expect,
  type Page,
} from "@playwright/test";
import {
  startTestServer,
  type TestServer,
} from "../../../apps/web-admin/src/pages/member/e2e/testServer";
import {
  area,
  askToJoin,
  heading,
  isSetUpAsPersonal,
  setUpAsPersonal,
  tryAgain,
  webAppAddress,
} from "../../../apps/web-admin/src/pages/member/e2e/webAppSteps";
import { ask, inBrowser, openTab, profilePath, test } from "./browser";
import {
  approveWaitingDevice,
  expectConnected,
  setUpHome,
  signIn,
} from "./home";
import { expectPageKept, inWebAppBrowser, KEEP_WAIT_MS } from "./kept-page";
import { makeOtherPage, marksOf } from "./other-page";
import { SERVER_PORT } from "./page-address";
import { HOUSEHOLD_HOST } from "./talking";
import { receivedOf, sentOf, tellCore, trace } from "./waking";

const TEST_WAIT_MS = 300_000;
/** The pause before the core's next try may have grown to 30 seconds. */
const RECONNECT_WAIT_MS = 60_000;

const NEWER = "999.0.0";
const OLDER_VERSION = { HEEM_TEST_VERSION: "0.0.0" };

const LIST = "Groceries";
/** Long enough to close both browsers and open them again. */
const TIMER_MS = 20_000;
/**
 * Until it surely rings: a ring that was due while no page was open is held back
 * for up to 15 seconds without a connection.
 */
const RING_WAIT_MS = TIMER_MS + 40_000;

const PERSONAL = "personal";
const KITCHEN = "kitchen";

/** Work with a server whose first set-up is finished, and the web app's address. */
async function withHome(
  browserType: BrowserType,
  work: (server: TestServer, address: string) => Promise<void>,
) {
  const server = await startTestServer({ httpsPort: SERVER_PORT });
  try {
    await inBrowser(
      browserType,
      async (context) => setUpHome(await openTab(context), server),
      "set-up",
    );
    await work(
      server,
      webAppAddress(server).replace("heem.invalid", HOUSEHOLD_HOST),
    );
  } finally {
    await server.stop();
  }
}

async function openApp(context: BrowserContext, address: string) {
  const tab = await context.newPage();
  await trace(tab);
  await tab.goto(address);
  return tab;
}

/** A person's page that is whole in its browser, with an empty list. */
async function openPersonal(
  context: BrowserContext,
  server: TestServer,
  address: string,
) {
  const tab = await openApp(context, address);
  await setUpAsPersonal(tab, server, "Laptop");
  await expectPageKept(tab);
  await area(tab, "Lists").click();
  await tab.getByRole("button", { name: "New list" }).click();
  const sheet = tab.getByRole("dialog", { name: "New list" });
  await sheet.getByLabel("Name").fill(LIST);
  await sheet.getByRole("button", { name: "Create" }).click();
  await expect(sheet).toHaveCount(0);
  await expectNothingWaits(tab);
  return tab;
}

const idleScreen = (tab: Page) =>
  tab.getByRole("button", { name: "Show the areas" });

/** A household page that is whole in its browser, on its idle screen. */
async function openKitchen(
  context: BrowserContext,
  server: TestServer,
  address: string,
) {
  const tab = await openApp(context, address);
  await askToJoin(tab, "Kitchen tablet");
  // At night the idle screen is dark, without a light sensor by the hours.
  await approveWaitingDevice(tab, server, [
    { setting_key: "light_and_dark", value: "light" },
  ]);
  await expect(idleScreen(tab)).toBeVisible();
  await expectPageKept(tab);
  return tab;
}

/** What waits to be sent, as kinds of events. */
async function waitingChanges(tab: Page) {
  const answers = () => receivedOf(tab, "device_copy.sync_state");
  const before = (await answers()).length;
  await tellCore(tab, "device_copy.sync_state_read", {});
  await expect
    .poll(async () => (await answers()).length)
    .toBeGreaterThan(before);
  return (await answers())
    .at(-1)
    ?.waiting_changes.map(({ event_kind }) => event_kind);
}

const expectNothingWaits = (tab: Page) =>
  expect
    .poll(() => waitingChanges(tab), { timeout: RECONNECT_WAIT_MS })
    .toEqual([]);

/** On the page of the lists, by touching it. */
async function addLine(tab: Page, line: string) {
  await area(tab, "Lists").click();
  await tab
    .getByRole("button", { name: new RegExp(`^${LIST}`) })
    .first()
    .click();
  await expect(heading(tab, LIST)).toBeVisible();
  await tab.getByRole("button", { name: "Add an item", exact: true }).click();
  const field = tab.getByRole("textbox", { name: "Add an item" });
  await field.fill(line);
  await field.press("Enter");
  await expect(
    tab.getByRole("button", { name: line, exact: true }),
  ).toBeVisible();
}

/** Another browser of the same person gets the line, so home has it. */
const expectLineAtHome = (
  browserType: BrowserType,
  server: TestServer,
  line: string,
) =>
  inBrowser(
    browserType,
    async (context) => {
      const tab = await openTab(context);
      await expectConnected(tab);
      await signIn(tab, server);
      const lines = async () => {
        const read = "device_copy.lists_read";
        const { lists } = await ask(tab, read, {}, "device_copy.lists");
        return lists
          .find(({ list_name }) => list_name === LIST)
          ?.lines.map(({ item_text }) => item_text);
      };
      await expect.poll(lines).toEqual([line]);
    },
    "another-browser",
  );

const waitingMark = (tab: Page) =>
  tab.getByText("Waiting to send", { exact: true });
const awayBar = (tab: Page) =>
  tab.getByText(/^Home cannot be reached\. Showing the copy from \d\d:\d\d\.$/);
const olderBar = (tab: Page) =>
  tab.getByText(
    "Home runs an older version. Your changes wait here until home is updated.",
  );
const newerBar = (tab: Page) => tab.getByText(`Heem ${NEWER} is ready`);
const readyBar = (tab: Page) =>
  tab.getByText("Heem now opens without home too.");
const button = (tab: Page, name: string) =>
  tab.getByRole("button", { name, exact: true });

/** How often the core said that home is older than this page, since it was loaded. */
const olderAnswers = async (tab: Page) =>
  (await receivedOf(tab, "session.connect_failed")).filter(
    ({ failure }) => failure === "older_server",
  ).length;

const setTimer = (tab: Page, label: string) =>
  tellCore(tab, "device_copy.timer_set", {
    timer_kind: "timer",
    label,
    duration_ms: TIMER_MS,
    repeat_days: [],
  });

/** It rings on this page, where the browser can play also with its sound, until Stop. */
async function expectRing(tab: Page, label: string, hasSound: boolean) {
  // The whole screen of a personal page, a card on a household one.
  const ring = tab
    .getByRole("dialog", { name: new RegExp(`^${label}`) })
    .or(tab.getByRole("alert").filter({ hasText: label }));
  await expect(ring).toBeVisible({ timeout: RING_WAIT_MS });
  const states = (await receivedOf(tab, "device_copy.timer_rings"))
    .flatMap(({ rings }) => rings)
    .filter((one) => one.label === label)
    .map(({ ring_state }) => ring_state);
  expect(states[0]).not.toBe("missed");
  if (hasSound) {
    await expect
      .poll(async () =>
        (await sentOf(tab, "device_copy.timers_sounding")).flatMap(
          ({ sounding_rings }) => sounding_rings,
        ),
      )
      .not.toEqual([]);
  }
  await ring.getByRole("button", { name: "Stop" }).click();
  await expect(ring).toHaveCount(0);
}

test("both forms open from a closed browser without home, ring, and take a change that arrives later", async ({
  browserType,
}) => {
  test.setTimeout(TEST_WAIT_MS);
  // A Firefox on a machine without a sound card may not play.
  const hasSound = browserType.name() === "chromium";
  /** Work in both browsers. They are closed after it, and keep what they stored. */
  const inBoth = (
    work: (personal: BrowserContext, kitchen: BrowserContext) => Promise<void>,
  ) =>
    inWebAppBrowser(
      browserType,
      (personal) =>
        inWebAppBrowser(
          browserType,
          (kitchen) => work(personal, kitchen),
          KITCHEN,
        ),
      PERSONAL,
    );

  await withHome(browserType, async (server, address) => {
    await inBoth(async (personalBrowser, kitchenBrowser) => {
      // One after the other: both get their codes in the mail of the admin.
      const personal = await openPersonal(personalBrowser, server, address);
      const kitchen = await openKitchen(kitchenBrowser, server, address);
      await test.step("the page says once that it opens without home", async () => {
        await expect(readyBar(personal)).toBeVisible();
        await button(personal, "OK").click();
        await expect(readyBar(personal)).toHaveCount(0);
        await area(personal, "Settings").click();
        await expect(
          personal.getByText("Opens without home", { exact: true }),
        ).toBeVisible();
      });
      await setTimer(personal, "Green tea");
      await setTimer(kitchen, "Boiled eggs");
      await expectNothingWaits(personal);
      await expectNothingWaits(kitchen);
      await server.stopForNow();
    });

    await inBoth(async (personalBrowser, kitchenBrowser) => {
      const personal = await openApp(personalBrowser, address);
      const kitchen = await openApp(kitchenBrowser, address);
      await test.step("each opens, and rings", async () => {
        await expect(area(personal, "Overview")).toBeVisible();
        await expect(idleScreen(kitchen)).toBeVisible();
        await expect(awayBar(personal)).toBeVisible();
        await expect(awayBar(kitchen)).toBeVisible();
        await Promise.all([
          expectRing(personal, "Green tea", hasSound),
          expectRing(kitchen, "Boiled eggs", hasSound),
        ]);
      });

      await test.step("a line that is added waits, and the page says so", async () => {
        await addLine(personal, "Tea");
        await expect(waitingMark(personal).first()).toBeVisible();
        await expect(awayBar(personal)).toBeVisible();
      });

      await test.step("it arrives once home is back", async () => {
        await server.startAgain();
        for (const tab of [personal, kitchen]) {
          await expect(tryAgain(tab)).toHaveCount(0, {
            timeout: RECONNECT_WAIT_MS,
          });
        }
        await expect(waitingMark(personal)).toHaveCount(0);
        await expectNothingWaits(personal);
        await expectLineAtHome(browserType, server, "Tea");
        await expect(readyBar(personal)).toHaveCount(0);
      });
    });
  });
});

test("a newer page is offered in both forms, and what waits is sent after Load", async ({
  browserType,
}) => {
  test.setTimeout(TEST_WAIT_MS);
  const webAppDir = await makeOtherPage(profilePath("newer-page"), NEWER);
  const isNewerPage = (tab: Page) =>
    // It asks a page that may be on its way out.
    expect(async () => {
      expect((await marksOf(tab)).page).toBe(NEWER);
    }).toPass({ timeout: KEEP_WAIT_MS });

  await withHome(browserType, async (server, address) => {
    await inWebAppBrowser(
      browserType,
      async (context) => {
        const kitchen = await openKitchen(context, server, address);
        await test.step("the household page has nothing else to say", async () => {
          await idleScreen(kitchen).click();
          await button(kitchen, "Settings").click();
          // There is no microphone, whose bar would go first.
          const hears = kitchen.getByRole("switch", {
            name: "Hear the wake word",
          });
          await hears.click();
          // The browser stored it.
          const choices = () =>
            receivedOf(kitchen, "device_copy.web_app_listening");
          await expect
            .poll(async () => (await choices()).at(-1))
            .toEqual({ while_page_in_view: false });
          await kitchen.reload();
          await expect(idleScreen(kitchen)).toBeVisible();
        });

        await inWebAppBrowser(
          browserType,
          async (context) => {
            const personal = await openPersonal(context, server, address);
            await server.stopForNow();
            await server.startAgain({ webAppDir });

            await test.step("the idle screen has the bar, and Load loads it", async () => {
              const mayTurnOff = kitchen.getByText(
                /^This screen may turn off by itself/,
              );
              const wait = { timeout: RECONNECT_WAIT_MS + KEEP_WAIT_MS };
              await expect(newerBar(kitchen).or(mayTurnOff)).toBeVisible(wait);
              // A browser that keeps no screen on says so first.
              if (await mayTurnOff.isVisible()) {
                await button(kitchen, "OK").click();
              }
              await expect(newerBar(kitchen)).toBeVisible(wait);
              await button(kitchen, "Load").click();
              await isNewerPage(kitchen);
              await expect(idleScreen(kitchen)).toBeVisible();
              await expect(newerBar(kitchen)).toHaveCount(0);
            });

            await test.step("a change that home does not take yet outlives Load", async () => {
              await expect(newerBar(personal)).toBeVisible({
                timeout: RECONNECT_WAIT_MS + KEEP_WAIT_MS,
              });
              // It answers nothing from here on, and the page does not know yet.
              server.freeze();
              await addLine(personal, "Milk");
              expect(await waitingChanges(personal)).toEqual([
                "list.item_added",
              ]);
              await button(personal, "Load").click();
              await isNewerPage(personal);
              expect(await waitingChanges(personal)).toEqual([
                "list.item_added",
              ]);
            });

            await test.step("and is sent once home answers", async () => {
              await server.stopForNow();
              await server.startAgain({ webAppDir });
              await expectNothingWaits(personal);
              await expectLineAtHome(browserType, server, "Milk");
            });
          },
          PERSONAL,
        );
      },
      KITCHEN,
    );
  });
});

test("an older home is said and gets nothing, until it is updated", async ({
  browserType,
}) => {
  test.setTimeout(TEST_WAIT_MS);
  await withHome(browserType, (server, address) =>
    inWebAppBrowser(browserType, async (context) => {
      const tab = await openPersonal(context, server, address);
      const inTime = { timeout: RECONNECT_WAIT_MS };
      await server.stopForNow();
      await expect(awayBar(tab)).toBeVisible();
      await server.startAgain({ env: OLDER_VERSION });
      await expect(olderBar(tab)).toBeVisible(inTime);
      await expect(awayBar(tab)).toHaveCount(0);

      await addLine(tab, "Bread");
      await expect(waitingMark(tab).first()).toBeVisible();
      const before = await olderAnswers(tab);
      await tryAgain(tab).click();
      await expect.poll(() => olderAnswers(tab)).toBeGreaterThan(before);

      // The same in a page that never met the newer home.
      await tab.reload();
      await expect(olderBar(tab)).toBeVisible();
      await expect.poll(() => olderAnswers(tab)).toBeGreaterThanOrEqual(2);
      expect(await receivedOf(tab, "session.welcome")).toEqual([]);
      expect(await waitingChanges(tab)).toEqual(["list.item_added"]);

      // It follows the last attempt.
      await server.stopForNow();
      await expect(awayBar(tab)).toBeVisible(inTime);

      await server.startAgain();
      await expect(tryAgain(tab)).toHaveCount(0, inTime);
      await expectNothingWaits(tab);
      await expectLineAtHome(browserType, server, "Bread");
    }),
  );
});

/** As a browser does by itself after a while. No core may have it open. */
async function deleteCopy(tab: Page, address: string) {
  // A page of the same address that starts no core, and is kept too.
  await tab.goto(`${address}favicon.svg`);
  const deleted = await tab.evaluate(async () => {
    const names = (await indexedDB.databases())
      .map(({ name }) => name ?? "")
      .filter((name) => name.startsWith("heem.web-app"));
    for (const name of names) {
      await new Promise<void>((resolve, reject) => {
        const asked = indexedDB.deleteDatabase(name);
        asked.onsuccess = () => resolve();
        asked.onerror = () => reject(asked.error);
      });
    }
    return names.length;
  });
  expect(deleted, "the copy was there").toBeGreaterThan(0);
}

test("the set-up starts again after the browser deleted the copy and kept the page", async ({
  browserType,
}) => {
  test.setTimeout(TEST_WAIT_MS);
  await withHome(browserType, (server, address) =>
    inWebAppBrowser(browserType, async (context) => {
      const tab = await openPersonal(context, server, address);

      await test.step("without home it waits for home", async () => {
        await server.stopForNow();
        await deleteCopy(tab, address);
        await tab.goto(address);
        await expect(heading(tab, "Home cannot be reached")).toBeVisible();
        await server.startAgain();
        await expect(heading(tab, "Hello")).toBeVisible({
          timeout: RECONNECT_WAIT_MS,
        });
      });

      await test.step("with home it begins at once, and ends as the first did", async () => {
        await deleteCopy(tab, address);
        await tab.goto(address);
        await expect(heading(tab, "Hello")).toBeVisible();
        await setUpAsPersonal(tab, server, "Laptop again");
        await tab.reload();
        await isSetUpAsPersonal(tab);
        await area(tab, "Lists").click();
        await expect(
          tab.getByRole("button", { name: new RegExp(`^${LIST}`) }).first(),
        ).toBeVisible();
      });
    }),
  );
});
