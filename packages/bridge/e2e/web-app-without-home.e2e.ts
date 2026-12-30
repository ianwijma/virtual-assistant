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
import { inWebAppBrowser, isKept, KEEP_WAIT_MS } from "./kept-page";
import {
  makeOtherPage,
  marksOf,
  OLDER_THAN_REAL,
  REAL_VERSION,
  serverOf,
} from "./other-page";
import { SERVER_PORT } from "./page-address";
import { HOUSEHOLD_HOST } from "./talking";
import { receivedOf, sentOf, tellCore, trace } from "./waking";

const TEST_WAIT_MS = 300_000;
/** The pause before the core's next try may have grown to 30 seconds. */
const RECONNECT_WAIT_MS = 60_000;

const NEWER = "999.0.0";
const OLDER_VERSION = { HEEM_TEST_VERSION: OLDER_THAN_REAL };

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
  await isKept(tab, REAL_VERSION);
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
  await isKept(tab, REAL_VERSION);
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

async function openList(tab: Page) {
  await area(tab, "Lists").click();
  await tab
    .getByRole("button", { name: new RegExp(`^${LIST}`) })
    .first()
    .click();
  await expect(heading(tab, LIST)).toBeVisible();
}

/** On the page of the list, by touching it. */
async function addLine(tab: Page, line: string) {
  await openList(tab);
  await tab.getByRole("button", { name: "Add an item", exact: true }).click();
  const field = tab.getByRole("textbox", { name: "Add an item" });
  await field.fill(line);
  await field.press("Enter");
  await expect(
    tab.getByRole("button", { name: line, exact: true }),
  ).toBeVisible();
}

/** Work in another browser of the same person, on the page of the tests. */
const inOtherBrowser = (
  browserType: BrowserType,
  server: TestServer,
  work: (tab: Page) => Promise<void>,
) =>
  inBrowser(
    browserType,
    async (context) => {
      const tab = await openTab(context);
      await expectConnected(tab);
      await signIn(tab, server);
      await work(tab);
    },
    "another-browser",
  );

/** The list as the copy of that browser has it. */
async function listOf(tab: Page) {
  const read = "device_copy.lists_read";
  const { lists } = await ask(tab, read, {}, "device_copy.lists");
  return lists.find(({ list_name }) => list_name === LIST);
}

const expectLine = (tab: Page, line: string) =>
  expect
    .poll(
      async () => (await listOf(tab))?.lines.map(({ item_text }) => item_text),
      { timeout: RECONNECT_WAIT_MS },
    )
    .toEqual([line]);

/** Another browser of the same person gets the line, so home has it. */
const expectLineAtHome = (
  browserType: BrowserType,
  server: TestServer,
  line: string,
) => inOtherBrowser(browserType, server, (tab) => expectLine(tab, line));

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

/**
 * It rings on this page until Stop. Where the browser cannot play, only the ring is
 * seen: after 15 seconds without a sound the page rightly calls it missed.
 */
async function expectRing(tab: Page, label: string, hasSound: boolean) {
  // The whole screen of a personal page, a card on a household one.
  const ring = tab
    .getByRole("dialog", { name: new RegExp(`^${label}`) })
    .or(tab.getByRole("alert").filter({ hasText: label }));
  await expect(ring).toBeVisible({ timeout: RING_WAIT_MS });
  const [first] = (await receivedOf(tab, "device_copy.timer_rings"))
    .flatMap(({ rings }) => rings)
    .filter((one) => one.label === label);
  expect(first, "the core told of this ring").toBeDefined();
  if (hasSound) {
    expect(first?.ring_state).not.toBe("missed");
    await expect
      .poll(async () =>
        (await sentOf(tab, "device_copy.timers_sounding"))
          .flatMap(({ sounding_rings }) => sounding_rings)
          .map(({ timer_id }) => timer_id),
      )
      .toContain(first?.timer_id);
  }
  await ring.getByRole("button", { name: "Stop" }).click();
  await expect(ring).toHaveCount(0);
}

test("both forms open from a closed browser without home and ring, and a line added on the personal page reaches the other once home is back", async ({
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

      await test.step("and the household page shows it", async () => {
        await idleScreen(kitchen).click();
        await openList(kitchen);
        await expect(button(kitchen, "Tea")).toBeVisible();
      });
    });
  });
});

test("a newer page is offered in both forms, and what waits is sent after Load", async ({
  browserType,
}) => {
  test.setTimeout(TEST_WAIT_MS);
  const newer = await makeOtherPage(profilePath("newer-page"), NEWER);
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
        await inWebAppBrowser(
          browserType,
          async (context) => {
            const personal = await openPersonal(context, server, address);
            await server.stopForNow();
            await server.startAgain(serverOf(newer));

            await test.step("the idle screen has the bar, and Load loads it", async () => {
              // It goes before the bar of the microphone, which there is none of.
              await expect(newerBar(kitchen)).toBeVisible({
                timeout: RECONNECT_WAIT_MS + KEEP_WAIT_MS,
              });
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
              await server.startAgain(serverOf(newer));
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

test("a change that another device made first is shown with both values, and Use mine brings it home", async ({
  browserType,
}) => {
  test.skip(
    browserType.name() !== "chromium",
    "which change was first is decided at home, and one browser shows the card",
  );
  test.setTimeout(TEST_WAIT_MS);
  await withHome(browserType, (server, address) =>
    inWebAppBrowser(browserType, async (context) => {
      const tab = await openPersonal(context, server, address);
      await addLine(tab, "Bread");
      await expectNothingWaits(tab);

      await inOtherBrowser(browserType, server, async (other) => {
        await expectLine(other, "Bread");

        await test.step("without home a person changes the line, and closes the page", async () => {
          await server.stopForNow();
          await expect(awayBar(tab)).toBeVisible();
          await button(tab, "Bread").click();
          const field = tab.getByRole("textbox", { name: "Item text" });
          await field.fill("Rye bread");
          await field.press("Enter");
          await expect(button(tab, "Rye bread")).toBeVisible();
          await expect(waitingMark(tab).first()).toBeVisible();
          expect(await waitingChanges(tab)).toHaveLength(1);
          // No core runs here any more, so nothing of it reaches home.
          await tab.goto("about:blank");
        });

        await test.step("home is back, and takes the change of the other device", async () => {
          await server.startAgain();
          const list = await listOf(other);
          const [line] = list?.lines ?? [];
          if (!list || !line) throw new Error("the other device has no line");
          await ask(
            other,
            "device_copy.list_item_change",
            {
              list_id: list.list_id,
              item_id: line.item_id,
              item_text: "White bread",
            },
            "device_copy.list_saved",
          );
          const outbox = async () => {
            const read = "device_copy.sync_state_read";
            const state = await ask(other, read, {}, "device_copy.sync_state");
            return [state.waiting_changes, state.refused_changes];
          };
          await expect
            .poll(outbox, { timeout: RECONNECT_WAIT_MS })
            .toEqual([[], []]);
        });

        // The nearest box around the title and the card in it.
        const section = tab
          .locator("div")
          .filter({ hasText: /^Needs attention.*was not changed/ })
          .last();
        const useMine = section.getByRole("button", { name: "Use mine" });
        await test.step("the page shows both values, and nothing waits", async () => {
          await tab.goto(address);
          await expect(useMine).toBeVisible({ timeout: RECONNECT_WAIT_MS });
          await expect(section).toContainText("YoursRye bread");
          await expect(section).toContainText("StandsWhite bread");
          await expect(section).toContainText(
            "Another device changed it first",
          );
          expect(await waitingChanges(tab)).toEqual([]);
          await openList(tab);
          await expect(button(tab, "White bread")).toBeVisible();
          await expect(waitingMark(tab)).toHaveCount(0);
        });

        await test.step("Use mine brings the person's value to home", async () => {
          await area(tab, "Overview").click();
          await useMine.click();
          await expect(useMine).toHaveCount(0);
          await expectLine(other, "Rye bread");
          await expectNothingWaits(tab);
          await expect(useMine).toHaveCount(0);
        });
      });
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
        // The app opens before the browser has stored that the step for the voice is
        // over, and a page that is loaded anew meanwhile may show that step again. A
        // line shows only once it is stored, with all that was written before it.
        await addLine(tab, "Tea");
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
