// The service worker of the web app, for `/app/` only. It keeps the whole page in
// the browser and opens it from there, and answers a touch on a notification.
// `vite.service-worker.config.ts` builds it into one script, after the page.
import { PLACE_LOCK_NAME } from "../placeLock";
import { keptPathOf } from "./keptAddresses";
import {
  type KeptPageAnswer,
  keptPageQuestionOf,
  messageTypeOf,
  TAKE_OVER,
} from "./keptPageMessages";
import { type AskingTab, createPageCache, type PageBuild } from "./pageCache";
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
type Fetched = Extendable &
  AskingTab & {
    request: Request;
    respondWith(answer: Promise<Response>): void;
  };
type Told = Extendable & { data: unknown; ports: readonly MessagePort[] };
const worker = self as unknown as {
  skipWaiting(): Promise<void>;
  registration: Pick<
    ServiceWorkerRegistration,
    "scope" | "installing" | "waiting" | "active"
  >;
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
  addEventListener(type: "fetch", listener: (event: Fetched) => void): void;
  addEventListener(type: "message", listener: (event: Told) => void): void;
};

/** What this worker keeps. `vite.service-worker.config.ts` fills it in. */
declare const __PAGE_BUILD__: PageBuild;
const build = __PAGE_BUILD__;
const { scope } = worker.registration;
const page = createPageCache(build, scope, {
  caches: self.caches,
  fetch: (...asked) => self.fetch(...asked),
});

async function install() {
  // After a step back the server has an older page. Without a worker that runs,
  // a newer page is only left behind, and keeps nobody out.
  if (worker.registration.active && (await page.isOlderThanActive())) {
    throw new Error(`${build.version} is older than the page in use here`);
  }
  await page.store();
}

/** It never skips the waiting: a tab that is open goes on with its own page. */
worker.addEventListener("install", (event) => event.waitUntil(install()));

async function activate() {
  await page.noteActive().catch(() => {
    // The older note stays. Its page goes, and then it keeps nobody out.
  });
  // The next one clears up, when it is on its way: its page is one of these.
  const { installing, waiting } = worker.registration;
  if (!installing && !waiting) await page.deleteOthers();
  await worker.clients.claim();
}

worker.addEventListener("activate", (event) => event.waitUntil(activate()));

worker.addEventListener("fetch", (event) => {
  const { request } = event;
  if (request.method !== "GET") return;
  const path = keptPathOf(request.url, scope, page.isListed);
  // Not answered at all: the browser goes to the network by itself.
  if (path === undefined) return;
  event.respondWith(
    page.answer(request, path, event, (work) => event.waitUntil(work)),
  );
});

/** Answers at once, and again once it fetched what was missing, or could not. */
async function tellOfPage(port: MessagePort, mayRepair: boolean) {
  const { version, buildId } = build;
  const tell = (isWhole: boolean) => {
    const answer: KeptPageAnswer = { version, buildId, isWhole };
    port.postMessage(answer);
  };
  const isWhole = await page.isWhole();
  tell(isWhole);
  if (isWhole || !mayRepair) return;
  tell(
    await page.repair().then(
      () => true,
      () => false,
    ),
  );
}

worker.addEventListener("message", (event) => {
  const question = keptPageQuestionOf(event.data);
  const [port] = event.ports;
  if (messageTypeOf(event.data) === TAKE_OVER) {
    event.waitUntil(worker.skipWaiting());
  } else if (question && port) {
    // Without home it stays as it is, and a later page asks again.
    event.waitUntil(tellOfPage(port, question.mayRepair).catch(() => {}));
  }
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
