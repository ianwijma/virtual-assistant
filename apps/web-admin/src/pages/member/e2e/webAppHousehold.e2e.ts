/// <reference types="node" />
import { randomUUID } from "node:crypto";
import type {
  HouseholdLists,
  HouseholdTimers,
  PeopleListed,
  PushResult,
  SettingsWritten,
} from "@heem/bridge";
import { expect, type Page, test } from "@playwright/test";
import {
  ADMIN,
  ask,
  devicesNamed,
  openPage,
  setUp,
  waitingDevices,
} from "./panelSteps";
import { cornerColours, picture } from "./pictures";
import { startTestServer } from "./testServer";
import {
  area,
  askToJoin,
  confirmAction,
  heading,
  nameDevice,
  webAppAddress,
} from "./webAppSteps";

test.use({
  // The headless shell shows no notifications: the whole browser does.
  channel: "chromium",
  // The household's address that `setUp` chooses leads to the test server.
  launchOptions: {
    args: [
      "--ignore-certificate-errors",
      "--host-resolver-rules=MAP heem.invalid 127.0.0.1",
    ],
  },
});

const DEVICE = "Kitchen tablet";
const LIST = "Camping trip";
const TIMER = "Slow stew";
/** Of the admin alone: no household device may show any of it. */
const PERSONAL = {
  application: "Chatterbox",
  title: "Message from Robin",
  body: "The surprise party is on Friday",
};
/** What a page asks of the browser's own notifications is logged with this. */
const ASKED = "asks the browser: ";
/** The top left corner of the wallpaper: red, green, blue. */
const CORNER = [246, 163, 92];

const idle = (page: Page) =>
  page.getByRole("button", { name: "Show the areas" });

/** From the idle screen, as a touch does. */
async function openArea(page: Page, name: string) {
  await idle(page).click();
  await area(page, name).click();
}

async function showsNothingPersonal(page: Page) {
  for (const words of Object.values(PERSONAL)) {
    await expect(page.getByText(words)).toHaveCount(0);
  }
}

test("a household browser works like the household tablet", async ({
  browser,
}) => {
  const server = await startTestServer();
  const address = webAppAddress(server);
  try {
    const panel = await (await browser.newContext()).newPage();
    await panel.goto(server.origin);
    await setUp(panel, server);

    const tablet = { width: 1280, height: 800 };
    const household = await browser.newContext({
      // So that it takes itself for a tablet, and not for a computer.
      userAgent:
        "Mozilla/5.0 (Linux; Android 14; Tablet) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36",
      viewport: tablet,
      screen: tablet,
      hasTouch: true,
    });
    const askedOfBrowser: string[] = [];
    household.on("console", (line) => {
      if (line.text().startsWith(ASKED)) askedOfBrowser.push(line.text());
    });
    const newHouseholdPage = async () => {
      const page = await household.newPage();
      await page.addInitScript((asked) => {
        const { prototype } = ServiceWorkerRegistration;
        const show = prototype.showNotification;
        prototype.showNotification = function (title, options) {
          console.log(`${asked}show ${title}`);
          return show.call(this, title, options);
        };
        const request = Notification.requestPermission.bind(Notification);
        Notification.requestPermission = () => {
          console.log(`${asked}permission`);
          return request();
        };
        // As if somebody had switched them on: a personal page would show them.
        localStorage.setItem("heem.web-app.system-notifications", "on");
      }, ASKED);
      return page;
    };
    let page = await newHouseholdPage();
    let device = "";

    await test.step("it asks to join, and an admin approves it", async () => {
      await page.goto(address);
      await askToJoin(page);
      await page.close();
      const waiting = await waitingDevices(panel);
      expect(waiting).toHaveLength(1);
      device = waiting[0]?.device as string;
      const approved = await ask(panel, "devices.approve", { device });
      expect(approved.type).toBe("devices.done");
      // It goes on with its name. Before that it is no device of the household.
      expect(await devicesNamed(panel, DEVICE)).toEqual([]);
      page = await newHouseholdPage();
      await page.goto(address);
      await nameDevice(page, DEVICE, "Kitchen");
      await expect(idle(page)).toBeVisible();
      await page.close();
      expect(await devicesNamed(panel, DEVICE)).toMatchObject([{ device }]);
      // Without a light sensor it goes by the hours, and at night the idle
      // screen has no bars.
      const light = await ask(panel, "settings.write", {
        owner: { type: "device", device },
        values: [{ setting_key: "light_and_dark", value: "light" }],
      });
      expect(light.type).toBe("settings.written");
      expect((light.body as SettingsWritten).denied).toEqual([]);
    });

    await test.step("the admin gives the household's devices a wallpaper", async () => {
      await openPage(panel, "Wallpapers");
      await panel.getByRole("button", { name: "Make a gallery" }).click();
      await panel.getByLabel("Name", { exact: true }).fill("Family trips");
      await panel
        .locator('input[type="file"]')
        .setInputFiles([picture("dusk.png", CORNER, [91, 58, 140])]);
      await panel
        .getByRole("switch", { name: "All household devices" })
        .click();
      const save = panel.getByRole("button", { name: "Save" });
      await save.click();
      await expect(save).toBeHidden();
    });

    await test.step("the admin sends what is theirs to this device too", async () => {
      const { body } = await ask(panel, "people.list", {});
      const admin = (body as PeopleListed).people.find(
        (one) => one.email === ADMIN,
      );
      const written = await ask(panel, "settings.write", {
        owner: { type: "household" },
        values: [
          {
            setting_key: "notification_routing_rules",
            value: [
              {
                rule_id: "to-the-kitchen",
                owner: { type: "person", person: admin?.person },
                what: "everything",
                when: "always",
                targets: [{ device }],
                arrival: "sound",
              },
            ],
          },
        ],
      });
      expect(written.type).toBe("settings.written");
      expect((written.body as SettingsWritten).denied).toEqual([]);
      // The server reads the rules at its start, and else once a minute.
      await server.stopForNow();
      await server.startAgain();
    });

    await test.step("the idle screen has the clock, the figure and the wallpaper", async () => {
      page = await newHouseholdPage();
      await page.goto(address);
      await expect(idle(page)).toBeVisible();
      await expect(page.locator("time")).toBeVisible();
      await expect(page.locator("time")).toHaveText(/\d\d:\d\d/);
      await expect(
        page
          .locator('canvas[data-figure-drawn="true"], img[data-figure-still]')
          .first(),
      ).toBeVisible();
      const wallpaper = page.locator(
        '[data-darkness="day"] > div[aria-hidden="true"]',
      );
      await expect(wallpaper).toHaveCSS("background-image", /blob:/);
      await expect(wallpaper).toHaveCSS("opacity", "1");
      expect(await wallpaper.evaluateAll(cornerColours)).toEqual([
        [...CORNER, 255].join(),
      ]);
    });

    const listId = randomUUID();
    await test.step("a household list shows, and an entry made here reaches home", async () => {
      const itemId = randomUUID();
      const pushed = await ask(panel, "sync.push", {
        changes: [
          {
            change: randomUUID(),
            log: "household",
            record_key: `list:${listId}`,
            creates_record: true,
            kind: "list.created",
            data: { list_id: listId, list_name: LIST, list_kind: "checklist" },
          },
          {
            change: randomUUID(),
            log: "household",
            record_key: `list:${listId}/item:${itemId}`,
            kind: "list.item_added",
            data: { list_id: listId, item_id: itemId, item_text: "Tent pegs" },
          },
        ],
      });
      expect(pushed.type).toBe("sync.push_result");
      expect((pushed.body as PushResult).refused).toEqual([]);

      await openArea(page, "Lists");
      await page.getByRole("button", { name: new RegExp(`^${LIST}`) }).click();
      await expect(heading(page, LIST)).toBeVisible();
      const entry = (words: string) =>
        page.getByRole("button", { name: words, exact: true });
      await expect(entry("Tent pegs")).toBeVisible();

      await entry("Add an item").click();
      const field = page.getByRole("textbox", { name: "Add an item" });
      await field.fill("Matches");
      await field.press("Enter");
      await expect(entry("Matches")).toBeVisible();
      // Home tells the panel how many entries a list has, and not their words.
      const entriesAtHome = async () => {
        const { body } = await ask(panel, "lists.household_read", {});
        return (body as HouseholdLists).lists.find(
          (one) => one.list_id === listId,
        )?.entry_count;
      };
      await expect.poll(entriesAtHome).toBe(2);
    });

    await test.step("a timer set here shows, reaches home and has a glance bar", async () => {
      await area(page, "Timers").click();
      await page.getByRole("button", { name: "New", exact: true }).click();
      await page.getByRole("menuitem", { name: "Timer" }).click();
      const sheet = page.getByRole("dialog", { name: "New timer" });
      // Longer than the test: it never rings.
      await sheet.getByLabel("Minutes").fill("90");
      await sheet.getByLabel("Name").fill(TIMER);
      await sheet.getByRole("button", { name: "Start" }).click();
      await expect(sheet).toHaveCount(0);
      await expect(page.getByText(TIMER).first()).toBeVisible();
      const timersAtHome = async () => {
        const { body } = await ask(panel, "timers.household_read", {});
        return (body as HouseholdTimers).timers.map((one) => one.label);
      };
      await expect.poll(timersAtHome).toContain(TIMER);

      // It begins at the idle screen.
      await page.reload();
      await expect(idle(page)).toBeVisible();
      await expect(
        page.getByRole("button", { name: new RegExp(TIMER) }),
      ).toBeVisible();
    });

    await test.step("of a personal notification it never shows the text, of a household one it does", async () => {
      await openArea(page, "Overview");
      await expect(heading(page, "Overview")).toBeVisible();
      await expect(page.getByText("Get notifications here")).toHaveCount(0);
      // They are switched on, the browser would let it, and nobody looks at the
      // page: a personal page shows the browser's notifications then. No
      // `visibilitychange`, so that the web app stays as it is.
      await household.grantPermissions(["notifications"], {
        origin: new URL(address).origin,
      });
      await page.evaluate(() => {
        Object.defineProperty(document, "visibilityState", {
          configurable: true,
          get: () => "hidden",
        });
      });

      // The personal one first, so it is there once the household's is.
      const sent = await ask(
        panel,
        "lists.send",
        { list_id: listId, device_id: device },
        [
          {
            type: "notifications.forwarded",
            body: {
              ...PERSONAL,
              source_key: "chatterbox-1",
              needs_answer: false,
              can_reply: false,
            },
          },
        ],
      );
      expect(sent.type).toBe("enrolment.done");

      // The cards leave after some seconds.
      const cards = page.locator("[data-notification-cards]");
      await expect(cards).toContainText(LIST);
      await showsNothingPersonal(page);

      // In the Overview both are there.
      await expect(page.getByText("2 need you", { exact: true })).toBeVisible();
      await expect(page.getByText(/^Sent by /)).toBeVisible();
      await showsNothingPersonal(page);

      await area(page, "Timeline").click();
      await expect(heading(page, "Timeline")).toBeVisible();
      await expect(page.getByText(/^Sent by /)).toBeVisible();
      await showsNothingPersonal(page);
    });

    await test.step("it uses none of the browser's own notifications", async () => {
      expect(askedOfBrowser).toEqual([]);
      await page.close();
    });

    await test.step("after a minute without a touch the idle screen comes back", async () => {
      page = await newHouseholdPage();
      // Only the page's own clock: the core has its own, in a worker.
      await page.clock.install();
      await page.goto(address);
      await openArea(page, "Lists");
      await expect(
        page.getByRole("button", { name: "New list" }),
      ).toBeVisible();
      await page.clock.fastForward(40_000);
      await expect(area(page, "Overview")).toBeVisible();
      await page.clock.fastForward(25_000);
      await expect(idle(page)).toBeVisible();
      await expect(area(page, "Overview")).toHaveCount(0);
    });

    await test.step("its settings have what a browser can do", async () => {
      await openArea(page, "Settings");
      await expect(heading(page, "Settings")).toBeVisible();
      // Volume and brightness would come together with this one.
      await expect(
        page.getByText("Night screen", { exact: true }),
      ).toBeVisible();
      await expect(page.getByRole("slider")).toHaveCount(0);
      for (const words of [/^Volume/, /^Brightness/, /kiosk/i]) {
        await expect(page.getByText(words)).toHaveCount(0);
      }
      const canBeFullScreen = await page.evaluate(
        () => document.fullscreenEnabled,
      );
      await expect(
        page.getByRole("switch", { name: "Full screen" }),
      ).toHaveCount(canBeFullScreen ? 1 : 0);
      await expect(
        page.getByRole("switch", { name: "Hear the wake word" }),
      ).toBeVisible();
      await expect(page.getByRole("button", { name: /^Accent/ })).toBeVisible();
      await expect(
        page.getByRole("button", { name: "For an admin" }),
      ).toBeVisible();
    });

    await test.step("a reset asks for an admin's mailed code, and begins again", async () => {
      await expect(page.getByText("Reset this app")).toHaveCount(0);
      await page.getByRole("button", { name: "For an admin" }).click();
      const sheet = page.getByRole("dialog", { name: "For an admin" });
      const before = server.mail.countTo(ADMIN);
      await sheet.getByRole("button", { name: "Send code" }).click();
      await sheet.getByRole("textbox", { name: "An admin's code" }).focus();
      await page.keyboard.type(await server.mail.codeTo(ADMIN, before));
      await sheet.getByRole("button", { name: "Confirm" }).click();
      await expect(sheet).toHaveCount(0);

      expect(await devicesNamed(panel, DEVICE)).toHaveLength(1);
      await confirmAction(page, "Reset this app", "Reset");
      await expect(heading(page, "Hello")).toBeVisible();
      expect(await devicesNamed(panel, DEVICE)).toEqual([]);
      expect(askedOfBrowser).toEqual([]);
    });
  } finally {
    await server.stop();
  }
});
