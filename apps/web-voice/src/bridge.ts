import type { Bridge } from "@heem/bridge";
import type { SavedCopyOpenFailure } from "@heem/bridge/saved-copy-worker";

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
 * The bridge to the server. The dev server and the tests (`import.meta.env.DEV`)
 * replay a recorded conversation. The built page talks to its own server: the
 * core built for the browser runs in a worker and keeps the saved copy in this
 * browser. Vite drops the branch that is not used, so a build holds no mock and
 * a dev run needs no wasm bundle.
 *
 * Rejects, or calls `onBroken` later, when the core cannot run. When that is
 * because the saved copy cannot be opened, `onOpenFailed` says why. Only loading
 * the page again starts a new core.
 */
export async function openBridge(
  onBroken: () => void,
  onOpenFailed: (failure: SavedCopyOpenFailure) => void,
): Promise<Bridge> {
  if (import.meta.env.DEV) {
    const { createMockBridge } = await import("@heem/bridge/mock");
    const bridge = createMockBridge();
    bridge.play();
    return bridge;
  }
  const { createSavedCopyBridge } = await import(
    "@heem/bridge/saved-copy-worker"
  );
  // Not a literal `new URL(...)`: Vite would bundle the worker, and its wasm
  // module is only there once the core is built. `vite.worker.config.ts` puts
  // the worker where this path points.
  const workerPath = `${import.meta.env.BASE_URL}heem-bridge-worker.js`;
  const worker = new Worker(/* @vite-ignore */ workerPath, { type: "module" });
  worker.addEventListener("error", onBroken);
  worker.addEventListener("messageerror", onBroken);
  return createSavedCopyBridge(
    worker,
    {
      databaseName: DATABASE_NAME,
      capabilities: { screen: true, text_input: true },
    },
    onOpenFailed,
  );
}
