import type { Bridge } from "@heem/bridge";

/**
 * The bridge to the server. The dev server and the tests (`import.meta.env.DEV`)
 * replay a recorded conversation. The built page talks to its own server: the
 * core built for the browser runs in a worker. Vite drops the branch that is
 * not used, so a build holds no mock and a dev run needs no wasm bundle.
 *
 * Rejects, or calls `onBroken` later, when the core cannot run. Only loading the
 * page again starts a new one.
 */
export async function openBridge(onBroken: () => void): Promise<Bridge> {
  if (import.meta.env.DEV) {
    const { createMockBridge } = await import("@heem/bridge/mock");
    const bridge = createMockBridge();
    bridge.play();
    return bridge;
  }
  const { createWorkerBridge } = await import("@heem/bridge/worker");
  // Not a literal `new URL(...)`: Vite would bundle the worker, and its wasm
  // module is only there once the core is built. `vite.worker.config.ts` puts
  // the worker where this path points.
  const workerPath = `${import.meta.env.BASE_URL}heem-bridge-worker.js`;
  const worker = new Worker(/* @vite-ignore */ workerPath, { type: "module" });
  worker.addEventListener("error", onBroken);
  return createWorkerBridge(worker, "web_app");
}
