import type { Bridge } from "@heem/bridge";
import type { SavedCopyOpenFailure } from "@heem/bridge/saved-copy-worker";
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
 * What ends the core. The bridge says nothing more after any of these, and only
 * loading the page anew starts another core.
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
}

/** The worker of the core. */
function newWorker(): Worker {
  // Not a literal `new URL(...)`: Vite would bundle the worker, and its wasm
  // module is only there once the core is built. `vite.worker.config.ts` puts
  // the worker where this path points.
  const workerPath = `${import.meta.env.BASE_URL}heem-bridge-worker.js`;
  return new Worker(/* @vite-ignore */ workerPath, { type: "module" });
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
  const { createSavedCopyBridge } = await import(
    "@heem/bridge/saved-copy-worker"
  );
  const worker = newWorker();
  worker.addEventListener("error", events.onBroken);
  worker.addEventListener("messageerror", events.onBroken);
  return createSavedCopyBridge(
    worker,
    { databaseName: DATABASE_NAME, capabilities },
    events.onOpenFailed,
    events,
  );
}

/**
 * Clear the saved copy of this browser, once the bridge is closed. Rejects with
 * a `SavedCopyClearFailure` when the browser did not.
 */
export async function clearCopy(): Promise<void> {
  const { clearSavedCopy } = await import("@heem/bridge/saved-copy-worker");
  await clearSavedCopy(newWorker(), DATABASE_NAME);
}
