// The page's side of the service worker, which keeps the whole page in the
// browser. Everything of it is quiet: a browser without a service worker, or
// without a certificate that it trusts, gets each page from home.
import {
  ASK_KEPT_PAGE,
  type KeptPageAnswer,
  PAGE_CACHE_PREFIX,
  TAKE_OVER,
} from "../serviceWorker/keptPageMessages";
import { SERVICE_WORKER_FILE } from "../serviceWorker/shownNotification";

export type KeptPageState = {
  /** The page opens without home. */
  isWhole: boolean;
  /** The version of a page that is stored and waits for `loadNewest`. */
  newerVersion?: string;
};

/** What of the browser this needs. */
export type KeepingBrowser = {
  workers: Pick<
    ServiceWorkerContainer,
    "controller" | "register" | "addEventListener"
  >;
  caches: Pick<CacheStorage, "keys" | "delete">;
};

/** How long home may take to say whether it has a newer page. */
export const FIND_WAIT_MS = 5000;
/** How long the newer page may take to come in, and then to take over. */
export const STORE_WAIT_MS = 30_000;

/** None where the browser cannot keep a page. */
function thisBrowser(): KeepingBrowser | undefined {
  // The dev server has no service worker.
  if (import.meta.env.DEV) return undefined;
  try {
    const { serviceWorker } = navigator;
    return serviceWorker && window.caches
      ? { workers: serviceWorker, caches: window.caches }
      : undefined;
  } catch {
    return undefined;
  }
}

/** Waits for it, but no longer than this. It never rejects. */
async function within(ms: number, work: Promise<unknown>) {
  let timer: ReturnType<typeof setTimeout> | undefined;
  await Promise.race([
    work.catch(() => {}),
    new Promise<void>((resolve) => {
      timer = setTimeout(resolve, ms);
    }),
  ]);
  clearTimeout(timer);
}

/** Once the worker is in one of these states. */
const reaches = (worker: ServiceWorker, states: ServiceWorkerState[]) =>
  new Promise<void>((resolve) => {
    const look = () => {
      if (!states.includes(worker.state)) return;
      worker.removeEventListener("statechange", look);
      resolve();
    };
    worker.addEventListener("statechange", look);
    look();
  });

export type KeptPage = ReturnType<typeof createKeptPage>;

export function createKeptPage(
  browser: KeepingBrowser | undefined = thisBrowser(),
  reload: () => void = () => window.location.reload(),
) {
  let state: KeptPageState = { isWhole: false };
  const listeners = new Set<() => void>();
  let registration: ServiceWorkerRegistration | undefined;
  let started: Promise<void> | undefined;
  let isForgotten = false;
  // Another worker took over, and the page loads anew for it.
  let isReplaced = false;
  // The newer page was let in. Until the page loads anew it is still offered: the
  // browser may ask about words that are not saved, and the person stays.
  let isLetIn = false;
  let setRunning: (running: ServiceWorkerRegistration) => void = () => {};
  const running = new Promise<ServiceWorkerRegistration>((resolve) => {
    setRunning = resolve;
  });

  const become = (changed: Partial<KeptPageState>) => {
    const next = { ...state, ...changed };
    if (
      next.isWhole === state.isWhole &&
      next.newerVersion === state.newerVersion
    ) {
      return;
    }
    state = next;
    for (const listener of listeners) listener();
  };

  const ask = (
    worker: ServiceWorker,
    onAnswer: (answer: KeptPageAnswer) => void,
  ) => {
    const { port1, port2 } = new MessageChannel();
    port1.onmessage = ({ data }: MessageEvent<KeptPageAnswer>) => {
      onAnswer(data);
      if (data.isWhole) port1.close();
    };
    worker.postMessage({ type: ASK_KEPT_PAGE }, [port2]);
  };

  /** Looks which workers there are, and asks each what it keeps. */
  const look = () => {
    if (!registration || isForgotten) return;
    const now = registration;
    const { active, waiting } = now;
    if (active) {
      setRunning(now);
      ask(active, ({ isWhole }) => {
        if (now.active === active && !isForgotten) become({ isWhole });
      });
    } else become({ isWhole: false });
    if (waiting) {
      ask(waiting, ({ isWhole, version }) => {
        if (now.waiting !== waiting || isForgotten) return;
        become({ newerVersion: isWhole ? version : undefined });
      });
    } else if (!isLetIn) become({ newerVersion: undefined });
  };
  const follow = () => {
    const { installing, waiting } = registration ?? {};
    installing?.addEventListener("statechange", look);
    waiting?.addEventListener("statechange", look);
  };

  const register = async (workers: KeepingBrowser["workers"]) => {
    const path = `${import.meta.env.BASE_URL}${SERVICE_WORKER_FILE}`;
    registration = await workers.register(path, { updateViaCache: "none" });
    registration.addEventListener("updatefound", follow);
    follow();
    look();
  };

  const start = () => {
    if (!browser || started) return;
    const { workers } = browser;
    let isControlled = Boolean(workers.controller);
    workers.addEventListener("controllerchange", () => {
      // The first worker keeps the page that is open here: nothing changes.
      if (isControlled) {
        isReplaced = true;
        reload();
      }
      isControlled = true;
    });
    started = register(workers);
    started.catch(() => {});
  };

  /** Lets a newer page take over. Gives whether this one did. */
  const letTakeOver = async (next: ServiceWorker) => {
    await within(STORE_WAIT_MS, reaches(next, ["installed", "redundant"]));
    if (next.state !== "installed") return false;
    isLetIn = true;
    next.postMessage({ type: TAKE_OVER });
    await within(STORE_WAIT_MS, reaches(next, ["activated", "redundant"]));
    return true;
  };

  return {
    get: () => state,
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },

    /** Call it once, as the page starts. */
    start,

    /**
     * The registration, once a worker runs. Rejects where there can be none, such
     * as with a certificate that the browser does not trust.
     */
    async whenRunning() {
      start();
      if (!started) throw new Error("this browser has no service worker");
      await started;
      return running;
    },

    /** Home is in reach: fetch its page, if it is a newer one or missing here. */
    async lookForNewer() {
      if (!browser || !started || isForgotten) return;
      await started.catch(() => {});
      try {
        const { installing, waiting, active } = registration ?? {};
        // The browser drops a registration whose first worker failed.
        if (!installing && !waiting && !active) await register(browser.workers);
        else await registration?.update();
      } catch {
        // The next welcome tries again.
      }
      look();
    },

    /**
     * Load the page anew, as the newest that home has. A plain reload gives the
     * kept page again.
     */
    async loadNewest() {
      isReplaced = false;
      if (registration && !isForgotten) {
        await within(FIND_WAIT_MS, registration.update());
        const { installing, waiting } = registration;
        // The one that comes in may be older, and refused.
        for (const next of [installing, waiting]) {
          if (next && (await letTakeOver(next))) break;
        }
      }
      if (!isReplaced) reload();
    },

    /** The next page comes from home, and this one keeps nothing any more. */
    async forget() {
      if (!browser || isForgotten) return;
      isForgotten = true;
      become({ isWhole: false, newerVersion: undefined });
      try {
        await started;
        await registration?.unregister();
        for (const name of await browser.caches.keys()) {
          if (name.startsWith(PAGE_CACHE_PREFIX)) {
            await browser.caches.delete(name);
          }
        }
      } catch {
        // Then there is no worker either, or it finds its own page.
      }
    },
  };
}
