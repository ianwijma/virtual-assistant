// The browser's own notifications, while the page is open but not in view. The
// page shows them itself, through its service worker: most phone browsers want
// that.
import type {
  SystemNotifications,
  SystemNotificationsState,
} from "@heem/app-frame/platform";
import type { Notification, NotificationDelivered } from "@heem/bridge";
import {
  SERVICE_WORKER_FILE,
  shownOptions,
  tagOf,
} from "../serviceWorker/shownNotification";

/** What the person chose. A reset clears it with the other `heem.web-app.` keys. */
const CHOICE_KEY = "heem.web-app.system-notifications";

/** `on_told`: on, and "OK" was said to the bar about a blocking browser. */
type Choice = "on" | "off" | "on_told";

/** What of the browser this needs. */
export type NotifyingBrowser = {
  permission(): NotificationPermission;
  requestPermission(): Promise<unknown>;
  /** Registers the service worker, and gives it once it runs. */
  register(): Promise<ServiceWorkerRegistration>;
  /** The one that this page or an earlier one registered. */
  registration(): Promise<ServiceWorkerRegistration | undefined>;
  /** Calls the listener when the person may have changed the permission. */
  watchPermission(listener: () => void): void;
  isInView(): boolean;
};

/** None where the browser cannot show them. */
function thisBrowser(): NotifyingBrowser | undefined {
  // The dev server has no service worker.
  if (import.meta.env.DEV) return undefined;
  if (typeof Notification === "undefined" || !navigator.serviceWorker) {
    return undefined;
  }
  const { serviceWorker } = navigator;
  return {
    permission: () => Notification.permission,
    requestPermission: async () => Notification.requestPermission(),
    register: async () => {
      const path = `${import.meta.env.BASE_URL}${SERVICE_WORKER_FILE}`;
      await serviceWorker.register(path, { updateViaCache: "none" });
      return serviceWorker.ready;
    },
    registration: () => serviceWorker.getRegistration(),
    watchPermission(listener) {
      document.addEventListener("visibilitychange", listener);
      navigator.permissions?.query({ name: "notifications" }).then(
        (status) => status.addEventListener("change", listener),
        () => {},
      );
    },
    isInView: () => document.visibilityState === "visible",
  };
}

/**
 * The choice as the storage has it: another tab may have had the web app since.
 * A browser that blocks the storage forgets the choice with the page.
 */
function choiceStore() {
  let choice: Choice | undefined;
  let isStored = true;
  return {
    read(): Choice | undefined {
      if (!isStored) return choice;
      try {
        const kept = localStorage.getItem(CHOICE_KEY);
        choice =
          kept === "on" || kept === "off" || kept === "on_told"
            ? kept
            : undefined;
      } catch {
        isStored = false;
      }
      return choice;
    },
    keep(next: Choice | undefined) {
      choice = next;
      try {
        if (next) localStorage.setItem(CHOICE_KEY, next);
        else localStorage.removeItem(CHOICE_KEY);
        isStored = true;
      } catch (error) {
        isStored = false;
        console.warn(
          "web app: the choice about notifications is not kept",
          error,
        );
      }
    },
  };
}

/**
 * There from when all are to go until they are gone, so that the next page goes
 * on with it. A reset does not clear it: it has none of the prefixes of one.
 */
const TAKE_DOWN_KEY = "heem.web-app-take-down";

function noteTakeDown() {
  try {
    localStorage.setItem(TAKE_DOWN_KEY, "all");
  } catch {
    // This page still takes them down.
  }
}

function isTakeDownNoted() {
  try {
    return localStorage.getItem(TAKE_DOWN_KEY) !== null;
  } catch {
    return false;
  }
}

function forgetTakeDown() {
  try {
    localStorage.removeItem(TAKE_DOWN_KEY);
  } catch {
    // Nothing was noted either.
  }
}

const warn = (error: unknown) =>
  console.warn("web app: a notification of the browser failed", error);

/** Without a tag, all that are shown. */
async function close(registration: ServiceWorkerRegistration, tag?: string) {
  const shown = await registration.getNotifications(tag ? { tag } : {});
  for (const one of shown) one.close();
}

const titleOf = ({ title, source_name }: Notification) => title || source_name;

function draw(
  registration: ServiceWorkerRegistration,
  notification: Notification,
  how: { isSilent: boolean; alertsAgain: boolean },
) {
  return registration.showNotification(
    titleOf(notification),
    shownOptions(notification.notification_id, {
      body: notification.body,
      icon: `${import.meta.env.BASE_URL}apple-touch-icon.png`,
      ...how,
    }),
  );
}

export type BrowserSystemNotifications = SystemNotifications & {
  /** Takes down all of them and forgets the choice. It never rejects. */
  takeDownAll(): Promise<void>;
};

export function createSystemNotifications(
  browser: NotifyingBrowser | undefined = thisBrowser(),
): BrowserSystemNotifications {
  const listeners = new Set<() => void>();
  const changed = () => {
    for (const listener of listeners) listener();
  };
  const chosen = choiceStore();
  let worker: Promise<ServiceWorkerRegistration | undefined> | undefined;
  let isUsable = false;
  // Set by `takeDownAll`, until a page of the app that begins after it reads
  // this.
  let isOver = false;

  /** Closes all, also without a registration of this page. It never rejects. */
  const closeAll = async () => {
    try {
      const registration = await browser?.registration();
      if (registration) await close(registration);
      forgetTakeDown();
    } catch (error) {
      warn(error);
    }
  };
  // What an earlier page did not finish goes before anything new is shown.
  let queue = isTakeDownNoted() ? closeAll() : Promise.resolve();

  /** Registers the service worker, once. */
  const start = () => {
    worker ??=
      browser?.register().then(
        (registration) => {
          isUsable = true;
          browser.watchPermission(changed);
          changed();
          return registration;
        },
        // Such as with a certificate that the browser does not trust.
        (error) => {
          warn(error);
          return undefined;
        },
      ) ?? Promise.resolve(undefined);
    return worker;
  };

  /**
   * One after the other: a take-down that comes right after a show also takes
   * that one down.
   */
  const inTurn = (
    task: (registration: ServiceWorkerRegistration) => Promise<void>,
  ) => {
    const started = start();
    queue = queue
      .then(async () => {
        const registration = await started;
        if (registration && !isOver) await task(registration);
      })
      .catch(warn);
  };

  const state = (): SystemNotificationsState => {
    if (!browser || !isUsable || isOver) return "unavailable";
    const permission = browser.permission();
    const choice = chosen.read();
    if (permission === "denied") {
      return choice === "on" ? "blocked_untold" : "blocked";
    }
    if (choice === undefined) return "offer";
    if (choice === "off") return "off";
    return permission === "granted" ? "on" : "offer";
  };

  const choose = (next: Choice) => {
    chosen.keep(next);
    changed();
  };

  return {
    subscribe(listener) {
      isOver = false;
      listeners.add(listener);
      void start();
      return () => {
        listeners.delete(listener);
      };
    },
    state,
    turnOn() {
      if (!browser) return;
      const before = chosen.read();
      choose("on");
      browser.requestPermission().then(() => {
        // The question was only closed: "Not now" still holds.
        if (browser.permission() === "default" && chosen.read() === "on") {
          chosen.keep(before);
        }
        changed();
      }, warn);
    },
    turnOff() {
      choose("off");
      inTurn((registration) => close(registration));
    },
    postpone: () => choose("off"),
    acknowledgeBlocked: () => choose("on_told"),
    show({ notification, arrival }: NotificationDelivered) {
      inTurn(async (registration) => {
        const { notification_id, section } = notification;
        if (section === "settled") {
          await close(registration, tagOf(notification_id));
        } else if (state() === "on" && !browser?.isInView()) {
          // Not every browser knows `renotify`: a new one always alerts.
          await close(registration, tagOf(notification_id));
          await draw(registration, notification, {
            isSilent: arrival === "silent",
            alertsAgain: true,
          });
        }
      });
    },
    update(notification) {
      inTurn(async (registration) => {
        const tag = tagOf(notification.notification_id);
        // As on the phone: a ring that was snoozed is delivered again later.
        const isSnoozedRing =
          notification.timer_ring && notification.snoozed_until;
        if (notification.section === "settled" || isSnoozedRing) {
          await close(registration, tag);
          return;
        }
        const shown = await registration.getNotifications({ tag });
        const isOld = shown.some(
          (one) =>
            one.title !== titleOf(notification) ||
            one.body !== notification.body,
        );
        if (!isOld) return;
        await draw(registration, notification, {
          isSilent: true,
          alertsAgain: false,
        });
      });
    },
    takeDown(notificationId) {
      inTurn((registration) => close(registration, tagOf(notificationId)));
    },
    async takeDownAll() {
      isOver = true;
      chosen.keep(undefined);
      noteTakeDown();
      changed();
      await queue;
      await closeAll();
    },
  };
}
