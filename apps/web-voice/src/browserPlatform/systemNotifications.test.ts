// @vitest-environment jsdom

import type { Notification, NotificationDelivered } from "@heem/bridge";
import { afterEach, expect, test } from "vitest";
import { createSystemNotifications } from "./systemNotifications";

afterEach(() => localStorage.clear());

/** A browser that asks the person once, and keeps what is shown. */
function fakeBrowser() {
  const shown = new Map<string, { title: string; body: string }>();
  const browser = {
    now: "default" as NotificationPermission,
    /** What the person answers when they are asked. */
    answer: "granted" as NotificationPermission,
    isHidden: true,
    shown,
    permission: () => browser.now,
    requestPermission: async () => {
      browser.now = browser.answer;
    },
    whenRunning: async () => browser.worker,
    registration: async () => browser.worker,
    watchPermission: () => {},
    isInView: () => !browser.isHidden,
    worker: {
      showNotification: async (title: string, options: NotificationOptions) => {
        shown.set(options.tag ?? "", { title, body: options.body ?? "" });
      },
      getNotifications: async ({ tag }: { tag?: string } = {}) =>
        [...shown]
          .filter(([key]) => !tag || key === tag)
          .map(([key, words]) => ({
            ...words,
            close: () => shown.delete(key),
          })),
    } as unknown as ServiceWorkerRegistration,
  };
  return browser;
}

/** After all that was asked of the page has run. */
const done = () => new Promise((resolve) => setTimeout(resolve, 0));

const notification: Notification = {
  notification_id: "bins",
  owner: { type: "household" },
  kind: "notification",
  source_name: "Juno",
  arrived_at: 0,
  section: "needs_attention",
  needs_answer: false,
  seen_by: [],
  waiting_for_source: false,
  title: "Bins go out tonight",
  body: "Reminder",
};
const delivered: NotificationDelivered = {
  notification,
  delivery_id: "d1",
  arrival: "sound",
  owner_only: false,
};

test("the card, the bar and the switch follow the choice and the browser", async () => {
  const browser = fakeBrowser();
  const notifications = createSystemNotifications(browser);
  expect(notifications.state()).toBe("unavailable");
  notifications.subscribe(() => {});
  await done();
  expect(notifications.state()).toBe("offer");
  notifications.postpone();
  expect(notifications.state()).toBe("off");
  // The browser's question is only closed: "Not now" still holds.
  browser.answer = "default";
  notifications.turnOn();
  await done();
  expect(notifications.state()).toBe("off");

  browser.answer = "denied";
  notifications.turnOn();
  await done();
  expect(notifications.state()).toBe("blocked_untold");
  notifications.acknowledgeBlocked();
  expect(notifications.state()).toBe("blocked");
  // Allowed in the browser's settings, and later asked for anew.
  browser.now = "granted";
  expect(notifications.state()).toBe("on");
  browser.now = "default";
  expect(notifications.state()).toBe("offer");
  browser.now = "granted";
  notifications.turnOff();
  expect(notifications.state()).toBe("off");
});

test("shown while out of view, and taken down when settled or for the next person", async () => {
  const browser = fakeBrowser();
  const notifications = createSystemNotifications(browser);
  notifications.subscribe(() => {});
  notifications.turnOn();
  await done();
  const titles = () => [...browser.shown.values()].map(({ title }) => title);

  browser.isHidden = false;
  notifications.show(delivered);
  await done();
  expect(titles()).toEqual([]);
  browser.isHidden = true;
  notifications.update(notification);
  await done();
  expect(titles()).toEqual([]);

  notifications.show(delivered);
  notifications.update({ ...notification, title: "Bins go out now" });
  await done();
  expect(titles()).toEqual(["Bins go out now"]);
  notifications.update({ ...notification, section: "settled" });
  await done();
  expect(titles()).toEqual([]);

  // A take-down right after a show takes that one down too.
  notifications.show(delivered);
  notifications.takeDown("bins");
  await done();
  expect(titles()).toEqual([]);

  notifications.show(delivered);
  await notifications.takeDownAll();
  expect(titles()).toEqual([]);
  notifications.show(delivered);
  await done();
  expect(titles()).toEqual([]);
  expect(localStorage.length).toBe(0);
});

test("a take-down that the page did not finish goes on in the next one", async () => {
  const browser = fakeBrowser();
  const first = createSystemNotifications(browser);
  first.subscribe(() => {});
  first.turnOn();
  await done();
  first.show(delivered);
  await done();
  expect(browser.shown.size).toBe(1);
  const { registration } = browser;
  // The page closes before the browser has answered.
  browser.registration = () => new Promise(() => {});
  void first.takeDownAll();
  await done();
  expect(browser.shown.size).toBe(1);

  browser.registration = registration;
  createSystemNotifications(browser);
  await done();
  expect(browser.shown.size).toBe(0);
  expect(localStorage.length).toBe(0);
});
