// The page's side of the service worker, which keeps the whole page in the
// browser. Everything of it is quiet: a browser without a service worker, or
// without a certificate that it trusts, gets each page from home.
import {
  ACTIVE_PAGE_CACHE,
  askKeptPage,
  type KeptPageAnswer,
  PAGE_CACHE_PREFIX,
  TAKE_OVER,
} from "../serviceWorker/keptPageMessages";
import { SERVICE_WORKER_FILE } from "../serviceWorker/shownNotification";
import { isOlderVersion, isVersion } from "../serviceWorker/versionOrder";

export type KeptPageState = {
  /** The page opens without home. */
  isWhole: boolean;
  /**
   * The version of a page that is stored and waits for `loadNewest`. Not one that
   * is newer than home, as far as home said.
   */
  newerVersion?: string;
};

/** What of the browser this needs. */
export type KeepingBrowser = {
  workers: Pick<
    ServiceWorkerContainer,
    "controller" | "register" | "getRegistration" | "addEventListener"
  >;
  caches: Pick<CacheStorage, "keys" | "delete">;
  fetch: typeof fetch;
};

/** How long home may take to answer one question. */
export const FIND_WAIT_MS = 5000;
/** The longest that `loadNewest` takes until the page is loaded anew. */
export const LOAD_WAIT_MS = 30_000;
/** How long a worker may take to say what it keeps. */
const ASK_WAIT_MS = 2000;

const WORKER_PATH = `${import.meta.env.BASE_URL}${SERVICE_WORKER_FILE}`;
/** Home answers it itself, `{"server_version": "..."}`: it is never kept. */
const VERSION_PATH = `${import.meta.env.BASE_URL}version.json`;

/** None where the browser cannot keep a page. */
function thisBrowser(): KeepingBrowser | undefined {
  // The dev server has no service worker.
  if (import.meta.env.DEV) return undefined;
  try {
    const { serviceWorker } = navigator;
    if (!serviceWorker || !window.caches) return undefined;
    return {
      workers: serviceWorker,
      caches: window.caches,
      fetch: (...asked) => window.fetch(...asked),
    };
  } catch {
    return undefined;
  }
}

/** What it gives, or nothing when it takes longer than this or fails. */
async function within<T>(ms: number, work: Promise<T>): Promise<T | undefined> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const given = await Promise.race([
    work.catch(() => undefined),
    new Promise<undefined>((resolve) => {
      timer = setTimeout(() => resolve(undefined), ms);
    }),
  ]);
  clearTimeout(timer);
  return given;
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

const ask = (
  worker: ServiceWorker,
  mayRepair: boolean,
  onAnswer: (answer: KeptPageAnswer) => void,
) => {
  const { port1, port2 } = new MessageChannel();
  port1.onmessage = ({ data }: MessageEvent<KeptPageAnswer>) => {
    onAnswer(data);
    if (data.isWhole) port1.close();
  };
  worker.postMessage(askKeptPage(mayRepair), [port2]);
};

const answerOf = (worker: ServiceWorker | null) =>
  worker
    ? within(
        ASK_WAIT_MS,
        new Promise<KeptPageAnswer>((resolve) => ask(worker, false, resolve)),
      )
    : undefined;

export type KeptPage = ReturnType<typeof createKeptPage>;

export function createKeptPage(
  browser: KeepingBrowser | undefined = thisBrowser(),
  reload: () => void = () => window.location.reload(),
) {
  let state: KeptPageState = { isWhole: false };
  const listeners = new Set<() => void>();
  let registration: ServiceWorkerRegistration | undefined;
  let started: Promise<void> | undefined;
  let registering: Promise<void> | undefined;
  let mayKeep = false;
  let isForgotten = false;
  // Another worker took over, and the page loads anew for it.
  let isReplaced = false;
  /** What home said last. */
  let homeVersion: string | undefined;
  // A worker came in and could not store its page, or was refused.
  let failure: { homeVersion: string | undefined } | undefined;
  // Once in the life of a page: what cannot be stored would be fetched each time.
  let mayRepair = true;
  let setRunning: (running: ServiceWorkerRegistration) => void = () => {};
  let setNeverRunning: (why: unknown) => void = () => {};
  const running = new Promise<ServiceWorkerRegistration>((resolve, reject) => {
    setRunning = resolve;
    setNeverRunning = reject;
  });
  running.catch(() => {});
  if (!browser) setNeverRunning(new Error("no service worker here"));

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

  const hasWorker = () =>
    Boolean(
      registration?.installing || registration?.waiting || registration?.active,
    );

  /** Looks which workers there are, and asks each what it keeps. */
  const look = async (isHomeInReach = false) => {
    if (!registration || isForgotten) return;
    const now = registration;
    const { active, waiting } = now;
    if (active) {
      setRunning(now);
      const repairs = isHomeInReach && mayRepair;
      ask(active, repairs, ({ isWhole }) => {
        if (repairs && !isWhole) mayRepair = false;
        if (now.active === active && !isForgotten) become({ isWhole });
      });
    } else become({ isWhole: false });
    const [ours, next] = await Promise.all([
      answerOf(active),
      answerOf(waiting),
    ]);
    if (now.waiting !== waiting || now.active !== active || isForgotten) return;
    // After a step back the page in use may wait too, in the place of a newer one.
    const isNewer =
      next?.isWhole &&
      next.buildId !== ours?.buildId &&
      !(ours && isOlderVersion(next.version, ours.version)) &&
      !(homeVersion && isOlderVersion(homeVersion, next.version));
    become({ newerVersion: isNewer ? next.version : undefined });
  };
  const lookAtWorkers = () => void look();

  const follow = () => {
    const { installing, waiting } = registration ?? {};
    waiting?.addEventListener("statechange", lookAtWorkers);
    if (!installing) return;
    installing.addEventListener("statechange", lookAtWorkers);
    const askedAt = homeVersion;
    void reaches(installing, ["installed", "redundant"]).then(() => {
      if (installing.state === "redundant") failure = { homeVersion: askedAt };
    });
  };

  const takeUp = (found: ServiceWorkerRegistration) => {
    registration = found;
    found.addEventListener("updatefound", follow);
    follow();
    void look();
  };

  /** Makes one where there is none. The browser drops one whose worker failed. */
  const register = async () => {
    await started;
    if (!browser || !mayKeep || isForgotten || hasWorker()) return;
    registering ??= browser.workers
      .register(WORKER_PATH, { updateViaCache: "none" })
      .then(takeUp)
      .catch(setNeverRunning)
      .finally(() => {
        registering = undefined;
      });
    await registering;
  };

  /** Nothing when it did not answer, or in no way that can be read. */
  const askHome = async () => {
    const answer = await within(
      FIND_WAIT_MS,
      (async () => {
        const response = await browser?.fetch(VERSION_PATH, {
          cache: "no-store",
          signal: AbortSignal.timeout(FIND_WAIT_MS),
        });
        return response?.ok ? await response.json() : undefined;
      })(),
    );
    const version = (answer as { server_version?: unknown } | null | undefined)
      ?.server_version;
    if (!isVersion(version)) return undefined;
    homeVersion = version;
    return version;
  };

  const forget = async () => {
    if (!browser || isForgotten) return;
    isForgotten = true;
    become({ isWhole: false, newerVersion: undefined });
    try {
      await started;
      await registering;
      await registration?.unregister();
      for (const name of await browser.caches.keys()) {
        if (name.startsWith(PAGE_CACHE_PREFIX) || name === ACTIVE_PAGE_CACHE) {
          await browser.caches.delete(name);
        }
      }
    } catch {
      // The next page finds what is left, and looks at it again.
    }
  };

  /**
   * Home sends this address on to the household's, so no worker can come from it
   * any more. Only an answer of home says so, never that it is away.
   */
  const isSentOn = async () => {
    const answer = await within(
      FIND_WAIT_MS,
      (async () =>
        browser?.fetch(WORKER_PATH, {
          cache: "no-store",
          redirect: "manual",
          signal: AbortSignal.timeout(FIND_WAIT_MS),
        }))(),
    );
    return answer?.type === "opaqueredirect";
  };

  /** Asks home for a newer worker. It comes in after this. */
  const update = async () => {
    try {
      await registration?.update();
    } catch {
      if (await isSentOn()) await forget();
    }
  };

  /** Lets this worker take over. Gives whether it did. */
  const letTakeOver = async (
    next: ServiceWorker,
    home: string | undefined,
    isOver: () => boolean,
  ) => {
    await reaches(next, ["installed", "redundant"]);
    if (next.state !== "installed") return false;
    const [ours, theirs] = await Promise.all([
      answerOf(registration?.active ?? null),
      answerOf(next),
    ]);
    if (!theirs?.isWhole || theirs.buildId === ours?.buildId) return false;
    // It was stored before home took a step back.
    if (home && isOlderVersion(home, theirs.version)) return false;
    if (isOver()) return false;
    next.postMessage({ type: TAKE_OVER });
    await reaches(next, ["activated", "redundant"]);
    // TypeScript does not know that it changed.
    return (next.state as ServiceWorkerState) === "activated";
  };

  /** Makes the next load give the page that home has, as far as it can. */
  const prepareNewest = async (isBroken: boolean, isOver: () => boolean) => {
    if (!registration || isForgotten) return;
    failure = undefined;
    const [home] = await Promise.all([
      askHome(),
      within(FIND_WAIT_MS, update()),
    ]);
    if (isOver() || isForgotten) return;
    const { installing, waiting, active } = registration;
    const ours = await answerOf(active);
    // The one that comes in may be refused.
    for (const next of [installing, waiting]) {
      if (next && (await letTakeOver(next, home, isOver))) return;
    }
    // Asked again: it may have failed since home went away.
    const homeNow = await askHome();
    if (isOver() || homeNow === undefined) return;
    const isStuck =
      failure !== undefined &&
      ours !== undefined &&
      !isOlderVersion(homeNow, ours.version);
    if (isBroken || isStuck) await forget();
  };

  return {
    get: () => state,
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },

    /**
     * Call it once, as the page starts. It takes up the worker that is here
     * already, and makes none: see `keep`.
     */
    start() {
      if (!browser || started) return;
      const { workers } = browser;
      let hadWorker = Boolean(workers.controller);
      workers.addEventListener("controllerchange", () => {
        // The first worker keeps the page that is open here: nothing changes.
        if (hadWorker) {
          isReplaced = true;
          reload();
        }
        hadWorker = true;
      });
      started = workers.getRegistration().then(
        (found) => {
          if (!found) return;
          // A page that was loaded past the worker has no controller.
          if (found.active?.state === "activated") hadWorker = true;
          takeUp(found);
        },
        () => {},
      );
    },

    /**
     * Keep the page from here on. Only once the server's first set-up is known to
     * be finished: before that home may still send the page on to another
     * address, and a kept page would never ask.
     */
    keep() {
      if (mayKeep || !started) return;
      mayKeep = true;
      void register();
    },

    /**
     * The registration, once a worker runs. Rejects where there can be none, such
     * as with a certificate that the browser does not trust.
     */
    whenRunning: () => running,

    /** Home is in reach: fetch its page, if it is a newer one or missing here. */
    async lookForNewer() {
      if (!browser || !started || isForgotten) return;
      await started;
      await askHome();
      // One that failed would be fetched whole again, and fail again.
      const isWorthIt = !failure || failure.homeVersion !== homeVersion;
      if (isWorthIt) {
        if (hasWorker()) await update();
        else await register();
      }
      await look(true);
    },

    /**
     * Load the page anew, as the newest that home has. A plain reload gives the
     * kept page again. `isBroken`: the kept page does not work, so home's is
     * better, also when it is older.
     */
    async loadNewest({ isBroken = false }: { isBroken?: boolean } = {}) {
      isReplaced = false;
      let isLate = false;
      if (browser) {
        await within(
          LOAD_WAIT_MS,
          prepareNewest(isBroken, () => isLate),
        );
      }
      isLate = true;
      if (!isReplaced) reload();
    },

    /** The next page comes from home, and this one keeps nothing any more. */
    forget,
  };
}
