import type { Bridge } from "@heem/bridge";
import {
  clearSavedCopy,
  createSavedCopyBridge,
  type OwnRemovalAnswer,
  type SavedCopyOpenFailure,
} from "@heem/bridge/saved-copy-worker";
import { capabilities } from "./browserPlatform/capabilities";

/**
 * The database in this browser that holds the web app's saved copy. The admin
 * panel shares the address, so it must never use this name.
 */
const DATABASE_NAME = "heem.web-app";

/**
 * The Web Lock of the tab that has the web app. The browser keeps locks per
 * address, so the web app at another address has its own.
 */
export const PLACE_LOCK_NAME = "heem.web-app";

/**
 * What the core tells beside its messages. All but `onOwnRemoval` end it: the
 * bridge then says nothing more, and only loading the page anew starts another
 * core.
 */
export interface CoreEvents {
  /** The core cannot run. */
  onBroken: () => void;
  /** The saved copy cannot be opened. */
  onOpenFailed: (failure: SavedCopyOpenFailure) => void;
  /** Another person took over this browser, and that is stored. */
  onStartAgain: () => void;
  /** The same, but it is not stored: they sign in again. */
  onStartAgainFailed: () => void;
  /** What home answered to this device's own removal. */
  onOwnRemoval: (answer: OwnRemovalAnswer) => void;
}

// Not a literal `new URL(...)`: Vite would bundle the worker, and its wasm
// module is only there once the core is built. `vite.worker.config.ts` puts the
// worker where this path points.
const WORKER_PATH = `${import.meta.env.BASE_URL}heem-bridge-worker.js`;

const newWorker = (path = WORKER_PATH) =>
  new Worker(/* @vite-ignore */ path, { type: "module" });

/**
 * The worker's script, once it is in. The server lets no browser store it, so
 * without home no new worker would start, and a reset has to work there too.
 */
let keptWorkerScript: Blob | undefined;
let isFetchingScript = false;
let isAskedMeanwhile = false;
/** A fetch that hangs must not stand in the way of the next one. */
const SCRIPT_WAIT_MS = 60_000;

/**
 * Called when the core starts, and at each welcome of home. A welcome during a
 * fetch that then fails is worth another one.
 */
export async function keepWorkerScript() {
  if (import.meta.env.DEV || keptWorkerScript) return;
  if (isFetchingScript) {
    isAskedMeanwhile = true;
    return;
  }
  isFetchingScript = true;
  do {
    isAskedMeanwhile = false;
    await fetchWorkerScript();
  } while (!keptWorkerScript && isAskedMeanwhile);
  isFetchingScript = false;
}

/** Tries it once, and never rejects. */
async function fetchWorkerScript() {
  try {
    const signal = AbortSignal.timeout(SCRIPT_WAIT_MS);
    const response = await fetch(WORKER_PATH, { signal });
    if (!response.ok) return;
    // A worker runs only what says that it is JavaScript.
    keptWorkerScript = new Blob([await response.blob()], {
      type: "text/javascript",
    });
  } catch (error) {
    console.warn("web app: the worker's script is not kept", error);
  }
}

/**
 * The bridge to the server. The dev server has a stand-in for both. The built
 * page talks to its own server: the core built for the browser runs in a worker
 * and keeps the saved copy in this browser. Vite drops the branch that is not
 * used, so a build holds no stand-in and a dev run needs no wasm bundle.
 *
 * Rejects when the core cannot run.
 */
export async function openBridge(events: CoreEvents): Promise<Bridge> {
  if (import.meta.env.DEV) {
    const { openFakeCore } = await import("./fakeCore");
    const state = new URLSearchParams(window.location.search).get("state");
    return openFakeCore(state ?? "", events);
  }
  const worker = newWorker();
  worker.addEventListener("error", events.onBroken);
  worker.addEventListener("messageerror", events.onBroken);
  void keepWorkerScript();
  return createSavedCopyBridge(
    worker,
    { databaseName: DATABASE_NAME, capabilities },
    events.onOpenFailed,
    events,
  );
}

/**
 * Clear the saved copy of this browser, once the bridge is closed. Rejects with
 * a `SavedCopyClearFailure` when the browser did not. The stand-in has no copy.
 */
export async function clearCopy(): Promise<void> {
  if (import.meta.env.DEV) return;
  const keptPath = keptWorkerScript && URL.createObjectURL(keptWorkerScript);
  try {
    await clearSavedCopy(newWorker(keptPath), DATABASE_NAME);
  } finally {
    if (keptPath) URL.revokeObjectURL(keptPath);
  }
}
