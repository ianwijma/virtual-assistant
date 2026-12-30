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
/** How often a page tries to store what one home has. */
export const TRIES_LIMIT = 3;
/** How long a worker may take to say what it keeps. */
const ASK_WAIT_MS = 2000;
/** After this a repair counts as over, also when its worker never said so. */
const REPAIR_WAIT_MS = 60_000;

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
  // The newer page was let in. Until the page loads anew it is still offered: the
  // browser may ask about words that were typed just then, and the person stays.
  let isLetIn = false;
  // The files of this page go: nothing keeps it from loading anew.
  let mustLoad = false;
  /** What home said last. */
  let homeVersion: string | undefined;
  // How often a page of this home could not be stored, or was refused. A lost
  // connection may be over. What cannot be stored is fetched whole each time.
  let failures = { homeVersion, times: 0 };
  let repairs = 0;
  // Until it is over, more questions join the same repair.
  let endRepair: (() => void) | undefined;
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

  const beginRepair = () => {
    repairs++;
    const over = new Promise<void>((resolve) => {
      endRepair = resolve;
    });
    void within(REPAIR_WAIT_MS, over).then(() => {
      endRepair = undefined;
    });
  };

  /** Looks which workers there are, and asks each what it keeps. */
  const look = async (isHomeInReach = false) => {
    if (!registration || isForgotten) return;
    const now = registration;
    const { active, waiting } = now;
    if (active) {
      setRunning(now);
      const mayRepair = isHomeInReach && !endRepair && repairs < TRIES_LIMIT;
      let answers = 0;
      ask(active, mayRepair, ({ isWhole }) => {
        answers++;
        if (mayRepair && answers === 1 && !isWhole && !endRepair) beginRepair();
        if (mayRepair && answers === 2) endRepair?.();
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
    const stays = isLetIn ? state.newerVersion : undefined;
    become({ newerVersion: isNewer ? next.version : stays });
  };
  const lookAtWorkers = () => void look();

  const follow = () => {
    const { installing, waiting } = registration ?? {};
    waiting?.addEventListener("statechange", lookAtWorkers);
    if (!installing) return;
    installing.addEventListener("statechange", lookAtWorkers);
    const askedAt = homeVersion;
    void reaches(installing, ["installed", "redundant"]).then(() => {
      if (installing.state !== "redundant") return;
      const before = failures.homeVersion === askedAt ? failures.times : 0;
      failures = { homeVersion: askedAt, times: before + 1 };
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

  /** What `read` makes of home's answer. Nothing without one in time. */
  const fetchFromHome = async <T>(
    path: string,
    options: RequestInit,
    read: (response: Response) => Promise<T>,
  ) => {
    if (!browser) return undefined;
    const { fetch: get } = browser;
    const stop = new AbortController();
    const { signal } = stop;
    const given = await within(
      FIND_WAIT_MS,
      get(path, { cache: "no-store", ...options, signal }).then(read),
    );
    stop.abort();
    return given;
  };

  /** Nothing when it did not answer, or in no way that can be read. */
  const askHome = async () => {
    const answer = await fetchFromHome(VERSION_PATH, {}, async (response) =>
      response.ok ? await response.json() : undefined,
    );
    const version = (answer as { server_version?: unknown } | null | undefined)
      ?.server_version;
    if (!isVersion(version)) return undefined;
    homeVersion = version;
    return version;
  };

  const deleteAll = async (caches: KeepingBrowser["caches"]) => {
    await started;
    await registering;
    await registration?.unregister();
    for (const name of await caches.keys()) {
      if (name.startsWith(PAGE_CACHE_PREFIX) || name === ACTIVE_PAGE_CACHE) {
        await caches.delete(name);
      }
    }
  };

  /** It never rejects, and never hangs. The next page looks at what is left. */
  const forget = async () => {
    if (!browser || isForgotten) return;
    isForgotten = true;
    become({ isWhole: false, newerVersion: undefined });
    await within(FIND_WAIT_MS, deleteAll(browser.caches));
  };

  /**
   * Home sends this address on to the household's, so no worker can come from it
   * any more. Only an answer of home says so, never that it is away.
   */
  const isSentOn = () =>
    fetchFromHome(
      WORKER_PATH,
      { redirect: "manual" },
      async ({ type }) => type === "opaqueredirect",
    );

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
    // The new worker deletes the files of this page: from here on it loads anew.
    mustLoad = true;
    isLetIn = true;
    next.postMessage({ type: TAKE_OVER });
    await reaches(next, ["activated", "redundant"]);
    // TypeScript does not know that it changed.
    isLetIn = (next.state as ServiceWorkerState) === "activated";
    return isLetIn;
  };

  /** Makes the next load give the page that home has, as far as it can. */
  const prepareNewest = async (isBroken: boolean, isOver: () => boolean) => {
    if (!registration || isForgotten) return;
    const failuresBefore = failures;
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
      failures !== failuresBefore &&
      ours !== undefined &&
      !isOlderVersion(homeNow, ours.version);
    if (!isBroken && !isStuck) return;
    mustLoad = true;
    await forget();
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

    /**
     * Fetch home's page, if it is a newer one or missing here. Nothing happens
     * while home does not say its version.
     */
    async lookForNewer() {
      if (!browser || !started || isForgotten) return;
      await started;
      const home = await askHome();
      if (home === undefined) return;
      if (failures.homeVersion !== home || failures.times < TRIES_LIMIT) {
        if (hasWorker()) await update();
        else await register();
      }
      await look(true);
    },

    /**
     * Load the page anew, as the newest that home has. A plain reload gives the
     * kept page again. `isBroken`: the kept page does not work, so home's is
     * better, also when it is older. `mayLoad` is asked right before the newer page
     * takes over, or before a load without one: when not, this comes back and the
     * page stays. After a take-over nothing is asked any more.
     */
    async loadNewest({
      isBroken = false,
      mayLoad = () => true,
    }: {
      isBroken?: boolean;
      mayLoad?: () => boolean;
    } = {}) {
      isReplaced = false;
      mustLoad = false;
      let isLate = false;
      if (browser) {
        await within(
          LOAD_WAIT_MS,
          prepareNewest(isBroken, () => isLate || !mayLoad()),
        );
      }
      isLate = true;
      if (!isReplaced && (mustLoad || mayLoad())) reload();
    },

    /** The next page comes from home, and this one keeps nothing any more. */
    forget,
  };
}
