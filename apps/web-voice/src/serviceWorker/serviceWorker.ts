// The service worker of the web app, for `/app/` only. It answers a touch on a
// notification. `vite.service-worker.config.ts` builds it into one script.
import { PLACE_LOCK_NAME } from "../placeLock";
import {
  notificationIdOf,
  TAPPED_PARAMETER,
  tappedMessage,
} from "./shownNotification";

// TypeScript's types of a worker do not go together with those of a page.
type Extendable = { waitUntil(work: Promise<unknown>): void };
type Tab = {
  id: string;
  url: string;
  focus(): Promise<unknown>;
  postMessage(message: unknown): void;
};
type Clicked = Extendable & {
  notification: { data: unknown; close(): void };
};
const worker = self as unknown as {
  skipWaiting(): Promise<void>;
  registration: { scope: string };
  clients: {
    claim(): Promise<void>;
    matchAll(options: {
      type: "window";
      includeUncontrolled: boolean;
    }): Promise<Tab[]>;
    openWindow(url: string): Promise<unknown>;
  };
  addEventListener(
    type: "install" | "activate",
    listener: (event: Extendable) => void,
  ): void;
  addEventListener(
    type: "notificationclick",
    listener: (event: Clicked) => void,
  ): void;
};

worker.addEventListener("install", (event) => {
  event.waitUntil(worker.skipWaiting());
});

worker.addEventListener("activate", (event) => {
  event.waitUntil(worker.clients.claim());
});

/** The page that holds the lock of the web app. */
async function idOfTabWithPlace(): Promise<string | undefined> {
  try {
    const { held = [] } = await navigator.locks.query();
    return held.find((lock) => lock.name === PLACE_LOCK_NAME)?.clientId;
  } catch {
    return undefined;
  }
}

async function openTapped(notificationId: string) {
  const { scope } = worker.registration;
  // The page that measures the figure is no app, and opens no notification.
  const measuringPage = `${scope}measure-figure.html`;
  // The admin panel has the same address, outside the scope.
  const tabs = (
    await worker.clients.matchAll({
      type: "window",
      includeUncontrolled: true,
    })
  ).filter(
    ({ url }) => url.startsWith(scope) && !url.startsWith(measuringPage),
  );
  const placeId = await idOfTabWithPlace();
  const tab = tabs.find(({ id }) => id === placeId) ?? tabs[0];
  if (!tab) {
    const query = new URLSearchParams({ [TAPPED_PARAMETER]: notificationId });
    await worker.clients.openWindow(`${scope}?${query}`);
    return;
  }
  tab.postMessage(tappedMessage(notificationId));
  await tab.focus();
}

worker.addEventListener("notificationclick", (event) => {
  event.notification.close();
  const notificationId = notificationIdOf(event.notification.data);
  if (notificationId !== undefined) {
    event.waitUntil(openTapped(notificationId));
  }
});
